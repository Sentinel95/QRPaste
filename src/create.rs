//! Create-tab data stays in memory until the user explicitly chooses a PNG destination.
use super::*;
use qr_paste::encode::{self, Code};
use std::{
    ffi::OsString,
    fs,
    io::Write,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::UI::Controls::Dialogs::*;

#[derive(Default)]
pub struct Draft {
    pub code: Option<Code>,
    pub bytes: usize,
    pub error: Option<&'static str>,
    pub saved: bool,
}

pub unsafe fn changed(hwnd: HWND) {
    let edit = GetDlgItem(hwnd, DRAFT);
    let n = GetWindowTextLengthW(edit).max(0) as usize;
    let mut buf = vec![0u16; n + 1];
    let length = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
    let mut draft = Draft::default();
    if length > 0 {
        match String::from_utf16(&buf[..length]) {
            Ok(s) => {
                let value = s.replace("\r\n", "\n").replace('\r', "\n");
                draft.bytes = value.len();
                match encode::generate(&value) {
                    Ok(code) => draft.code = Some(code),
                    Err(e) => draft.error = Some(e),
                }
            }
            Err(_) => {
                draft.bytes = length;
                draft.error = Some("This text contains an invalid character.");
            }
        }
    }
    STATE.with_borrow_mut(|s| s.draft = draft);
    ui::scroll_bar(edit);
    update_actions(hwnd);
}
pub unsafe fn update_actions(hwnd: HWND) {
    let (active, has_text, ready) =
        STATE.with_borrow(|s| (s.create, s.draft.bytes != 0, s.draft.code.is_some()));
    if active {
        EnableWindow(GetDlgItem(hwnd, CLEAR), has_text as i32);
        EnableWindow(GetDlgItem(hwnd, SAVE), ready as i32);
        InvalidateRect(hwnd, null(), 0);
    }
}

unsafe fn choose_png(owner: HWND) -> Result<Option<PathBuf>, &'static str> {
    let mut name = vec![0u16; 32768];
    let default = wide("QR-Paste.png");
    name[..default.len()].copy_from_slice(&default);
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFile: name.as_mut_ptr(),
        nMaxFile: name.len() as u32,
        lpstrTitle: w!("Save QR code"),
        lpstrFilter: w!("PNG image (*.png)\0*.png\0\0"),
        nFilterIndex: 1,
        lpstrDefExt: w!("png"),
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_OVERWRITEPROMPT
            | OFN_DONTADDTORECENT
            | OFN_NOREADONLYRETURN,
        ..Default::default()
    };
    if GetSaveFileNameW(&mut dlg) == 0 {
        return if CommDlgExtendedError() == 0 {
            Ok(None)
        } else {
            Err("Couldn't open Save As. Try again.")
        };
    }
    let len = name
        .iter()
        .position(|&x| x == 0)
        .ok_or("Choose a shorter filename.")?;
    Ok(Some(PathBuf::from(OsString::from_wide(&name[..len]))))
}

pub fn write_png(path: &Path, code: &Code) -> Result<(), &'static str> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        return Err("Choose a filename ending in .png.");
    }
    let mut png = std::io::Cursor::new(Vec::new());
    code.image()
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|_| "Couldn't encode the PNG.")?;
    // Write a sibling file first. Preserve the previous file on a failed write.
    let key = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp = path.with_file_name(format!(".qrpaste-{}-{key}.tmp", std::process::id()));
    let mut file =
        fs::File::create_new(&tmp).map_err(|_| "Can't save here. Choose another folder.")?;
    let result = file.write_all(png.get_ref()).and_then(|_| file.sync_all());
    drop(file);
    if result.and_then(|_| fs::rename(&tmp, path)).is_err() {
        let _ = fs::remove_file(tmp);
        return Err("Couldn't save the PNG. Try another name or folder.");
    }
    Ok(())
}

pub unsafe fn save(hwnd: HWND) {
    save_using(hwnd, || choose_png(hwnd))
}

pub unsafe fn save_using(
    hwnd: HWND,
    choose: impl FnOnce() -> Result<Option<PathBuf>, &'static str>,
) {
    let Some(code) = STATE.with_borrow(|s| if s.create { s.draft.code.clone() } else { None })
    else {
        return;
    };
    let result = match choose() {
        Ok(Some(path)) => write_png(&path, &code),
        Ok(None) => return,
        Err(message) => Err(message),
    };
    STATE.with_borrow_mut(|s| {
        s.draft.saved = result.is_ok();
        s.draft.error = result.err();
    });
    InvalidateRect(hwnd, null(), 0);
}

pub unsafe fn switch(hwnd: HWND, create: bool) {
    STATE.with_borrow_mut(|s| s.create = create);
    ui::show_controls(hwnd);
    let to = if create { DRAFT } else { SCAN_TAB };
    SetFocus(GetDlgItem(hwnd, to));
}
pub unsafe fn action(hwnd: HWND, id: i32) {
    let edit = GetDlgItem(hwnd, DRAFT);
    match id {
        TEXT_PASTE => {
            SetFocus(edit);
            SendMessageW(edit, WM_PASTE, 0, 0);
        }
        USE_SCAN => {
            let Some(value) = STATE.with_borrow(|s| s.text().map(str::to_owned)) else {
                return;
            };
            let value = value
                .replace("\r\n", "\n")
                .replace('\r', "\n")
                .replace('\n', "\r\n");
            SetFocus(edit);
            SendMessageW(edit, EM_SETSEL, 0, -1);
            SendMessageW(edit, EM_REPLACESEL, 1, wide(&value).as_ptr() as isize);
        }
        CLEAR => {
            SetFocus(edit);
            SendMessageW(edit, EM_SETSEL, 0, -1);
            SendMessageW(edit, EM_REPLACESEL, 1, w!("") as isize);
        }
        SAVE => save(hwnd),
        _ => {}
    }
}
