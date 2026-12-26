//! Read Windows personalization settings on the GUI thread. No settings are written.
use super::*;
use std::cell::Cell;
use windows_sys::Win32::{Graphics::Dwm::*, System::Registry::*, UI::Accessibility::*};

#[cfg(test)]
use qr_paste::desktop::contrast;
pub use qr_paste::desktop::{Palette, luminance};

thread_local! {
    static CURRENT:Cell<Palette>=Cell::new(Palette::standard(false,0x0067c0));
    #[cfg(test)]
    pub static SIMULATED:Cell<Option<Palette>>=const{Cell::new(None)};
}
pub fn current() -> Palette {
    CURRENT.get()
}

unsafe fn setting(key: *const u16, name: *const u16) -> Option<u32> {
    let (mut value, mut len) = (0u32, 4u32);
    let status = RegGetValueW(
        HKEY_CURRENT_USER,
        key,
        name,
        RRF_RT_REG_DWORD,
        null_mut(),
        (&mut value as *mut u32).cast(),
        &mut len,
    );
    (status == ERROR_SUCCESS && len == 4).then_some(value)
}
pub unsafe fn system() -> Palette {
    #[cfg(test)]
    if let Some(p) = SIMULATED.get() {
        return p;
    }
    let mut hc = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let sys = |i| ui::color(GetSysColor(i));
    if SystemParametersInfoW(
        SPI_GETHIGHCONTRAST,
        hc.cbSize,
        (&mut hc as *mut HIGHCONTRASTW).cast(),
        0,
    ) != 0
        && hc.dwFlags & HCF_HIGHCONTRASTON != 0
    {
        return Palette::contrast_theme(
            sys(COLOR_WINDOW),
            sys(COLOR_WINDOWTEXT),
            sys(COLOR_HIGHLIGHT),
            sys(COLOR_HIGHLIGHTTEXT),
            sys(COLOR_GRAYTEXT),
        );
    }
    let dark = setting(
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("AppsUseLightTheme"),
    )
    .map(|light| light == 0)
    .unwrap_or_else(|| luminance(sys(COLOR_WINDOW)) < luminance(sys(COLOR_WINDOWTEXT)));
    let accent = setting(
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent"),
        w!("AccentColorMenu"),
    )
    .map(|abgr| ui::color(abgr & 0xffffff))
    .unwrap_or_else(|| {
        let (mut argb, mut opaque) = (0u32, 0);
        if DwmGetColorizationColor(&mut argb, &mut opaque) >= 0 {
            argb & 0xffffff
        } else {
            0x0067c0
        }
    });
    Palette::standard(dark, accent)
}

pub unsafe fn apply(hwnd: HWND, force: bool) {
    let next = system();
    let previous = CURRENT.replace(next);
    if !force && previous == next {
        return;
    }
    let dark = i32::from(next.dark && !next.high);
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
        (&dark as *const i32).cast(),
        size_of::<i32>() as u32,
    );
    for id in [RESULT, DRAFT] {
        let edit = GetDlgItem(hwnd, id);
        if !edit.is_null() && (force || previous.dark != next.dark || previous.high != next.high) {
            SetWindowTheme(
                edit,
                if dark != 0 {
                    w!("DarkMode_Explorer")
                } else {
                    null()
                },
                null(),
            );
        }
    }
    // Redraw only. Recreating the edit control would lose selection and scroll position.
    RedrawWindow(
        hwnd,
        null(),
        null_mut(),
        RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accent_and_text_contrast() {
        for dark in [true, false] {
            for base in [
                0, 0xffffff, 0xffff00, 0x00ff00, 0xff00ff, 0x0067c0, 0x4a5459, 0xff0000, 0x777777,
            ] {
                let p = Palette::standard(dark, base);
                assert!(contrast(p.primary, p.primary_ink) >= 7.);
                assert!(contrast(p.tint, p.accent) >= 5.);
                for (fg, bg) in [
                    (p.ink, p.card),
                    (p.muted, p.well),
                    (p.good, p.good_bg),
                    (p.error, p.bg),
                    (p.accent, p.well),
                ] {
                    assert!(contrast(fg, bg) >= 4.5, "{fg:x} on {bg:x}");
                }
            }
        }
    }
}
