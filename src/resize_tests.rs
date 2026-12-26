//! Exercise real edit controls and window positioning using generated input only.
use super::*;
use crate::layout::{MIN_H, MIN_W, client, frame, geometry};
use crate::ui_tests::{fixture, run_scan, snapshot, wait_for_scan};

thread_local! {
    pub(super) static TEST_WINDOW_SIZE: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
}

pub(super) unsafe fn resize(hwnd: HWND, w: i32, h: i32, scale: i32) {
    let mut r = RECT::default();
    assert_ne!(GetWindowRect(hwnd, &mut r), 0);
    let (cw, ch) = client(hwnd);
    let (fw, fh) = (r.right - r.left - cw, r.bottom - r.top - ch);
    let target = RECT {
        left: r.left,
        top: r.top,
        right: r.left + px(w, scale) + fw,
        bottom: r.top + px(h, scale) + fh,
    };
    TEST_DPI.set(Some(scale));
    TEST_WINDOW_SIZE.set(Some((target.right - target.left, target.bottom - target.top)));
    SendMessageW(
        hwnd,
        WM_DPICHANGED,
        (scale as usize) * 65537,
        (&target as *const RECT) as isize,
    );
    TEST_WINDOW_SIZE.set(None);
    assert_eq!(client(hwnd), (px(w, scale), px(h, scale)));
    check_controls(hwnd);
}

unsafe fn check_controls(hwnd: HWND) {
    let (l, d) = geometry(hwnd);
    for id in PASTE..=USE_SCAN {
        let ctl = GetDlgItem(hwnd, id);
        let mut r = RECT::default();
        assert_ne!(GetWindowRect(ctl, &mut r), 0);
        let mut pt = POINT {
            x: r.left,
            y: r.top,
        };
        ScreenToClient(hwnd, &mut pt);
        let [x, y, w, h] = l.bounds(id);
        assert_eq!(
            [pt.x, pt.y, r.right - r.left, r.bottom - r.top],
            [px(x, d), px(y, d), px(w, d), px(h, d)],
            "control {id} at {l:?}"
        );
    }
}
#[test]
fn responsive_controls_and_selection() {
    unsafe {
        let hwnd = window();
        assert!(!hwnd.is_null());
        let styles = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        assert_ne!(styles & WS_THICKFRAME, 0);
        assert_ne!(styles & WS_MAXIMIZEBOX, 0);
        let mut limits = MINMAXINFO::default();
        SendMessageW(
            hwnd,
            WM_GETMINMAXINFO,
            0,
            (&mut limits as *mut MINMAXINFO) as isize,
        );
        let dpi = dpi(hwnd);
        let (fw, fh) = frame(dpi);
        assert!(limits.ptMinTrackSize.x <= px(MIN_W, dpi) + fw);
        assert!(limits.ptMinTrackSize.y <= px(MIN_H, dpi) + fh);
        resize(hwnd, MIN_W, MIN_H, 96);
        snapshot(hwnd, "minimum-empty.png");
        start(hwnd, Source::Bytes(fixture(true), false));
        resize(hwnd, 470, 820, 120);
        wait_for_scan(hwnd);
        assert_eq!(STATE.with_borrow(|s| s.pages.len()), 2);
        action(hwnd, NEXT);
        let edit = GetDlgItem(hwnd, RESULT);
        for (w, h, d, path) in [
            (352, 360, 96, "minimum.png"),
            (422, 732, 120, "portrait.png"),
            (600, 460, 96, "breakpoint.png"),
            (632, 424, 96, "oldsize.png"),
            (800, 550, 144, "scale150.png"),
            (590, 450, 192, "scale200.png"),
            (1040, 648, 96, "laptop.png"),
            (1560, 460, 96, "wide.png"),
        ] {
            resize(hwnd, w, h, d);
            assert_eq!(STATE.with_borrow(|s| s.index), 1);
            assert_eq!(GetWindowTextLengthW(edit), 29);
            assert_ne!(IsWindowEnabled(GetDlgItem(hwnd, COPY)), 0);
            snapshot(hwnd, path);
        }
        SendMessageW(edit, EM_SETSEL, 4, 21);
        TEST_DPI.set(None);
        let (fw, fh) = frame(dpi);
        for i in 0..240 {
            let w = 352 + (i * 73) % 1131;
            let h = 360 + (i * 137) % 593;
            SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                px(w, dpi) + fw,
                px(h, dpi) + fh,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            check_controls(hwnd);
            assert_eq!(SendMessageW(edit, EM_GETSEL, 0, 0), 4 | (21 << 16));
            assert_eq!(STATE.with_borrow(|s| s.index), 1);
        }
        action(hwnd, BACK);
        assert_eq!(STATE.with_borrow(|s| s.index), 0);
        action(hwnd, CLEAR);
        assert_eq!(GetWindowTextLengthW(edit), 0);
        assert_eq!(IsWindowEnabled(GetDlgItem(hwnd, COPY)), 0);
        DestroyWindow(hwnd);
    }
}

#[test]
fn long_text_reflow_and_scroll() {
    unsafe {
        let hwnd = window();
        assert!(!hwnd.is_null());
        run_scan(hwnd, Source::Bytes(fixture(false), false));
        let edit = GetDlgItem(hwnd, RESULT);
        let text = (1..=24)
            .map(|i| {
                format!("Row {i:02}   /   A long line of sample text that wraps across the window.")
            })
            .collect::<Vec<_>>()
            .join("\r\n");
        STATE.with_borrow_mut(|s| s.pages[0].payload.as_mut().unwrap().text = text.clone());
        refresh(hwnd);
        resize(hwnd, 540, 660, 96);
        assert_ne!(GetWindowLongW(edit, GWL_STYLE) as u32 & WS_VSCROLL, 0);
        SendMessageW(edit, EM_SETSEL, 14, 25);
        SendMessageW(edit, EM_LINESCROLL, 0, 8);
        let first = SendMessageW(edit, EM_GETFIRSTVISIBLELINE, 0, 0);
        assert!(first > 0);
        let anchor = SendMessageW(edit, EM_LINEINDEX, first as usize, 0);
        resize(hwnd, 725, 540, 144);
        assert_eq!(SendMessageW(edit, EM_GETSEL, 0, 0), 14 | (25 << 16));
        let anchored = SendMessageW(edit, EM_LINEFROMCHAR, anchor as usize, 0);
        assert_eq!(SendMessageW(edit, EM_GETFIRSTVISIBLELINE, 0, 0), anchored);
        snapshot(hwnd, "wrapped.png");
        resize(hwnd, 1840, 1180, 96);
        assert_eq!(GetWindowLongW(edit, GWL_STYLE) as u32 & WS_VSCROLL, 0);
        assert_eq!(SendMessageW(edit, EM_GETFIRSTVISIBLELINE, 0, 0), 0);
        resize(hwnd, 360, 540, 96);
        assert_ne!(GetWindowLongW(edit, GWL_STYLE) as u32 & WS_VSCROLL, 0);
        assert_eq!(GetWindowTextLengthW(edit), text.len() as i32);
        assert_eq!(SendMessageW(edit, EM_GETSEL, 0, 0), 14 | (25 << 16));
        TEST_DPI.set(None);
        DestroyWindow(hwnd);
    }
}

#[test]
fn maximize_restore_and_minimize() {
    unsafe {
        let hwnd = window();
        assert!(!hwnd.is_null());
        // Keep this short-lived test window out of view and off the taskbar.
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        SetWindowLongW(
            hwnd,
            GWL_EXSTYLE,
            (style | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as i32,
        );
        let region = CreateRectRgn(0, 0, 0, 0);
        assert_ne!(SetWindowRgn(hwnd, region, 0), 0);
        run_scan(hwnd, Source::Bytes(fixture(false), false));
        let edit = GetDlgItem(hwnd, RESULT);
        SendMessageW(edit, EM_SETSEL, 1, 6);
        let before = client(hwnd);
        ShowWindow(hwnd, SW_SHOWMAXIMIZED);
        assert_ne!(IsZoomed(hwnd), 0);
        check_controls(hwnd);
        let after = client(hwnd);
        assert!(after.0 >= before.0 && after.1 >= before.1);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        assert_eq!(IsZoomed(hwnd), 0);
        assert_eq!(before, client(hwnd));
        check_controls(hwnd);
        ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
        assert_ne!(IsIconic(hwnd), 0);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        assert_eq!(IsIconic(hwnd), 0);
        check_controls(hwnd);
        assert_eq!(GetWindowTextLengthW(edit), 29);
        assert_eq!(SendMessageW(edit, EM_GETSEL, 0, 0), 1 | (6 << 16));
        DestroyWindow(hwnd);
    }
}
