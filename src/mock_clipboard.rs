//! In-memory test clipboard. Uses real Win32 memory handles but never takes
//! ownership of the desktop clipboard. Compiled only into the test target.
#![allow(non_snake_case)]
use std::{cell::Cell, ptr::null_mut};
use windows_sys::Win32::Foundation::*;
pub use windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW;
thread_local! {
    static SLOT:Cell<(u32,HGLOBAL)>=const{Cell::new((0,null_mut()))};
    static OPEN:Cell<bool>=const{Cell::new(false)};
}
pub unsafe fn OpenClipboard(_: HWND) -> i32 {
    (!OPEN.replace(true)) as i32
}
pub unsafe fn CloseClipboard() -> i32 {
    OPEN.replace(false) as i32
}
pub unsafe fn EmptyClipboard() -> i32 {
    assert!(OPEN.get());
    let (_, h) = SLOT.replace((0, null_mut()));
    if !h.is_null() {
        GlobalFree(h);
    }
    1
}
pub unsafe fn SetClipboardData(fmt: u32, h: HGLOBAL) -> HGLOBAL {
    assert!(OPEN.get());
    SLOT.set((fmt, h));
    h
}
pub unsafe fn GetClipboardData(fmt: u32) -> HGLOBAL {
    assert!(OPEN.get());
    if SLOT.get().0 == fmt {
        SLOT.get().1
    } else {
        null_mut()
    }
}
pub unsafe fn IsClipboardFormatAvailable(fmt: u32) -> i32 {
    (SLOT.get().0 == fmt) as i32
}
