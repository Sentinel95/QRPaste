use super::*;
use input::Picture;
pub const WIDTH: i32 = 632;
pub const HEIGHT: i32 = 424;
pub const PASTE: i32 = 101;
pub const OPEN: i32 = 102;
pub const CLEAR: i32 = 103;
pub const RESULT: i32 = 104;
pub const BACK: i32 = 105;
pub const NEXT: i32 = 106;
pub const COPY: i32 = 107;
const BUTTONS: [(i32, &str, [i32; 4]); 6] = [
    (PASTE, "Paste image (Ctrl+V)", [24, 82, 214, 42]),
    (OPEN, "Open image (Ctrl+O)", [250, 82, 148, 42]),
    (CLEAR, "Clear", [516, 82, 92, 42]),
    (BACK, "Previous QR code", [270, 315, 32, 34]),
    (NEXT, "Next QR code", [378, 315, 32, 34]),
    (COPY, "Copy text", [461, 313, 125, 38]),
];
pub fn color(rgb: u32) -> u32 {
    (rgb & 0xff00) | ((rgb & 255) << 16) | (rgb >> 16)
}
pub fn px(x: i32, dpi: i32) -> i32 {
    (x * dpi + 48) / 96
}
pub unsafe fn dpi(hwnd: HWND) -> i32 {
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
    unsafe fn preview(&self, image: &Picture) {
        let f = self.p(178) as f64 / image.w.max(image.h) as f64;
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
            self.p(137) - w / 2,
            self.p(257) - h / 2,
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
    unsafe fn empty(&self, busy: bool) {
        let pal = theme::current();
        self.box_at([41, 161, 192, 192], pal.well, pal.rule, 12);
        // Four finder corners frame a small QR mark.
        for dx in 0..=1 {
            for dy in 0..=1 {
                self.box_at(
                    [105 + dx * 49, 199 + dy * 61, 15, 3],
                    pal.accent,
                    pal.accent,
                    1,
                );
                self.box_at(
                    [105 + dx * 61, 199 + dy * 49, 3, 15],
                    pal.accent,
                    pal.accent,
                    1,
                );
            }
        }
        for (x, y) in [(117, 211), (140, 211), (117, 234)] {
            self.box_at([x, y, 17, 17], pal.accent, pal.accent, 3);
            self.box_at([x + 4, y + 4, 9, 9], pal.well, pal.well, 1);
            self.fill([x + 7, y + 7, 3, 3], pal.accent);
        }
        for r in [
            [140, 234, 6, 11],
            [151, 234, 6, 6],
            [146, 245, 11, 6],
            [140, 248, 3, 3],
        ] {
            self.fill(r, pal.accent);
        }
        if busy {
            self.label(
                "Scanning...",
                [45, 278, 184, 26],
                15,
                600,
                pal.accent,
                DT_CENTER,
            );
        } else {
            self.label(
                "Drop an image here",
                [45, 276, 184, 24],
                14,
                600,
                pal.ink,
                DT_CENTER,
            );
            self.label(
                "or press Ctrl + V",
                [45, 299, 184, 22],
                13,
                400,
                pal.muted,
                DT_CENTER,
            );
        }
    }
    unsafe fn render(&self, state: &State) {
        let pal = theme::current();
        self.fill([0, 0, WIDTH, HEIGHT], pal.bg);
        let ico = LoadImageW(
            GetModuleHandleW(null()),
            1usize as _,
            IMAGE_ICON,
            self.p(36),
            self.p(36),
            LR_SHARED,
        );
        DrawIconEx(
            self.dc,
            self.p(24),
            self.p(23),
            ico,
            self.p(36),
            self.p(36),
            0,
            null_mut(),
            DI_NORMAL,
        );
        self.label("QR Paste", [72, 17, 240, 46], 25, 700, pal.ink, DT_LEFT);
        self.box_at(
            [511, 27, 97, 28],
            pal.good_bg,
            if pal.high { pal.ink } else { pal.good_bg },
            14,
        );
        self.box_at([527, 37, 8, 8], pal.good, pal.good, 4);
        self.label("Offline", [544, 26, 60, 29], 13, 600, pal.good, DT_LEFT);
        self.box_at([24, 146, 584, 226], pal.shadow, pal.shadow, 16);
        self.box_at([24, 144, 584, 226], pal.card, pal.edge, 16);
        self.fill([250, 165, 1, 184], pal.rule);
        let page = state.current();
        if let Some(p) = page {
            self.box_at(
                [41, 161, 192, 192],
                if pal.high { pal.card } else { 0xffffff },
                pal.edge,
                12,
            );
            self.preview(&p.thumb);
        } else {
            self.empty(state.busy);
        }
        self.label(
            "Decoded text",
            [270, 163, 182, 28],
            17,
            600,
            pal.ink,
            DT_LEFT,
        );
        if let Some(p) = page.and_then(|p| p.payload.as_ref()) {
            let width = (p.kind.len() as i32 * 7 + 24).max(55);
            self.box_at([586 - width, 165, width, 25], pal.tint, pal.tint, 8);
            self.label(
                p.kind,
                [586 - width, 164, width, 26],
                12,
                600,
                pal.accent,
                DT_CENTER,
            );
        } else if page.is_some() {
            self.label(
                "No readable QR code found.",
                [270, 204, 317, 25],
                15,
                600,
                pal.ink,
                DT_LEFT,
            );
            self.label(
                "Try a sharper crop with all four edges",
                [270, 233, 317, 23],
                14,
                400,
                pal.muted,
                DT_LEFT,
            );
            self.label(
                "of the QR code visible.",
                [270, 255, 317, 23],
                14,
                400,
                pal.muted,
                DT_LEFT,
            );
        } else {
            self.label(
                if state.busy {
                    "Reading the image..."
                } else {
                    "Your result will appear here."
                },
                [270, 205, 317, 25],
                15,
                400,
                pal.muted,
                DT_LEFT,
            );
        }
        self.fill([270, 301, 316, 1], pal.rule);
        if state.pages.len() > 1 {
            self.label(
                &format!("{} of {}", state.index + 1, state.pages.len()),
                [302, 315, 76, 34],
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
            self.label(&s, [270, 315, 180, 34], 13, 400, pal.muted, DT_LEFT);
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
                "Multiple codes found. Use the arrows to view each result.",
                pal.good,
            )
        } else if state.text().is_some() {
            ("\u{e73e}", "QR code decoded.", pal.good)
        } else {
            (
                "\u{e8c6}",
                "Press Win + Shift + S to snip a QR code, then paste it here.",
                pal.muted,
            )
        };
        self.label(glyph, [24, 382, 20, 28], 15, 400, c, DT_CENTER);
        self.label(status, [53, 382, 555, 28], 13, 400, c, DT_LEFT);
    }
}

pub unsafe fn button(item: &DRAWITEMSTRUCT) {
    let id = item.CtlID as i32;
    let Some(&(_, _, [_, _, w, h])) = BUTTONS.iter().find(|b| b.0 == id) else {
        return;
    };
    let c = Canvas {
        dc: item.hDC,
        d: dpi(item.hwndItem),
    };
    let disabled = item.itemState & ODS_DISABLED != 0;
    let down = item.itemState & ODS_SELECTED != 0;
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    let hover = WindowFromPoint(pt) == item.hwndItem;
    let focus = item.itemState & ODS_FOCUS != 0;
    let pal = theme::current();
    let outer = if id <= CLEAR { pal.bg } else { pal.card };
    c.fill([0, 0, w, h], outer);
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
        if id == PASTE || down || hover {
            (pal.primary, pal.primary_ink, pal.ink)
        } else {
            (pal.card, pal.ink, pal.edge)
        }
    } else if id == PASTE {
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
        OPEN => ("\u{e8da}", "Open image"),
        CLEAR => ("\u{e74d}", "Clear"),
        COPY => ("\u{e8c8}", "Copy text"),
        BACK => ("\u{e76b}", ""),
        _ => ("\u{e76c}", ""),
    };
    if id == PASTE {
        c.label(glyph, [12, 0, 23, h], 17, 400, fg, DT_CENTER);
        c.label(label, [42, -1, 90, h], 14, 600, fg, DT_LEFT);
        c.box_at(
            [143, 9, 60, 24],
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
        c.label("Ctrl + V", [142, 8, 62, 25], 12, 600, fg, DT_CENTER);
    } else if id == BACK || id == NEXT {
        c.label(glyph, [0, 0, w, h], 13, 600, fg, DT_CENTER);
    } else {
        let x = if id == CLEAR { 11 } else { 14 };
        c.label(glyph, [x, 0, 21, h], 16, 400, fg, DT_CENTER);
        c.label(label, [x + 28, -1, w - x - 29, h], 14, 600, fg, DT_LEFT);
    }
}

pub unsafe fn paint(hwnd: HWND, dc: HDC) {
    let d = dpi(hwnd);
    let w = px(WIDTH, d);
    let h = px(HEIGHT, d);
    let mem = CreateCompatibleDC(dc);
    let bmp = CreateCompatibleBitmap(dc, w, h);
    let old = SelectObject(mem, bmp);
    STATE.with_borrow(|s| Canvas { dc: mem, d }.render(s));
    BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
    SelectObject(mem, old);
    DeleteObject(bmp);
    DeleteDC(mem);
}
pub unsafe fn controls(hwnd: HWND, create: bool) {
    let d = dpi(hwnd);
    let place = |id: i32, name: &str, [x, y, w, h]: [i32; 4]| {
        let edit = id == RESULT;
        let mut child = GetDlgItem(hwnd, id);
        if create {
            let style = WS_CHILD
                | WS_TABSTOP
                | if edit {
                    WS_VSCROLL | (ES_READONLY | ES_MULTILINE | ES_AUTOVSCROLL | ES_NOHIDESEL) as u32
                } else {
                    BS_OWNERDRAW as u32
                };
            child = CreateWindowExW(
                0,
                if edit { w!("EDIT") } else { w!("BUTTON") },
                wide(name).as_ptr(),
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
        MoveWindow(child, px(x, d), px(y, d), px(w, d), px(h, d), 1);
        if edit {
            let f = font(d, 16, 400, false);
            let old = STATE.with_borrow_mut(|s| std::mem::replace(&mut s.edit_font, f));
            SendMessageW(child, WM_SETFONT, f as usize, 1);
            if !old.is_null() {
                DeleteObject(old);
            }
        }
    };
    for (id, label, r) in BUTTONS {
        place(id, label, r);
    }
    place(RESULT, "", [270, 201, 316, 92]);
}
pub unsafe fn refresh(hwnd: HWND) {
    let (text, busy, many, can_clear) = STATE.with_borrow(|s| {
        (
            s.text().map(str::to_owned),
            s.busy,
            s.pages.len() > 1,
            !s.pages.is_empty() || s.error.is_some(),
        )
    });
    let edit = GetDlgItem(hwnd, RESULT);
    let value = text
        .as_deref()
        .unwrap_or("")
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "\r\n");
    SetWindowTextW(edit, wide(&value).as_ptr());
    SendMessageW(edit, EM_SETSEL, 0, 0);
    let lines = SendMessageW(edit, EM_GETLINECOUNT, 0, 0);
    ShowScrollBar(edit, SB_VERT, (lines > 4) as i32);
    ShowWindow(edit, if text.is_some() { SW_SHOWNA } else { SW_HIDE });
    for (id, _, _) in BUTTONS {
        let btn = GetDlgItem(hwnd, id);
        let active = !busy
            && match id {
                COPY => text.is_some(),
                CLEAR => can_clear,
                BACK | NEXT => many,
                _ => true,
            };
        EnableWindow(btn, active as i32);
        ShowWindow(
            btn,
            if matches!(id, BACK | NEXT) && !many {
                SW_HIDE
            } else {
                SW_SHOWNA
            },
        );
        InvalidateRect(btn, null(), 0);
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
