use super::*;
use input::Picture;
use layout::{Area, Layout};
pub use qr_paste::desktop::*;
use qr_paste::paint::{Align, ButtonState, Screen, Surface};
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

    unsafe fn render_window(&self, state: &State, l: &Layout) {
        let view = Screen {
            create: state.create,
            focused: GetDlgCtrlID(GetFocus()) == DRAFT,
            draft: &state.draft,
            value: state.current().and_then(|p| p.payload.as_ref()),
            pages: state.pages.len(),
            index: state.index,
            busy: state.busy,
            copied: state.copied,
            error: state.error,
        };
        self.render(&view, l, theme::current());
        if !state.create
            && let Some(p) = state.current()
        {
            self.preview(&p.thumb, l.preview);
        }
    }
}
#[cfg(test)]
thread_local! {pub static MAC_KEYS:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
impl Surface for Canvas {
    fn mac_keys(&self) -> bool {
        #[cfg(test)]
        {
            MAC_KEYS.get()
        }
        #[cfg(not(test))]
        {
            false
        }
    }
    fn box_at(&self, r: Area, fill: u32, border: u32, radius: i32) {
        unsafe { self.box_at(r, fill, border, radius) }
    }
    fn fill(&self, r: Area, color: u32) {
        unsafe { self.fill(r, color) }
    }
    fn label(&self, s: &str, r: Area, size: i32, weight: i32, fg: u32, align: Align) {
        unsafe {
            self.label(
                s,
                r,
                size,
                weight,
                fg,
                match align {
                    Align::Center => DT_CENTER,
                    Align::Left => DT_LEFT,
                },
            )
        }
    }
    fn logo(&self, [m, y, icon, _]: Area) {
        unsafe {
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
                self.p(y),
                ico,
                self.p(icon),
                self.p(icon),
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
    }
    fn generated(&self, qr: &qr_paste::encode::Code, preview: Area) -> bool {
        unsafe {
            let [left, up, pw, ph] = preview;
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
                unit < 2
            } else {
                self.label(
                    "Enlarge the window for a preview",
                    preview,
                    13,
                    600,
                    0x333333,
                    DT_CENTER,
                );
                true
            }
        }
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

    let create = STATE.with_borrow(|s| s.create);
    c.button(
        id,
        [0, 0, w, h],
        pal,
        ButtonState {
            disabled,
            down,
            hover,
            focus,
            create,
        },
    );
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
        STATE.with_borrow(|s| Canvas { dc: mem, d }.render_window(s, &l));
        BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
    } else {
        STATE.with_borrow(|s| Canvas { dc, d }.render_window(s, &l));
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
