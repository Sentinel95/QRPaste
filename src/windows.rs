mod create;
#[cfg(test)]
mod create_tests;
mod input;
mod layout;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod mock_clipboard;
#[cfg(test)]
mod resize_tests;
mod theme;
mod ui;

use input::{Page, Source};
use std::{
    cell::RefCell,
    mem::size_of,
    ptr::*,
    sync::mpsc::{self, Receiver, TryRecvError},
};
use ui::*;
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::DragFinish,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};
type Work = Result<Vec<Page>, &'static str>;
#[derive(Default)]
struct State {
    create: bool,
    draft: create::Draft,
    pages: Vec<Page>,
    index: usize,
    busy: bool,
    copied: bool,
    error: Option<&'static str>,
    edit_font: HFONT,
    edit_font_px: i32,
    monitor: HMONITOR,
    dragging: bool,
    fit_pending: bool,
    job: Option<Receiver<Work>>,
}
impl State {
    fn current(&self) -> Option<&Page> {
        self.pages.get(self.index)
    }
    fn text(&self) -> Option<&str> {
        self.current()?.payload.as_ref().map(|v| v.text.as_str())
    }
    fn reset(&mut self) {
        self.pages.clear();
        self.index = 0;
        self.error = None;
        self.copied = false;
    }
}
thread_local! {static STATE:RefCell<State>=RefCell::new(State::default());}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

unsafe fn finish(hwnd: HWND, result: Work) {
    KillTimer(hwnd, 1);
    STATE.with_borrow_mut(|s| {
        s.busy = false;
        s.job = None;
        s.reset();
        match result {
            Ok(p) => s.pages = p,
            Err(e) => s.error = Some(e),
        }
    });
    refresh(hwnd);
}
unsafe fn start(hwnd: HWND, source: Source) {
    if STATE.with_borrow(|s| s.busy) {
        return;
    }
    if STATE.with_borrow(|s| s.create) {
        create::switch(hwnd, false);
    }
    let (tx, rx) = mpsc::channel();
    STATE.with_borrow_mut(|s| {
        s.reset();
        s.busy = true;
        s.job = Some(rx);
    });
    refresh(hwnd);
    let task = std::thread::Builder::new()
        .name("QR reader".into())
        .spawn(move || {
            let result = std::panic::catch_unwind(|| input::process(source))
                .unwrap_or(Err("Can't process this image. Try a new snip."));
            let _ = tx.send(result);
        });
    if task.is_err() || SetTimer(hwnd, 1, 25, None) == 0 {
        finish(hwnd, Err("Couldn't start the scanner. Please try again."));
    }
}
unsafe fn action(hwnd: HWND, id: i32) {
    if matches!(id, SCAN_TAB | CREATE_TAB) {
        create::switch(hwnd, id == CREATE_TAB);
        return;
    }
    if STATE.with_borrow(|s| s.create) {
        create::action(hwnd, id);
        return;
    }
    if STATE.with_borrow(|s| s.busy) {
        return;
    }
    match id {
        PASTE => match input::paste(hwnd) {
            Ok(src) => start(hwnd, src),
            Err(e) => finish(hwnd, Err(e)),
        },
        OPEN => {
            if let Some(src) = input::choose(hwnd) {
                start(hwnd, src)
            }
        }
        CLEAR => finish(hwnd, Ok(vec![])),
        BACK | NEXT => {
            STATE.with_borrow_mut(|s| {
                let n = s.pages.len();
                if n > 1 {
                    s.index = (s.index + if id == NEXT { 1 } else { n - 1 }) % n;
                    s.copied = false;
                    s.error = None;
                }
            });
            refresh(hwnd);
        }
        COPY => {
            let Some(text) = STATE.with_borrow(|s| s.text().map(str::to_owned)) else {
                return;
            };
            let result = input::copy(hwnd, &text);
            STATE.with_borrow_mut(|s| {
                s.copied = result.is_ok();
                s.error = result.err();
            });
            InvalidateRect(hwnd, null(), 0);
            SetTimer(hwnd, 2, 2500, None);
        }
        _ => {}
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_THEMECHANGED | WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
            let result = DefWindowProcW(hwnd, msg, wp, lp);
            theme::apply(hwnd, msg == WM_THEMECHANGED);
            // Personalization may broadcast before Explorer has published its final accent.
            SetTimer(hwnd, 3, 250, None);
            if msg == WM_SETTINGCHANGE && wp == SPI_SETWORKAREA as usize {
                layout::schedule_fit(hwnd);
            }
            return result;
        }
        WM_ACTIVATEAPP if wp != 0 => {
            theme::apply(hwnd, false);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_TIMER if wp == 3 => {
            KillTimer(hwnd, 3);
            theme::apply(hwnd, false);
        }
        WM_GETMINMAXINFO if lp != 0 => {
            layout::minimum(hwnd, &mut *(lp as *mut MINMAXINFO));
        }
        WM_ENTERSIZEMOVE => {
            STATE.with_borrow_mut(|s| s.dragging = true);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_EXITSIZEMOVE => {
            let fit = STATE.with_borrow_mut(|s| {
                s.dragging = false;
                s.fit_pending
            });
            if fit {
                layout::schedule_fit(hwnd);
            }
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_MOVE if IsIconic(hwnd) == 0 => {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let prev = STATE.with_borrow_mut(|s| std::mem::replace(&mut s.monitor, monitor));
            if !prev.is_null() && monitor != prev {
                layout::schedule_fit(hwnd);
            }
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_DISPLAYCHANGE => {
            layout::schedule_fit(hwnd);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_TIMER if wp == 4 => {
            KillTimer(hwnd, 4);
            layout::fit_if_needed(hwnd);
        }
        WM_SIZE if wp != SIZE_MINIMIZED as usize => {
            if !GetDlgItem(hwnd, RESULT).is_null() {
                arrange(hwnd);
            }
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            paint(hwnd, dc);
            EndPaint(hwnd, &ps);
        }
        WM_PRINTCLIENT => paint(hwnd, wp as HDC),
        WM_DRAWITEM => {
            if lp != 0 {
                button(&*(lp as *const DRAWITEMSTRUCT));
            }
            return 1;
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => return edit_brush(wp as HDC),
        WM_COMMAND if (wp & 0xffff) == DRAFT as usize => match (wp >> 16) as u32 {
            EN_CHANGE => create::changed(hwnd),
            EN_SETFOCUS | EN_KILLFOCUS => {
                InvalidateRect(hwnd, null(), 0);
            }
            _ => {}
        },
        WM_COMMAND if (wp >> 16) == BN_CLICKED as usize => action(hwnd, (wp & 0xffff) as i32),
        WM_PASTE => action(
            hwnd,
            if STATE.with_borrow(|s| s.create) {
                TEXT_PASTE
            } else {
                PASTE
            },
        ),
        WM_DROPFILES => {
            let source = input::drop_file(wp as _);
            DragFinish(wp as _);
            if let Some(src) = source {
                start(hwnd, src);
            }
        }
        WM_TIMER if wp == 1 => {
            let ready = STATE.with_borrow(|s| s.job.as_ref().map(Receiver::try_recv));
            match ready {
                Some(Ok(out)) => finish(hwnd, out),
                Some(Err(TryRecvError::Disconnected)) => {
                    finish(hwnd, Err("Couldn't process the image. Try another snip."))
                }
                _ => {}
            }
        }
        WM_TIMER if wp == 2 => {
            KillTimer(hwnd, 2);
            STATE.with_borrow_mut(|s| s.copied = false);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_DPICHANGED => {
            let r = *(lp as *const RECT);
            SetWindowPos(
                hwnd,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            if !GetDlgItem(hwnd, RESULT).is_null() {
                arrange(hwnd);
            }
            layout::schedule_fit(hwnd);
        }
        WM_DESTROY => {
            PostQuitMessage(0);
        }
        WM_NCDESTROY => {
            STATE.with_borrow_mut(|s| {
                if !s.edit_font.is_null() {
                    DeleteObject(s.edit_font);
                }
                *s = State::default();
            });
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

unsafe fn keyboard(hwnd: HWND, msg: &MSG) -> bool {
    let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
    let shift = GetKeyState(VK_SHIFT as i32) < 0;
    keyboard_with_modifiers(hwnd, msg, ctrl, shift)
}

unsafe fn keyboard_with_modifiers(hwnd: HWND, msg: &MSG, ctrl: bool, shift: bool) -> bool {
    let key = msg.wParam as u16;
    let focus = GetFocus();
    let edit = GetDlgItem(hwnd, RESULT);
    let creating = STATE.with_borrow(|s| s.create);
    if ctrl && matches!(key, VK_TAB | VK_1 | VK_2) {
        create::switch(
            hwnd,
            if key == VK_TAB {
                !creating
            } else {
                key == VK_2
            },
        );
        return true;
    }
    if matches!(GetDlgCtrlID(focus), SCAN_TAB | CREATE_TAB) && matches!(key, VK_LEFT | VK_RIGHT) {
        create::switch(hwnd, key == VK_RIGHT);
        return true;
    }
    if creating {
        let field = GetDlgItem(hwnd, DRAFT);
        match key {
            VK_S if ctrl => {
                if msg.lParam & (1 << 30) == 0 {
                    action(hwnd, SAVE);
                }
            }
            VK_V if ctrl => action(hwnd, TEXT_PASTE),
            VK_INSERT if shift => action(hwnd, TEXT_PASTE),
            VK_A if ctrl => {
                SetFocus(field);
                SendMessageW(field, EM_SETSEL, 0, -1);
            }
            VK_TAB => {}
            VK_RETURN if focus != field => action(hwnd, GetDlgCtrlID(focus)),
            VK_ESCAPE => {
                SetFocus(field);
            }
            _ => return false,
        }
        if key != VK_TAB {
            return true;
        }
    }
    match key {
        VK_V if ctrl => action(hwnd, PASTE),
        VK_INSERT if shift => action(hwnd, PASTE),
        VK_O if ctrl => action(hwnd, OPEN),
        VK_C if ctrl => {
            let sel = SendMessageW(edit, EM_GETSEL, 0, 0) as u32;
            if focus == edit && (sel >> 16) != (sel & 0xffff) {
                return false;
            }
            action(hwnd, COPY)
        }
        VK_A if ctrl && STATE.with_borrow(|s| s.text().is_some()) => {
            SetFocus(edit);
            SendMessageW(edit, EM_SETSEL, 0, -1);
        }
        VK_ESCAPE => action(hwnd, CLEAR),
        VK_TAB => {
            let next = GetNextDlgTabItem(
                hwnd,
                if focus == hwnd { null_mut() } else { focus },
                shift as i32,
            );
            if !next.is_null() {
                SetFocus(next);
            }
        }
        VK_RETURN if focus != edit => {
            let id = GetDlgCtrlID(focus);
            action(hwnd, if id > 0 { id } else { PASTE });
        }
        VK_LEFT | VK_RIGHT if focus != edit && STATE.with_borrow(|s| s.pages.len() > 1) => {
            action(hwnd, if key == VK_LEFT { BACK } else { NEXT })
        }
        _ => return false,
    }
    true
}

unsafe fn window() -> HWND {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let inst = GetModuleHandleW(null());
    let name = w!("QRPaste.Window.v1");
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(proc),
        hInstance: inst,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: LoadIconW(inst, 1usize as _),
        hIconSm: LoadImageW(inst, 1usize as _, IMAGE_ICON, 16, 16, LR_SHARED),
        lpszClassName: name,
        ..Default::default()
    };
    RegisterClassExW(&wc);
    let [x, y, w, h] = layout::initial_bounds();
    let hwnd = CreateWindowExW(
        layout::EX_STYLE,
        name,
        w!("QR Paste"),
        layout::STYLE,
        x,
        y,
        w,
        h,
        null_mut(),
        null_mut(),
        inst,
        null(),
    );
    if !hwnd.is_null() {
        controls(hwnd);
        theme::apply(hwnd, true);
        refresh(hwnd);
    }
    hwnd
}

fn main() {
    unsafe {
        let hwnd = window();
        if hwnd.is_null() {
            MessageBoxW(
                null_mut(),
                w!("Could not create the QR Paste window."),
                w!("QR Paste"),
                MB_ICONERROR,
            );
            return;
        }
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        if let Some(path) = std::env::args_os().nth(1) {
            start(hwnd, Source::File(path.into()));
        }
        let mut msg = MSG::default();
        let mut hover = null_mut();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN && keyboard(hwnd, &msg) {
                continue;
            }
            if msg.message == WM_MOUSEMOVE && hover != msg.hwnd {
                hover = msg.hwnd;
                if !hover.is_null() && hover != hwnd {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hover,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut t);
                    InvalidateRect(hover, null(), 0);
                }
            }
            if msg.message == WM_MOUSELEAVE {
                if !msg.hwnd.is_null() {
                    InvalidateRect(msg.hwnd, null(), 0);
                }
                hover = null_mut();
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
#[cfg(test)]
mod ui_tests;
