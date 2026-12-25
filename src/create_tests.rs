use super::*;
use crate::resize_tests::resize;
use crate::ui_tests::{fixture, run_scan, snapshot};
use qr_paste::encode::{SIDE, generate};
use std::{fs, path::PathBuf};

fn output(name: &str) -> PathBuf {
    let key = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("QR-Paste-{}-{key}-{name}", std::process::id()))
}
fn verify_file(path: &std::path::Path, expected: &str) {
    let raw = fs::read(path).unwrap();
    assert_eq!(&raw[..8], b"\x89PNG\r\n\x1a\n");
    let img = image::load_from_memory(&raw).unwrap().to_luma8();
    assert_eq!(img.dimensions(), (SIDE, SIDE));
    assert!(img.as_raw().iter().all(|&v| v == 0 || v == 255));
    let p = input::process(Source::File(path.to_owned())).unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].payload.as_ref().unwrap().text, expected);
}
#[test]
fn png_file_round_trip() {
    let path = output("\u{00f1}-test.png");
    for s in [
        "1".to_owned(),
        "https://example.org/qr?test=1&colour=blue".to_owned(),
        "Kumusta! \u{1f44b} \u{4e16}\u{754c}\nLine two  ".to_owned(),
        "WIFI:T:WPA;S:Home;P:test;;".to_owned(),
        "a".repeat(1400),
        "x".repeat(2953),
        "0".repeat(7089),
    ] {
        let qr = generate(&s).unwrap();
        create::write_png(&path, &qr).unwrap();
        verify_file(&path, &s);
    }
    let stale = path.with_extension("jpg");
    assert!(create::write_png(&stale, &generate("invalid ext").unwrap()).is_err());
    assert!(!stale.exists());
    fs::remove_file(path).unwrap();
}
unsafe fn replace(hwnd: HWND, value: &str) {
    let edit = GetDlgItem(hwnd, DRAFT);
    SendMessageW(edit, EM_SETSEL, 0, -1);
    SendMessageW(edit, EM_REPLACESEL, 1, wide(value).as_ptr() as isize);
}
unsafe fn shown(hwnd: HWND, id: i32) -> bool {
    GetWindowLongW(GetDlgItem(hwnd, id), GWL_STYLE) as u32 & WS_VISIBLE != 0
}
#[test]
fn typing_switching_and_save() {
    unsafe {
        let h = window();
        assert!(!h.is_null());
        resize(h, 900, 540, 96);
        run_scan(h, Source::Bytes(fixture(false), false));
        assert!(shown(h, SCAN_TAB) && shown(h, CREATE_TAB) && shown(h, RESULT));
        SendMessageW(h, WM_COMMAND, CREATE_TAB as usize, 0);
        assert!(shown(h, DRAFT) && shown(h, SAVE) && !shown(h, RESULT) && !shown(h, COPY));
        assert_eq!(IsWindowEnabled(GetDlgItem(h, SAVE)), 0);
        snapshot(h, "creator-initial.png");
        action(h, USE_SCAN);
        assert_ne!(IsWindowEnabled(GetDlgItem(h, SAVE)), 0);
        let path = output("creator.png");
        create::save_using(h, || Ok(Some(path.clone())));
        verify_file(&path, "https://example.org/qr?test=1");
        assert!(STATE.with_borrow(|s| s.draft.saved));
        let text = "Kumusta! \u{1f44b}\r\nThis is my first QR code.";
        replace(h, text);
        assert!(!STATE.with_borrow(|s| s.draft.saved));
        assert_eq!(
            GetWindowTextLengthW(GetDlgItem(h, DRAFT)),
            text.encode_utf16().count() as i32
        );
        snapshot(h, "creator-text.png");
        action(h, USE_SCAN);
        assert_eq!(STATE.with_borrow(|s| s.draft.bytes), 29);
        assert_ne!(SendMessageW(GetDlgItem(h, DRAFT), EM_UNDO, 0, 0), 0);
        assert_eq!(
            STATE.with_borrow(|s| s.draft.bytes),
            text.replace("\r\n", "\n").len()
        );
        create::save_using(h, || Ok(None));
        verify_file(&path, "https://example.org/qr?test=1");
        create::save_using(h, || Err("Test save failed"));
        assert!(STATE.with_borrow(|s| s.draft.error.is_some() && s.draft.code.is_some()));
        action(h, SCAN_TAB);
        assert!(shown(h, RESULT) && !shown(h, DRAFT));
        assert_eq!(GetWindowTextLengthW(GetDlgItem(h, RESULT)), 29);
        action(h, CREATE_TAB);
        create::save_using(h, || Ok(Some(path.clone())));
        verify_file(&path, &text.replace("\r\n", "\n"));
        snapshot(h, "creator-saved.png");
        resize(h, 352, 360, 96);
        snapshot(h, "creator-minimum.png");
        resize(h, 448, 720, 120);
        theme::SIMULATED.set(Some(theme::Palette::standard(false, 0x0067c0)));
        SendMessageW(h, WM_THEMECHANGED, 0, 0);
        snapshot(h, "creator-portrait.png");
        replace(h, &"x".repeat(2954));
        assert!(STATE.with_borrow(|s| s.draft.error.is_some() && s.draft.code.is_none()));
        assert_eq!(IsWindowEnabled(GetDlgItem(h, SAVE)), 0);
        create::save_using(h, || panic!("Save should be unavailable"));
        snapshot(h, "creator-long.png");
        action(h, CLEAR);
        assert_eq!(GetWindowTextLengthW(GetDlgItem(h, DRAFT)), 0);
        assert_eq!(IsWindowEnabled(GetDlgItem(h, SAVE)), 0);
        assert_eq!(STATE.with_borrow(|s| s.pages.len()), 1);
        let edit = GetDlgItem(h, DRAFT);
        for ch in "Test".encode_utf16() {
            SendMessageW(edit, WM_CHAR, ch as usize, 1);
        }
        assert!(STATE.with_borrow(|s| s.draft.code.is_some()));
        create::save_using(h, || Ok(Some(path.clone())));
        verify_file(&path, "Test");
        fs::remove_file(path).unwrap();
        theme::SIMULATED.set(None);
        TEST_DPI.set(None);
        DestroyWindow(h);
    }
}
