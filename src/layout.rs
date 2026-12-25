//! The renderer and native child windows share the same geometry in 96-DPI units.
use super::*;

pub type Area = [i32; 4];
pub const MIN_W: i32 = 352;
pub const MIN_H: i32 = 360;
pub const STYLE: u32 = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
pub const EX_STYLE: u32 = WS_EX_ACCEPTFILES;
pub fn dip(n: i32, d: i32) -> i32 {
    (n * 96 + d / 2) / d.max(1)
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

pub unsafe fn client(hwnd: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    (r.right, r.bottom)
}
pub fn scale_for(w: i32, h: i32, display_dpi: i32) -> i32 {
    // Only reduce scale if the complete monitor cannot fit the compact layout.
    display_dpi.min(w * 96 / MIN_W).min(h * 96 / MIN_H).max(48)
}
pub unsafe fn geometry(hwnd: HWND) -> (Layout, i32) {
    let (w, h) = client(hwnd);
    let d = scale_for(w, h, dpi(hwnd));
    (Layout::new(dip(w, d).max(MIN_W), dip(h, d).max(MIN_H)), d)
}
pub unsafe fn frame(d: i32) -> (i32, i32) {
    let mut r = RECT::default();
    AdjustWindowRectExForDpi(&mut r, STYLE, 0, EX_STYLE, d as u32);
    (r.right - r.left, r.bottom - r.top)
}
pub unsafe fn work_area(monitor: HMONITOR) -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(monitor, &mut info) != 0 {
        return info.rcWork;
    }
    let mut area = RECT::default();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
    area
}
pub fn startup(area: RECT, d: i32, frame: (i32, i32)) -> Area {
    let aw = (area.right - area.left).max(1);
    let ah = (area.bottom - area.top).max(1);
    let dw = dip((aw - frame.0).max(1), d);
    let dh = dip((ah - frame.1).max(1), d);
    // Leave room around the window and avoid occupying an entire ultrawide display.
    let ch = (dh * 66 / 100)
        .clamp(530, 950)
        .min(dh * 94 / 100)
        .max(MIN_H);
    let cw = (dw * 56 / 100)
        .min(ch * 7 / 4)
        .clamp(830, 1440)
        .min(dw * 92 / 100)
        .max(MIN_W);
    let w = (px(cw, d) + frame.0).min(aw);
    let h = (px(ch, d) + frame.1).min(ah);
    [area.left + (aw - w) / 2, area.top + (ah - h) / 2, w, h]
}
pub unsafe fn initial_bounds() -> Area {
    let mut point = POINT::default();
    GetCursorPos(&mut point);
    let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
    let (mut dx, mut dy) = (0, 0);
    if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) < 0 || dx == 0 {
        dx = GetDpiForSystem();
    }
    let d = dx.max(96) as i32;
    startup(work_area(monitor), d, frame(d))
}
pub unsafe fn minimum(hwnd: HWND, limits: &mut MINMAXINFO) {
    let d = dpi(hwnd);
    let (fw, fh) = frame(d);
    let work = work_area(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST));
    limits.ptMinTrackSize.x = (px(MIN_W, d) + fw).min(work.right - work.left);
    limits.ptMinTrackSize.y = (px(MIN_H, d) + fh).min(work.bottom - work.top);
}

// Keep manual sizes intact unless the user has crossed to a smaller
// monitor or the desktop geometry changed. Let Windows handle snapped frames.
pub fn fit_bounds(window: RECT, work: RECT) -> Option<Area> {
    let (aw, ah) = (work.right - work.left, work.bottom - work.top);
    if aw <= 0 || ah <= 0 {
        return None;
    }
    let (w, h) = (window.right - window.left, window.bottom - window.top);
    let lost = window.right <= work.left
        || window.left >= work.right
        || window.top < work.top - 12
        || window.top >= work.bottom - 24;
    if w <= aw + 16 && h <= ah + 16 && !lost {
        return None;
    }
    let w = w.min(aw);
    let h = h.min(ah);
    Some([
        window.left.clamp(work.left, work.right - w),
        window.top.clamp(work.top, work.bottom - h),
        w,
        h,
    ])
}
pub unsafe fn schedule_fit(hwnd: HWND) {
    let dragging = STATE.with_borrow_mut(|s| {
        s.fit_pending = true;
        s.dragging
    });
    if !dragging {
        SetTimer(hwnd, 4, 140, None);
    }
}
pub unsafe fn fit_if_needed(hwnd: HWND) {
    let fit = STATE.with_borrow_mut(|s| {
        if s.dragging {
            return false;
        }
        std::mem::take(&mut s.fit_pending)
    });
    if !fit || IsZoomed(hwnd) != 0 || IsIconic(hwnd) != 0 {
        return;
    }
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut r = RECT::default();
    if GetWindowRect(hwnd, &mut r) == 0 {
        return;
    }
    if let Some([x, y, w, h]) = fit_bounds(r, work_area(monitor)) {
        SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}
