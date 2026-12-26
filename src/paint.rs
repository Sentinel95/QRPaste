//! Both desktop apps paint the same view. The OS owns the window, input, fonts and clipboard.
use crate::{Payload, desktop::*, encode::Code};

pub struct Screen<'a> {
    pub create: bool,
    pub focused: bool,
    pub draft: &'a Draft,
    pub value: Option<&'a Payload>,
    pub pages: usize,
    pub index: usize,
    pub busy: bool,
    pub copied: bool,
    pub error: Option<&'a str>,
}
#[derive(Clone, Copy, Default)]
pub struct ButtonState {
    pub disabled: bool,
    pub down: bool,
    pub hover: bool,
    pub focus: bool,
    pub create: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
}

pub trait Surface {
    fn mac_keys(&self) -> bool;
    fn logo(&self, r: Area);
    fn fill(&self, r: Area, color: u32);
    fn box_at(&self, r: Area, fill: u32, border: u32, radius: i32);
    fn label(&self, text: &str, r: Area, size: i32, weight: i32, color: u32, align: Align);
    /// Draw the generated QR at integer pixel scale. Return true for a low resolution preview.
    fn generated(&self, qr: &Code, r: Area) -> bool;

    fn empty(&self, busy: bool, rect: Area, creating: bool, pal: Palette) {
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
                Align::Left,
            )
        } else {
            (
                x + 2,
                iy + size + if large { 21 } else { 12 },
                w - 4,
                Align::Center,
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
                    if self.mac_keys() {
                        "or press ⌘ + V"
                    } else {
                        "or press Ctrl + V"
                    }
                },
                [tx, ty + if large { 28 } else { 23 }, tw, 21],
                if large { 15 } else { 13 },
                400,
                pal.muted,
                align,
            );
        }
    }

    fn created(&self, state: &Screen, l: &Layout, pal: Palette) {
        let [m, top, cw, ch] = l.card;
        let [x, y, w, _] = l.panel;
        let [ex, ey, ew, eh] = l.edit;
        let draft = state.draft;
        let mut limited = false;
        if let Some(qr) = &draft.code {
            self.box_at(l.preview, 0xffffff, pal.edge, 12);
            limited = self.generated(qr, l.preview);
        } else {
            self.empty(false, l.preview, true, pal);
        }
        self.label(
            "Text or link",
            [x, y, w - 134, 28],
            if l.font > 16 { 19 } else { 17 },
            600,
            pal.ink,
            Align::Left,
        );
        self.box_at([x + w - 125, y + 2, 125, 25], pal.tint, pal.tint, 8);
        self.label(
            "PNG  1024 \u{00d7} 1024",
            [x + w - 125, y + 1, 125, 26],
            12,
            600,
            pal.accent,
            Align::Center,
        );
        let focused = state.focused;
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
            Align::Left,
        );
        let (glyph, status, color) = if let Some(e) = draft.error {
            (
                "\u{e7ba}",
                if cw < 400 && e == crate::encode::TOO_LONG {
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
                    if self.mac_keys() {
                        "Ready to save. Press ⌘ + S."
                    } else {
                        "Ready to save. Press Ctrl + S."
                    }
                } else {
                    if self.mac_keys() {
                        "QR code ready. Press ⌘ + S to save the image."
                    } else {
                        "QR code ready. Press Ctrl + S to save the image."
                    }
                },
                pal.good,
            )
        };
        let fy = (l.h + top + ch) / 2 - 14;
        self.label(glyph, [m, fy, 20, 28], 15, 400, color, Align::Center);
        self.label(
            status,
            [m + 29, fy, cw - 29, 28],
            13,
            400,
            color,
            Align::Left,
        );
    }

    fn render(&self, state: &Screen, l: &Layout, pal: Palette) {
        self.fill([0, 0, l.w + 2, l.h + 2], pal.bg);
        let [m, top, cw, ch] = l.card;
        let hy = l.header_y;
        let icon = if hy < 30 { 30 } else { 36 };
        self.logo([m, hy - icon / 2, icon, icon]);
        self.label(
            "QR Paste",
            [m + icon + 12, hy - 22, 168, 44],
            if hy < 30 { 21 } else { 25 },
            700,
            pal.ink,
            Align::Left,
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
                Align::Left,
            );
        }
        self.box_at([m, top + 2, cw, ch], pal.shadow, pal.shadow, 16);
        self.box_at(l.card, pal.card, pal.edge, 16);
        self.fill(l.rule, pal.rule);
        if state.create {
            self.created(state, l, pal);
            return;
        }
        if state.pages > 0 {
            self.box_at(
                l.preview,
                if pal.high { pal.card } else { 0xffffff },
                pal.edge,
                12,
            );
        } else {
            self.empty(state.busy, l.preview, false, pal);
        }
        let [x, y, w, _] = l.panel;
        let [ex, ey, ew, eh] = l.edit;
        self.label(
            "Decoded text",
            [x, y, w - 136, 28],
            if l.font > 16 { 19 } else { 17 },
            600,
            pal.ink,
            Align::Left,
        );
        if let Some(p) = state.value {
            let width = (p.kind.len() as i32 * 7 + 24).clamp(55, 128);
            self.box_at([x + w - width, y + 2, width, 25], pal.tint, pal.tint, 8);
            self.label(
                p.kind,
                [x + w - width, y + 1, width, 26],
                12,
                600,
                pal.accent,
                Align::Center,
            );
        } else if state.pages > 0 {
            self.label(
                "No readable QR code found.",
                [ex, ey, ew, 22],
                15,
                600,
                pal.ink,
                Align::Left,
            );
            if eh >= 44 {
                self.label(
                    "Try a sharper crop with all four edges.",
                    [ex, ey + 23, ew, 21],
                    14,
                    400,
                    pal.muted,
                    Align::Left,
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
                Align::Left,
            );
        }
        self.fill([x, (ey + eh + l.copy[1]) / 2, w, 1], pal.rule);
        if state.pages > 1 {
            self.label(
                &format!("{} of {}", state.index + 1, state.pages),
                [x + 32, l.back[1], 76, 34],
                13,
                600,
                pal.muted,
                Align::Center,
            );
        } else if let Some(p) = state.value {
            let count = p.text.chars().count();
            let s = if count == 1 {
                "1 character".into()
            } else {
                format!("{count} characters")
            };
            self.label(
                &s,
                [x, l.back[1], w - 132, 34],
                13,
                400,
                pal.muted,
                Align::Left,
            );
        }
        let (glyph, status, c) = if let Some(e) = state.error {
            ("\u{e7ba}", e, pal.error)
        } else if state.copied {
            ("\u{e73e}", "Text copied to the clipboard.", pal.good)
        } else if state.busy {
            ("\u{e9d9}", "Scanning on this device...", pal.muted)
        } else if state.pages > 1 {
            (
                "\u{e73e}",
                if cw < 390 {
                    "Use the arrows to switch codes."
                } else {
                    "Multiple codes found. Use the arrows to view each result."
                },
                pal.good,
            )
        } else if state.value.is_some() {
            ("\u{e73e}", "QR code decoded.", pal.good)
        } else {
            (
                "\u{e8c6}",
                if cw < 400 {
                    if self.mac_keys() {
                        "Snip with ⇧⌃⌘4, then paste."
                    } else {
                        "Snip with Win + Shift + S, then paste."
                    }
                } else {
                    if self.mac_keys() {
                        "Press ⇧⌃⌘4 to snip a QR code, then paste it here."
                    } else {
                        "Press Win + Shift + S to snip a QR code, then paste it here."
                    }
                },
                pal.muted,
            )
        };
        let fy = (l.h + top + ch) / 2 - 14;
        self.label(glyph, [m, fy, 20, 28], 15, 400, c, Align::Center);
        self.label(status, [m + 29, fy, cw - 29, 28], 13, 400, c, Align::Left);
    }
    fn button(&self, id: i32, [_, _, w, h]: Area, pal: Palette, state: ButtonState) {
        let ButtonState {
            disabled,
            down,
            hover,
            focus,
            create,
        } = state;
        let c = self;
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
            let selected = create == (id == CREATE_TAB);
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
                Align::Center,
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
            let bg = mix(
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
            let bg = mix(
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
                mix(pal.tint, pal.primary, if hover { 32 } else { 13 }),
            )
        } else if id == CLEAR {
            let bg = mix(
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
            c.label(glyph, [0, 0, w, h], 16, 400, fg, Align::Center);
        } else if matches!(id, PASTE | TEXT_PASTE) && w < 200 {
            c.label(glyph, [9, 0, 22, h], 16, 400, fg, Align::Center);
            c.label(label, [36, -1, w - 40, h], 14, 600, fg, Align::Left);
        } else if matches!(id, OPEN | USE_SCAN) && w < 140 {
            c.label(glyph, [15, 0, 21, h], 16, 400, fg, Align::Center);
            c.label(
                if id == USE_SCAN { "Use scan" } else { "Open" },
                [40, -1, w - 41, h],
                13,
                600,
                fg,
                Align::Left,
            );
        } else if matches!(id, PASTE | TEXT_PASTE) {
            c.label(glyph, [12, 0, 23, h], 17, 400, fg, Align::Center);
            c.label(label, [42, -1, 90, h], 14, 600, fg, Align::Left);
            c.box_at(
                [143, (h - 24) / 2, 60, 24],
                if disabled || pal.high {
                    bg
                } else {
                    mix(bg, fg, 7)
                },
                if disabled {
                    bg
                } else if pal.high {
                    fg
                } else {
                    mix(bg, fg, 20)
                },
                6,
            );
            c.label(
                if self.mac_keys() {
                    "⌘ + V"
                } else {
                    "Ctrl + V"
                },
                [142, (h - 26) / 2, 62, 25],
                12,
                600,
                fg,
                Align::Center,
            );
        } else if id == BACK || id == NEXT {
            c.label(glyph, [0, 0, w, h], 13, 600, fg, Align::Center);
        } else {
            let x = if id == CLEAR { 11 } else { 14 };
            c.label(glyph, [x, 0, 21, h], 16, 400, fg, Align::Center);
            c.label(label, [x + 28, -1, w - x - 29, h], 14, 600, fg, Align::Left);
        }
    }
}
