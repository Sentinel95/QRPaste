//! The renderer and native child windows share the same geometry in 96-DPI units.
use super::*;

pub use qr_paste::desktop::{Area, Layout, MIN_H, MIN_W};
pub const STYLE: u32 = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
pub const EX_STYLE: u32 = WS_EX_ACCEPTFILES;
pub fn dip(n: i32, d: i32) -> i32 {
    (n * 96 + d / 2) / d.max(1)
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
    let (cw, ch) = qr_paste::desktop::startup_size(dw, dh);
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
    // Hidden test windows simulate displays larger than the CI desktop.
    // Let Windows size them to the requested viewport before checking the controls.
    #[cfg(test)]
    if let Some((width, height)) = resize_tests::TEST_WINDOW_SIZE.get() {
        limits.ptMaxTrackSize.x = limits.ptMaxTrackSize.x.max(width);
        limits.ptMaxTrackSize.y = limits.ptMaxTrackSize.y.max(height);
    }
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
