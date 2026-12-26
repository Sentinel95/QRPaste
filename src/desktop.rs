//! Shared logical point coordinates, colors and control identifiers for both desktop front ends.
use crate::encode::Code;

pub const PASTE: i32 = 101;
pub const OPEN: i32 = 102;
pub const CLEAR: i32 = 103;
pub const RESULT: i32 = 104;
pub const BACK: i32 = 105;
pub const NEXT: i32 = 106;
pub const COPY: i32 = 107;

pub const SCAN_TAB: i32 = 108;
pub const CREATE_TAB: i32 = 109;
pub const DRAFT: i32 = 110;
pub const SAVE: i32 = 111;
pub const TEXT_PASTE: i32 = 112;
pub const USE_SCAN: i32 = 113;

pub type Area = [i32; 4];
pub const MIN_W: i32 = 352;
pub const MIN_H: i32 = 360;

pub fn startup_size(dw: i32, dh: i32) -> (i32, i32) {
    let ch = (dh * 66 / 100)
        .clamp(530, 950)
        .min(dh * 94 / 100)
        .max(MIN_H);
    let cw = (dw * 56 / 100)
        .min(ch * 7 / 4)
        .clamp(830, 1440)
        .min(dw * 92 / 100)
        .max(MIN_W);
    (cw, ch)
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub w: i32,
    pub h: i32,
    pub card: Area,
    pub preview: Area,
    pub rule: Area,
    pub panel: Area,
    pub edit: Area,
    pub paste: Area,
    pub open: Area,
    pub clear: Area,
    pub copy: Area,
    pub back: Area,
    pub next: Area,
    pub font: i32,
    pub header_y: i32,
}

impl Layout {
    pub fn new(w: i32, h: i32) -> Self {
        let compact = h < 460 || w < 520;
        let stacked = w < 600 || h * 5 > w * 6;
        let m = if compact { 12 } else { (w / 34).clamp(18, 36) };
        let padding = if compact { 12 } else { (w / 42).clamp(16, 28) };
        let gap = if compact { 10 } else { padding };
        let header_y = if compact { 26 } else { 39 };
        let bar_y = if compact { 51 } else { 79 };
        let bar_h = if compact { 36 } else { 42 };
        let (pw, ow, cw, between) = if w < 520 {
            (146, 110, 44, 8)
        } else {
            (214, 148, 92, 12)
        };
        let paste = [m, bar_y, pw, bar_h];
        let open = [m + pw + between, bar_y, ow, bar_h];
        let clear = [w - m - cw, bar_y, cw, bar_h];
        let top = bar_y + bar_h + if compact { 10 } else { 20 };
        let bottom = h - if compact { 40 } else { 54 };
        let card = [m, top, w - 2 * m, bottom - top];
        let (x, y) = (m + padding, top + padding);
        let (iw, ih) = (w - 2 * x, bottom - y - padding);
        let (preview, rule, panel) = if stacked {
            let ph = (ih * 49 / 100).min(ih - 2 * gap - 120).min(iw).max(42);
            (
                [x, y, iw, ph],
                [x, y + ph + gap, iw, 1],
                [x, y + ph + 2 * gap, iw, ih - ph - 2 * gap],
            )
        } else {
            let pw = ((iw - 2 * gap) * 46 / 100).min(iw - 2 * gap - 296);
            (
                [x, y, pw, ih],
                [x + pw + gap, y, 1, ih],
                [x + pw + 2 * gap, y, iw - pw - 2 * gap, ih],
            )
        };
        let [rx, ry, rw, rh] = panel;
        let tight = rh < 200;
        let ch = if tight { 34 } else { 38 };
        let cy = ry + rh - ch;
        let copy = [rx + rw - 125, cy, 125, ch];
        let back = [rx, cy + (ch - 34) / 2, 32, 34];
        let next = [rx + 108, back[1], 32, 34];
        let ey = ry + if tight { 32 } else { 42 };
        let edit = [rx, ey, rw, cy - ey - if tight { 12 } else { 22 }];
        let font = if rw >= 650 && rh >= 500 {
            20
        } else if rw >= 375 && rh >= 250 {
            18
        } else {
            16
        };
        Self {
            w,
            h,
            card,
            preview,
            rule,
            panel,
            edit,
            paste,
            open,
            clear,
            copy,
            back,
            next,
            font,
            header_y,
        }
    }

    pub fn bounds(&self, id: i32) -> Area {
        let small = self.w < 590;
        let segment = if small { 82 } else { 110 };
        let height = if self.header_y < 30 { 32 } else { 38 };
        let start = if small {
            self.w - self.card[0] - segment * 2
        } else {
            self.w / 2 - segment + 18
        };
        match id {
            SCAN_TAB | CREATE_TAB => [
                start + if id == CREATE_TAB { segment } else { 0 },
                self.header_y - height / 2,
                segment,
                height,
            ],
            PASTE | TEXT_PASTE => self.paste,
            OPEN | USE_SCAN => self.open,
            CLEAR => self.clear,
            RESULT => self.edit,
            DRAFT => {
                let [x, y, w, h] = self.edit;
                [x + 10, y + 7, w - 20, h - 14]
            }
            COPY | SAVE => self.copy,
            BACK => self.back,
            NEXT => self.next,
            _ => [0; 4],
        }
    }
}

#[derive(Default)]
pub struct Draft {
    pub code: Option<Code>,
    pub bytes: usize,
    pub error: Option<&'static str>,
    pub saved: bool,
}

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
pub fn luminance(rgb: u32) -> f64 {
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
pub fn contrast(a: u32, b: u32) -> f64 {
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
