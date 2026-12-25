//! Read Windows personalization settings on the GUI thread. No settings are written.
use super::*;
use std::cell::Cell;
use windows_sys::Win32::{Graphics::Dwm::*, System::Registry::*, UI::Accessibility::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub dark: bool,
    pub high: bool,
    pub bg: u32,
    pub card: u32,
    pub ink: u32,
    pub muted: u32,
    pub disabled: u32,
    pub edge: u32,
    pub rule: u32,
    pub shadow: u32,
    pub well: u32,
    pub tint: u32,
    pub accent: u32,
    pub primary: u32,
    pub primary_ink: u32,
    pub good: u32,
    pub good_bg: u32,
    pub error: u32,
}

pub fn mix(a: u32, b: u32, percent: u32) -> u32 {
    let channel = |shift: u32| {
        (((a >> shift) & 255) * (100 - percent) + ((b >> shift) & 255) * percent + 50) / 100
    };
    (channel(16) << 16) | (channel(8) << 8) | channel(0)
}
fn luminance(rgb: u32) -> f64 {
    let channel = |shift: u32| {
        let c = ((rgb >> shift) & 255) as f64 / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}
fn contrast(a: u32, b: u32) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
// Keep the user's hue and shift brightness only as far as necessary.
fn readable(accent: u32, background: u32, ink: u32, minimum: f64) -> u32 {
    for amount in (0..=100).step_by(2) {
        let c = mix(accent, ink, amount);
        if contrast(c, background) >= minimum {
            return c;
        }
    }
    ink
}

impl Palette {
    pub fn standard(dark: bool, base: u32) -> Self {
        // Same neutral surfaces and text as Private Clipboard.
        let (bg, card, ink, muted, edge, good, error) = if dark {
            (
                0x202020, 0x2d2d2d, 0xf8f8f8, 0xc4c4c4, 0x454545, 0x83debc, 0xffac88,
            )
        } else {
            (
                0xf3f3f3, 0xffffff, 0x191919, 0x595959, 0xdedede, 0x0c6a4c, 0xa43713,
            )
        };
        let primary_ink = if dark { 0x080808 } else { 0xffffff };
        let primary = readable(base, primary_ink, ink, 7.0);
        let tint = mix(card, primary, if dark { 15 } else { 10 });
        let well = mix(card, primary, if dark { 8 } else { 5 });
        let accent = readable(base, tint, ink, 5.0);
        Self {
            dark,
            high: false,
            bg,
            card,
            ink,
            muted,
            edge,
            well,
            tint,
            accent,
            primary,
            primary_ink,
            disabled: mix(bg, ink, if dark { 48 } else { 55 }),
            rule: mix(card, ink, if dark { 12 } else { 9 }),
            shadow: mix(bg, 0, if dark { 23 } else { 4 }),
            good,
            good_bg: mix(bg, good, if dark { 13 } else { 9 }),
            error,
        }
    }
    pub fn contrast_theme(
        bg: u32,
        ink: u32,
        selection: u32,
        selected_text: u32,
        disabled: u32,
    ) -> Self {
        Self {
            dark: luminance(bg) < luminance(ink),
            high: true,
            bg,
            card: bg,
            ink,
            muted: ink,
            disabled,
            edge: ink,
            rule: ink,
            shadow: bg,
            well: bg,
            tint: bg,
            accent: ink,
            primary: selection,
            primary_ink: selected_text,
            good: ink,
            good_bg: bg,
            error: ink,
        }
    }
}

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
