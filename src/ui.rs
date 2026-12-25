use super::*;
use input::Picture;
use layout::{Area, Layout};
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
const ITEMS: [(i32, &str); 13] = [
    (SCAN_TAB, "Scan QR"),
    (CREATE_TAB, "Create QR"),
    (TEXT_PASTE, "Paste text (Ctrl+V)"),
    (USE_SCAN, "Use scan"),
    (DRAFT, ""),
    (SAVE, "Save PNG (Ctrl+S)"),
    (PASTE, "Paste image (Ctrl+V)"),
    (OPEN, "Open image (Ctrl+O)"),
    (CLEAR, "Clear"),
    (BACK, "Previous QR code"),
    (NEXT, "Next QR code"),
    (COPY, "Copy text"),
    (RESULT, ""),
];

#[cfg(test)]
thread_local! {pub static TEST_DPI:std::cell::Cell<Option<i32>>=const{std::cell::Cell::new(None)};}
pub fn color(rgb: u32) -> u32 {
    (rgb & 0xff00) | ((rgb & 255) << 16) | (rgb >> 16)
}
pub fn px(x: i32, dpi: i32) -> i32 {
    (x * dpi + 48) / 96
}
pub unsafe fn dpi(hwnd: HWND) -> i32 {
    #[cfg(test)]
    if let Some(d) = TEST_DPI.get() {
        return d;
    }
    (GetDpiForWindow(hwnd) as i32).max(96)
}

pub unsafe fn font(dpi: i32, size: i32, weight: i32, icon: bool) -> HFONT {
    CreateFontW(
        -px(size, dpi),
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        CLEARTYPE_QUALITY as u32,
        0,
        if icon {
            w!("Segoe Fluent Icons")
        } else {
            w!("Segoe UI")
        },
    )
}
struct Canvas {
    dc: HDC,
    d: i32,
}
impl Canvas {
    fn p(&self, v: i32) -> i32 {
        px(v, self.d)
    }
    fn rect(&self, [x, y, w, h]: [i32; 4]) -> RECT {
        RECT {
            left: self.p(x),
            top: self.p(y),
            right: self.p(x + w),
            bottom: self.p(y + h),
        }
    }
    unsafe fn box_at(&self, r: [i32; 4], fill: u32, border: u32, radius: i32) {
        let rect = self.rect(r);
        let brush = CreateSolidBrush(color(fill));
        let pen = CreatePen(PS_SOLID, 1, color(border));
        let old = SelectObject(self.dc, brush);
        let oldp = SelectObject(self.dc, pen);
        let round = self.p(radius * 2);
        RoundRect(
            self.dc,
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            round,
            round,
        );
        SelectObject(self.dc, oldp);
        SelectObject(self.dc, old);
        DeleteObject(pen);
        DeleteObject(brush);
    }
    unsafe fn fill(&self, r: [i32; 4], bg: u32) {
        let brush = CreateSolidBrush(color(bg));
        FillRect(self.dc, &self.rect(r), brush);
        DeleteObject(brush);
    }
    unsafe fn label(&self, s: &str, r: [i32; 4], size: i32, weight: i32, fg: u32, flags: u32) {
        let glyph = s.starts_with(|c: char| ('\u{e000}'..='\u{f8ff}').contains(&c));
        let f = font(self.d, size, weight, glyph);
        let old = SelectObject(self.dc, f);
        SetBkMode(self.dc, TRANSPARENT as i32);
        SetTextColor(self.dc, color(fg));
        let s = wide(s);
        DrawTextW(
            self.dc,
            s.as_ptr(),
            -1,
            &mut self.rect(r),
            flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SelectObject(self.dc, old);
        DeleteObject(f);
    }

    unsafe fn preview(&self, image: &Picture, rect: Area) {
        let [x, y, bw, bh] = rect;
        let pad = (bw.min(bh) / 28).clamp(4, 18);
        let f = (self.p(bw - 2 * pad) as f64 / image.w as f64)
            .min(self.p(bh - 2 * pad) as f64 / image.h as f64);
        let w = (image.w as f64 * f).round().max(1.) as i32;
        let h = (image.h as f64 * f).round().max(1.) as i32;
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = image.w;
        info.bmiHeader.biHeight = -image.h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        SetStretchBltMode(self.dc, if f < 1. { HALFTONE } else { COLORONCOLOR });
        SetBrushOrgEx(self.dc, 0, 0, null_mut());
        StretchDIBits(
            self.dc,
            self.p(x) + (self.p(bw) - w) / 2,
            self.p(y) + (self.p(bh) - h) / 2,
            w,
            h,
            0,
            0,
            image.w,
            image.h,
            image.bgra.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    }

    unsafe fn empty(&self, busy: bool, rect: Area, creating: bool) {
        let pal = theme::current();
        self.box_at(rect, pal.well, pal.rule, 12);
        let [x, y, w, h] = rect;
        let row = h < 158;
        let large = w.min(h) >= 270;
        let size = if row {
            (h - 16).clamp(28, 64)
        } else {
            (w.min(h) * 30 / 100).clamp(56, 116)
        };
        let cx = x + w / 2;
        let cy = y + h / 2;
        let ix = if row {
            cx - (size + 174) / 2
        } else {
            cx - size / 2
        };
        let iy = if row {
            cy - size / 2
        } else {
            cy - size / 2 - if busy { 21 } else { 33 }
        };
        let map = |[a, b, r, s]: Area| {
            let scale = |n: i32| (n * size + 32) / 64;
            [
                ix + scale(a),
                iy + scale(b),
                (scale(a + r) - scale(a)).max(1),
                (scale(b + s) - scale(b)).max(1),
            ]
        };
        for dx in 0..=1 {
            for dy in 0..=1 {
                self.box_at(map([dx * 49, dy * 61, 15, 3]), pal.accent, pal.accent, 1);
                self.box_at(map([dx * 61, dy * 49, 3, 15]), pal.accent, pal.accent, 1);
            }
        }
        for (a, b) in [(12, 12), (35, 12), (12, 35)] {
            self.box_at(map([a, b, 17, 17]), pal.accent, pal.accent, 2);
            self.fill(map([a + 4, b + 4, 9, 9]), pal.well);
            self.fill(map([a + 7, b + 7, 3, 3]), pal.accent);
        }
        for r in [
            [35, 35, 6, 11],
            [46, 35, 6, 6],
            [41, 46, 11, 6],
            [35, 49, 3, 3],
        ] {
            self.fill(map(r), pal.accent);
        }
        let (tx, ty, tw, align) = if row {
            (
                ix + size + 18,
                cy - if busy { 12 } else { 22 },
                158,
                DT_LEFT,
            )
        } else {
            (
                x + 2,
                iy + size + if large { 21 } else { 12 },
                w - 4,
                DT_CENTER,
            )
        };
        let title = if creating {
            "QR preview"
        } else if busy {
            "Scanning..."
        } else if tw < 162 {
            "Drop image here"
        } else {
            "Drop an image here"
        };
        self.label(
            title,
            [tx, ty, tw, 24],
            if large { 18 } else { 14 },
            600,
            pal.ink,
            align,
        );
        if !busy {
            self.label(
                if creating {
                    "Enter text to begin"
                } else {
                    "or press Ctrl + V"
                },
                [tx, ty + if large { 28 } else { 23 }, tw, 21],
                if large { 15 } else { 13 },
                400,
                pal.muted,
                align,
            );
        }
    }

    unsafe fn created(&self, state: &State, l: &Layout) {
        let pal = theme::current();
        let [m, top, cw, ch] = l.card;
        let [x, y, w, _] = l.panel;
        let [ex, ey, ew, eh] = l.edit;
        let draft = &state.draft;
        let mut limited = false;
        if let Some(qr) = &draft.code {
            self.box_at(l.preview, 0xffffff, pal.edge, 12);
            let [left, up, pw, ph] = l.preview;
            let n = qr.n as i32;
            let side = n + 8;
            let available = self.p(pw.min(ph) - 6);
            if available >= side {
                let unit = available / side;
                let ox = self.p(left) + (self.p(pw) - unit * n) / 2;
                let oy = self.p(up) + (self.p(ph) - unit * n) / 2;
                let brush = GetStockObject(BLACK_BRUSH);
                // Fill whole pixel runs so the preview stays sharp at every DPI.
                for (dy, row) in qr.modules.chunks_exact(qr.n).enumerate() {
                    let mut i = 0;
                    let py = oy + dy as i32 * unit;
                    while i < row.len() {
                        if row[i] == 0 {
                            i += 1;
                            continue;
                        }
                        let from = i;
                        while i < row.len() && row[i] != 0 {
                            i += 1;
                        }
                        let r = RECT {
                            left: ox + from as i32 * unit,
                            top: py,
                            right: ox + i as i32 * unit,
                            bottom: py + unit,
                        };
                        FillRect(self.dc, &r, brush);
                    }
                }
                limited = unit < 2;
            } else {
                self.label(
                    "Enlarge the window for a preview",
                    l.preview,
                    13,
                    600,
                    0x333333,
                    DT_CENTER,
                );
                limited = true;
            }
        } else {
            self.empty(false, l.preview, true);
        }
        self.label(
            "Text or link",
            [x, y, w - 134, 28],
            if l.font > 16 { 19 } else { 17 },
            600,
            pal.ink,
            DT_LEFT,
        );
        self.box_at([x + w - 125, y + 2, 125, 25], pal.tint, pal.tint, 8);
        self.label(
            "PNG  1024 \u{00d7} 1024",
            [x + w - 125, y + 1, 125, 26],
            12,
            600,
            pal.accent,
            DT_CENTER,
        );
        let focused = GetDlgCtrlID(GetFocus()) == DRAFT;
        self.box_at(
            l.edit,
            pal.card,
            if focused { pal.accent } else { pal.edge },
            8,
        );
        if focused {
            self.box_at([ex + 5, ey + eh - 2, ew - 10, 2], pal.accent, pal.accent, 1);
        }
        self.fill([x, (ey + eh + l.copy[1]) / 2, w, 1], pal.rule);
        let count = draft.bytes;
        let bytes = if count == 1 {
            "1 byte".into()
        } else {
            format!("{count} bytes")
        };
        self.label(
            &bytes,
            [x, l.back[1], w - 132, 34],
            13,
            400,
            pal.muted,
            DT_LEFT,
        );
        let (glyph, status, color) = if let Some(e) = draft.error {
            (
                "\u{e7ba}",
                if cw < 400 && e == qr_paste::encode::TOO_LONG {
                    "Text too long for one QR code."
                } else {
                    e
                },
                pal.error,
            )
        } else if draft.saved {
            ("\u{e73e}", "QR code saved as a PNG.", pal.good)
        } else if draft.code.is_none() {
            (
                "\u{e8c1}",
                if cw < 400 {
                    "Type or paste text to create a code."
                } else {
                    "Type or paste text to see your QR code here."
                },
                pal.muted,
            )
        } else if limited {
            (
                "\u{e8a7}",
                "Enlarge the preview or save the PNG.",
                pal.muted,
            )
        } else {
            (
                "\u{e73e}",
                if cw < 400 {
                    "Ready to save. Press Ctrl + S."
                } else {
                    "QR code ready. Press Ctrl + S to save the image."
                },
                pal.good,
            )
        };
        let fy = (l.h + top + ch) / 2 - 14;
        self.label(glyph, [m, fy, 20, 28], 15, 400, color, DT_CENTER);
        self.label(status, [m + 29, fy, cw - 29, 28], 13, 400, color, DT_LEFT);
    }

    unsafe fn render(&self, state: &State, l: &Layout) {
        let pal = theme::current();
        self.fill([0, 0, l.w + 2, l.h + 2], pal.bg);
        let [m, top, cw, ch] = l.card;
        let hy = l.header_y;
        let icon = if hy < 30 { 30 } else { 36 };
        let ico = LoadImageW(
            GetModuleHandleW(null()),
            1usize as _,
            IMAGE_ICON,
            self.p(icon),
            self.p(icon),
            LR_SHARED,
        );
        DrawIconEx(
            self.dc,
            self.p(m),
            self.p(hy - icon / 2),
            ico,
            self.p(icon),
            self.p(icon),
            0,
            null_mut(),
            DI_NORMAL,
        );
        self.label(
            "QR Paste",
            [m + icon + 12, hy - 22, 168, 44],
            if hy < 30 { 21 } else { 25 },
            700,
            pal.ink,
            DT_LEFT,
        );
        if l.w >= 590 {
            let badge = l.w - m - 97;
            self.box_at(
                [badge, hy - 14, 97, 28],
                pal.good_bg,
                if pal.high { pal.ink } else { pal.good_bg },
                14,
            );
            self.box_at([badge + 16, hy - 4, 8, 8], pal.good, pal.good, 4);
            self.label(
                "Offline",
                [badge + 33, hy - 15, 60, 29],
                13,
                600,
                pal.good,
                DT_LEFT,
            );
        }
        self.box_at([m, top + 2, cw, ch], pal.shadow, pal.shadow, 16);
        self.box_at(l.card, pal.card, pal.edge, 16);
        self.fill(l.rule, pal.rule);
        if state.create {
            self.created(state, l);
            return;
        }
        let page = state.current();
        if let Some(p) = page {
            self.box_at(
                l.preview,
                if pal.high { pal.card } else { 0xffffff },
                pal.edge,
                12,
            );
            self.preview(&p.thumb, l.preview);
        } else {
            self.empty(state.busy, l.preview, false);
        }
        let [x, y, w, _] = l.panel;
        let [ex, ey, ew, eh] = l.edit;
        self.label(
            "Decoded text",
            [x, y, w - 136, 28],
            if l.font > 16 { 19 } else { 17 },
            600,
            pal.ink,
            DT_LEFT,
        );
        if let Some(p) = page.and_then(|p| p.payload.as_ref()) {
            let width = (p.kind.len() as i32 * 7 + 24).clamp(55, 128);
            self.box_at([x + w - width, y + 2, width, 25], pal.tint, pal.tint, 8);
            self.label(
                p.kind,
                [x + w - width, y + 1, width, 26],
                12,
                600,
                pal.accent,
                DT_CENTER,
            );
        } else if page.is_some() {
            self.label(
                "No readable QR code found.",
                [ex, ey, ew, 22],
                15,
                600,
                pal.ink,
                DT_LEFT,
            );
            if eh >= 44 {
                self.label(
                    "Try a sharper crop with all four edges.",
                    [ex, ey + 23, ew, 21],
                    14,
                    400,
                    pal.muted,
                    DT_LEFT,
                );
            }
        } else {
            self.label(
                if state.busy {
                    "Reading the image..."
                } else {
                    "Your result will appear here."
                },
                [ex, ey, ew, 26],
                l.font - 1,
                400,
                pal.muted,
                DT_LEFT,
            );
        }
        self.fill([x, (ey + eh + l.copy[1]) / 2, w, 1], pal.rule);
        if state.pages.len() > 1 {
            self.label(
                &format!("{} of {}", state.index + 1, state.pages.len()),
                [x + 32, l.back[1], 76, 34],
                13,
                600,
                pal.muted,
                DT_CENTER,
            );
        } else if let Some(p) = page.and_then(|p| p.payload.as_ref()) {
            let count = p.text.chars().count();
            let s = if count == 1 {
                "1 character".into()
            } else {
                format!("{count} characters")
            };
            self.label(&s, [x, l.back[1], w - 132, 34], 13, 400, pal.muted, DT_LEFT);
        }
        let (glyph, status, c) = if let Some(e) = state.error {
            ("\u{e7ba}", e, pal.error)
        } else if state.copied {
            ("\u{e73e}", "Text copied to the clipboard.", pal.good)
        } else if state.busy {
            ("\u{e9d9}", "Scanning on this device...", pal.muted)
        } else if state.pages.len() > 1 {
            (
                "\u{e73e}",
                if cw < 390 {
                    "Use the arrows to switch codes."
                } else {
                    "Multiple codes found. Use the arrows to view each result."
                },
                pal.good,
            )
        } else if state.text().is_some() {
            ("\u{e73e}", "QR code decoded.", pal.good)
        } else {
            (
                "\u{e8c6}",
                if cw < 400 {
                    "Snip with Win + Shift + S, then paste."
                } else {
                    "Press Win + Shift + S to snip a QR code, then paste it here."
                },
                pal.muted,
            )
        };
        let fy = (l.h + top + ch) / 2 - 14;
        self.label(glyph, [m, fy, 20, 28], 15, 400, c, DT_CENTER);
        self.label(status, [m + 29, fy, cw - 29, 28], 13, 400, c, DT_LEFT);
    }
}
pub unsafe fn button(item: &DRAWITEMSTRUCT) {
    let id = item.CtlID as i32;
    let (l, d) = layout::geometry(GetParent(item.hwndItem));
    let [_, _, w, h] = l.bounds(id);
    let c = Canvas { dc: item.hDC, d };
    let disabled = item.itemState & ODS_DISABLED != 0;
    let down = item.itemState & ODS_SELECTED != 0;
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    let hover = WindowFromPoint(pt) == item.hwndItem;
    let focus = item.itemState & ODS_FOCUS != 0;
    let pal = theme::current();

    let is_tab = matches!(id, SCAN_TAB | CREATE_TAB);
    let outer = if matches!(
        id,
        PASTE | TEXT_PASTE | OPEN | USE_SCAN | CLEAR | SCAN_TAB | CREATE_TAB
    ) {
        pal.bg
    } else {
        pal.card
    };
    c.fill([0, 0, w, h], outer);
    if is_tab {
        let selected = STATE.with_borrow(|s| s.create) == (id == CREATE_TAB);
        let (bg, ink) = if selected && pal.high {
            (pal.primary, pal.primary_ink)
        } else if selected {
            (pal.card, pal.ink)
        } else if hover || down {
            (pal.well, pal.ink)
        } else {
            (pal.bg, pal.muted)
        };
        c.box_at(
            [1, 1, w - 2, h - 2],
            bg,
            if focus {
                pal.ink
            } else if selected {
                pal.edge
            } else {
                bg
            },
            8,
        );
        let title = if id == CREATE_TAB {
            "Create QR"
        } else if w < 100 {
            "Scan"
        } else {
            "Scan QR"
        };
        c.label(
            title,
            [0, -1, w, h],
            if w < 100 { 13 } else { 14 },
            if selected { 650 } else { 500 },
            ink,
            DT_CENTER,
        );
        if selected {
            c.box_at([w / 2 - 14, h - 4, 28, 3], pal.accent, pal.accent, 1);
        }
        return;
    }
    let primary = matches!(id, PASTE | SAVE);

    let (bg, fg, stroke) = if disabled {
        let surface = if id == CLEAR || pal.high {
            outer
        } else {
            pal.bg
        };
        (
            surface,
            pal.disabled,
            if pal.high { pal.disabled } else { surface },
        )
    } else if pal.high {
        if primary || down || hover {
            (pal.primary, pal.primary_ink, pal.ink)
        } else {
            (pal.card, pal.ink, pal.edge)
        }
    } else if primary {
        let bg = theme::mix(
            pal.primary,
            pal.primary_ink,
            if down {
                12
            } else if hover {
                6
            } else {
                0
            },
        );
        (bg, pal.primary_ink, bg)
    } else if id == COPY {
        let bg = theme::mix(
            pal.tint,
            pal.primary,
            if down {
                8
            } else if hover {
                5
            } else {
                0
            },
        );
        (
            bg,
            pal.accent,
            theme::mix(pal.tint, pal.primary, if hover { 32 } else { 13 }),
        )
    } else if id == CLEAR {
        let bg = theme::mix(
            pal.bg,
            pal.ink,
            if down {
                12
            } else if hover {
                6
            } else {
                0
            },
        );
        (bg, pal.muted, bg)
    } else {
        (
            if down {
                pal.tint
            } else if hover {
                pal.well
            } else {
                pal.card
            },
            pal.ink,
            if hover { pal.accent } else { pal.edge },
        )
    };
    c.box_at(
        [0, 0, w, h],
        bg,
        if focus && !disabled { pal.ink } else { stroke },
        9,
    );
    let (glyph, label) = match id {
        PASTE => ("\u{e77f}", "Paste image"),
        TEXT_PASTE => ("\u{e77f}", "Paste text"),
        USE_SCAN => ("\u{e8c8}", "Use scan"),
        SAVE => ("\u{e74e}", "Save PNG"),
        OPEN => ("\u{e8da}", "Open image"),
        CLEAR => ("\u{e74d}", "Clear"),
        COPY => ("\u{e8c8}", "Copy text"),
        BACK => ("\u{e76b}", ""),
        _ => ("\u{e76c}", ""),
    };
    if id == CLEAR && w < 80 {
        c.label(glyph, [0, 0, w, h], 16, 400, fg, DT_CENTER);
    } else if matches!(id, PASTE | TEXT_PASTE) && w < 200 {
        c.label(glyph, [9, 0, 22, h], 16, 400, fg, DT_CENTER);
        c.label(label, [36, -1, w - 40, h], 14, 600, fg, DT_LEFT);
    } else if matches!(id, OPEN | USE_SCAN) && w < 140 {
        c.label(glyph, [15, 0, 21, h], 16, 400, fg, DT_CENTER);
        c.label(
            if id == USE_SCAN { "Use scan" } else { "Open" },
            [40, -1, w - 41, h],
            13,
            600,
            fg,
            DT_LEFT,
        );
    } else if matches!(id, PASTE | TEXT_PASTE) {
        c.label(glyph, [12, 0, 23, h], 17, 400, fg, DT_CENTER);
        c.label(label, [42, -1, 90, h], 14, 600, fg, DT_LEFT);
        c.box_at(
            [143, (h - 24) / 2, 60, 24],
            if disabled || pal.high {
                bg
            } else {
                theme::mix(bg, fg, 7)
            },
            if disabled {
                bg
            } else if pal.high {
                fg
            } else {
                theme::mix(bg, fg, 20)
            },
            6,
        );
        c.label(
            "Ctrl + V",
            [142, (h - 26) / 2, 62, 25],
            12,
            600,
            fg,
            DT_CENTER,
        );
    } else if id == BACK || id == NEXT {
        c.label(glyph, [0, 0, w, h], 13, 600, fg, DT_CENTER);
    } else {
        let x = if id == CLEAR { 11 } else { 14 };
        c.label(glyph, [x, 0, 21, h], 16, 400, fg, DT_CENTER);
        c.label(label, [x + 28, -1, w - x - 29, h], 14, 600, fg, DT_LEFT);
    }
}

pub unsafe fn paint(hwnd: HWND, dc: HDC) {
    let (w, h) = layout::client(hwnd);
    if w <= 0 || h <= 0 || IsIconic(hwnd) != 0 {
        return;
    }
    let (l, d) = layout::geometry(hwnd);
    let mem = CreateCompatibleDC(dc);
    let bmp = CreateCompatibleBitmap(dc, w, h);
    if !mem.is_null() && !bmp.is_null() {
        let old = SelectObject(mem, bmp);
        STATE.with_borrow(|s| Canvas { dc: mem, d }.render(s, &l));
        BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
    } else {
        STATE.with_borrow(|s| Canvas { dc, d }.render(s, &l));
    }
    if !bmp.is_null() {
        DeleteObject(bmp);
    }
    if !mem.is_null() {
        DeleteDC(mem);
    }
}

pub unsafe fn controls(hwnd: HWND) {
    for (id, label) in ITEMS {
        let edit = matches!(id, RESULT | DRAFT);
        let style = WS_CHILD
            | WS_TABSTOP
            | if edit {
                WS_VSCROLL
                    | ((if id == RESULT {
                        ES_READONLY
                    } else {
                        ES_WANTRETURN
                    }) | ES_MULTILINE
                        | ES_AUTOVSCROLL
                        | ES_NOHIDESEL) as u32
            } else {
                BS_OWNERDRAW as u32
            };
        CreateWindowExW(
            0,
            if edit { w!("EDIT") } else { w!("BUTTON") },
            wide(label).as_ptr(),
            style,
            0,
            0,
            1,
            1,
            hwnd,
            id as HMENU,
            GetModuleHandleW(null()),
            null(),
        );
    }
    SendMessageW(GetDlgItem(hwnd, DRAFT), EM_SETLIMITTEXT, 1_000_000, 0);
    arrange(hwnd);
}

pub unsafe fn scroll_bar(edit: HWND) {
    let dc = GetDC(edit);
    let font = SendMessageW(edit, WM_GETFONT, 0, 0) as HFONT;
    let old = SelectObject(dc, font);
    let mut m = TEXTMETRICW::default();
    GetTextMetricsW(dc, &mut m);
    SelectObject(dc, old);
    ReleaseDC(edit, dc);
    let mut rect = RECT::default();
    SendMessageW(edit, EM_GETRECT, 0, (&mut rect as *mut RECT) as isize);
    let visible = ((rect.bottom - rect.top) / m.tmHeight.max(1)).max(1) as isize;
    let lines = SendMessageW(edit, EM_GETLINECOUNT, 0, 0);
    if lines <= visible {
        if GetWindowLongW(edit, GWL_STYLE) as u32 & WS_VSCROLL != 0 {
            ShowScrollBar(edit, SB_VERT, 0);
        }
    } else if GetWindowLongW(edit, GWL_STYLE) as u32 & WS_VSCROLL == 0 {
        ShowScrollBar(edit, SB_VERT, 1);
    }
}

// Move all native controls together. Never reset the decoded text or the
// clipboard on WM_SIZE. Anchor the first visible character across reflow.
pub unsafe fn arrange(hwnd: HWND) {
    if IsIconic(hwnd) != 0 {
        return;
    }
    let (l, d) = layout::geometry(hwnd);
    let edit = GetDlgItem(
        hwnd,
        if STATE.with_borrow(|s| s.create) {
            DRAFT
        } else {
            RESULT
        },
    );
    let first = SendMessageW(edit, EM_GETFIRSTVISIBLELINE, 0, 0);
    let anchor = SendMessageW(edit, EM_LINEINDEX, first as usize, 0).max(0);
    let changes = ITEMS.map(|(id, _)| {
        let [x, y, w, h] = l.bounds(id);
        (GetDlgItem(hwnd, id), px(x, d), px(y, d), px(w, d), px(h, d))
    });
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW | SWP_NOCOPYBITS;
    let mut group = BeginDeferWindowPos(changes.len() as i32);
    for (child, x, y, w, h) in changes {
        if group.is_null() {
            break;
        }
        group = DeferWindowPos(group, child, null_mut(), x, y, w, h, flags);
    }
    if group.is_null() || EndDeferWindowPos(group) == 0 {
        for (child, x, y, w, h) in changes {
            SetWindowPos(child, null_mut(), x, y, w, h, flags);
        }
    }
    let height = px(l.font, d);
    if STATE.with_borrow(|s| s.edit_font_px != height) {
        let f = font(d, l.font, 400, false);
        if !f.is_null() {
            let old = STATE.with_borrow_mut(|s| {
                s.edit_font_px = height;
                std::mem::replace(&mut s.edit_font, f)
            });
            for id in [RESULT, DRAFT] {
                SendMessageW(GetDlgItem(hwnd, id), WM_SETFONT, f as usize, 0);
            }
            if !old.is_null() {
                DeleteObject(old);
            }
        }
    }
    scroll_bar(GetDlgItem(hwnd, RESULT));
    scroll_bar(GetDlgItem(hwnd, DRAFT));
    let line = SendMessageW(edit, EM_LINEFROMCHAR, anchor as usize, 0);
    let current = SendMessageW(edit, EM_GETFIRSTVISIBLELINE, 0, 0);
    if line != current {
        SendMessageW(edit, EM_LINESCROLL, 0, line - current);
    }
    RedrawWindow(
        hwnd,
        null(),
        null_mut(),
        RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_FRAME,
    );
}
pub unsafe fn refresh(hwnd: HWND) {
    let text = STATE.with_borrow(|s| s.text().map(str::to_owned));
    let edit = GetDlgItem(hwnd, RESULT);
    let value = text
        .as_deref()
        .unwrap_or("")
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "\r\n");
    SetWindowTextW(edit, wide(&value).as_ptr());
    SendMessageW(edit, EM_SETSEL, 0, 0);
    scroll_bar(edit);
    show_controls(hwnd);
}
pub unsafe fn show_controls(hwnd: HWND) {
    let (creating, busy, many, can_clear, has_result, has_draft, ready) = STATE.with_borrow(|s| {
        (
            s.create,
            s.busy,
            s.pages.len() > 1,
            !s.pages.is_empty() || s.error.is_some(),
            s.text().is_some(),
            s.draft.bytes != 0,
            s.draft.code.is_some(),
        )
    });
    for (id, _) in ITEMS {
        let child = GetDlgItem(hwnd, id);
        let visible = match id {
            SCAN_TAB | CREATE_TAB | CLEAR => true,
            TEXT_PASTE | USE_SCAN | DRAFT | SAVE => creating,
            RESULT => !creating && has_result,
            BACK | NEXT => !creating && many,
            _ => !creating,
        };
        let active = match id {
            SCAN_TAB | CREATE_TAB | DRAFT | TEXT_PASTE => true,
            SAVE => ready,
            CLEAR => {
                if creating {
                    has_draft
                } else {
                    !busy && can_clear
                }
            }
            USE_SCAN | COPY => has_result && !busy,
            BACK | NEXT => !busy && many,
            _ => !busy,
        };
        EnableWindow(child, active as i32);
        ShowWindow(child, if visible { SW_SHOWNA } else { SW_HIDE });
        InvalidateRect(child, null(), 0);
    }
    InvalidateRect(hwnd, null(), 0);
}
pub unsafe fn edit_brush(dc: HDC) -> LRESULT {
    let pal = theme::current();
    SetTextColor(dc, color(pal.ink));
    SetBkColor(dc, color(pal.card));
    SetDCBrushColor(dc, color(pal.card));
    GetStockObject(DC_BRUSH) as LRESULT
}
