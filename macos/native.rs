//! AppKit ABI for Apple silicon. Only the main thread sends view messages.
use std::ffi::{CString, c_char, c_void};
pub type Id = *mut c_void;
pub const NIL: Id = std::ptr::null_mut();
pub const NS_FOCUS_RING_NONE: usize = 1;
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Size {
    pub w: f64,
    pub h: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { x, y, w, h }
}
#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}
#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {}
#[link(name = "objc")]
unsafe extern "C" {
    pub fn objc_msgSend();
    fn objc_getClass(name: *const c_char) -> Id;
    pub fn objc_allocateClassPair(parent: Id, name: *const c_char, extra: usize) -> Id;
    pub fn objc_registerClassPair(cls: Id);
    fn sel_registerName(name: *const c_char) -> Id;
    fn class_addMethod(cls: Id, sel: Id, code: *const (), types: *const c_char) -> bool;
    pub fn objc_autoreleasePoolPush() -> Id;
    pub fn objc_autoreleasePoolPop(pool: Id);
}
pub unsafe fn class(s: &str) -> Id {
    objc_getClass(CString::new(s).unwrap().as_ptr())
}
pub unsafe fn sel(s: &str) -> Id {
    sel_registerName(CString::new(s).unwrap().as_ptr())
}
pub unsafe fn method(cls: Id, name: &str, f: *const (), types: &str) {
    assert!(class_addMethod(
        cls,
        sel(name),
        f,
        CString::new(types).unwrap().as_ptr()
    ));
}
// objc_msgSend is not variadic on arm64. Give each call its precise fixed ABI.
macro_rules! sig_arg {
    ($e:expr) => {
        _
    };
}
macro_rules! msg {
    ($r:ty, $obj:expr, $name:expr $(,$a:expr)* $(,)?) => {{
        let f:unsafe extern "C" fn(Id,Id $(,sig_arg!($a))*)->$r =
            std::mem::transmute(objc_msgSend as *const ());
        f($obj,sel($name) $(,$a)*)
    }}
}
macro_rules! obj { ($($a:tt)*) => {msg!(Id,$($a)*)} }
macro_rules! set { ($($a:tt)*) => {msg!((),$($a)*)} }
pub unsafe fn ns(s: &str) -> Id {
    let p = obj!(class("NSString"), "alloc");
    obj!(
        obj!(
            p,
            "initWithBytes:length:encoding:",
            s.as_ptr(),
            s.len(),
            4usize
        ),
        "autorelease"
    )
}
pub unsafe fn str_of(p: Id) -> String {
    if p.is_null() {
        return String::new();
    }
    let n = msg!(usize, p, "lengthOfBytesUsingEncoding:", 4usize);
    let u = msg!(*const u8, p, "UTF8String");
    if u.is_null() {
        return String::new();
    }
    String::from_utf8_lossy(std::slice::from_raw_parts(u, n)).into_owned()
}
pub unsafe fn bytes(p: Id) -> Option<Vec<u8>> {
    if p.is_null() {
        return None;
    }
    let n = msg!(usize, p, "length");
    if n == 0 || n > 128 * 1024 * 1024 {
        return None;
    }
    let b = msg!(*const u8, p, "bytes");
    if b.is_null() {
        return None;
    }
    Some(std::slice::from_raw_parts(b, n).to_vec())
}
pub unsafe fn data(b: &[u8]) -> Id {
    obj!(
        class("NSData"),
        "dataWithBytes:length:",
        b.as_ptr(),
        b.len()
    )
}
pub unsafe fn strings(ss: &[&str]) -> Id {
    let a = obj!(class("NSMutableArray"), "array");
    for s in ss {
        set!(a, "addObject:", ns(s))
    }
    a
}
pub unsafe fn init(name: &str) -> Id {
    obj!(obj!(class(name), "alloc"), "init")
}
pub unsafe fn view(name: &str) -> Id {
    obj!(
        obj!(class(name), "alloc"),
        "initWithFrame:",
        rect(0., 0., 120., 40.)
    )
}
pub unsafe fn color(name: &str) -> Id {
    obj!(class("NSColor"), name)
}
pub unsafe fn frame(o: Id, r: Rect) {
    set!(o, "setFrame:", r)
}
pub unsafe fn show(o: Id, on: bool) {
    set!(o, "setHidden:", !on)
}
pub unsafe fn enable(o: Id, on: bool) {
    set!(o, "setEnabled:", on)
}
pub unsafe fn png_image(raw: &[u8]) -> Id {
    let im = obj!(obj!(class("NSImage"), "alloc"), "initWithData:", data(raw));
    obj!(im, "autorelease")
}
pub unsafe fn text_area(writable: bool) -> (Id, Id) {
    let scr = view("NSScrollView");
    set!(scr, "setBorderType:", 0usize);
    set!(scr, "setDrawsBackground:", false);
    set!(scr, "setHasVerticalScroller:", true);
    set!(scr, "setAutohidesScrollers:", true);
    let text = view("NSTextView");
    set!(text, "setRichText:", false);
    set!(text, "setEditable:", writable);
    set!(text, "setSelectable:", true);
    set!(text, "setAllowsUndo:", writable);
    set!(text, "setAutomaticQuoteSubstitutionEnabled:", false);
    set!(text, "setAutomaticDashSubstitutionEnabled:", false);
    set!(text, "setAutomaticTextReplacementEnabled:", false);
    set!(text, "setAutomaticSpellingCorrectionEnabled:", false);
    set!(text, "setContinuousSpellCheckingEnabled:", false);
    set!(
        text,
        "setFont:",
        obj!(class("NSFont"), "systemFontOfSize:", 16.)
    );
    set!(text, "setTextColor:", color("textColor"));
    set!(text, "setDrawsBackground:", false);
    set!(text, "setTextContainerInset:", Size { w: 0., h: 2. });
    set!(text, "setMinSize:", Size { w: 0., h: 0. });
    set!(
        text,
        "setMaxSize:",
        Size {
            w: 10000000.,
            h: 10000000.
        }
    );
    set!(text, "setHorizontallyResizable:", false);
    set!(text, "setVerticallyResizable:", true);
    set!(text, "setAutoresizingMask:", 2usize);
    let container = obj!(text, "textContainer");
    set!(
        container,
        "setContainerSize:",
        Size {
            w: 120.,
            h: 10000000.
        }
    );
    set!(container, "setWidthTracksTextView:", true);
    set!(scr, "setDocumentView:", text);
    (scr, text)
}
pub unsafe fn menu_item(menu: Id, target: Id, title: &str, action: &str, key: &str) -> Id {
    let m = obj!(
        menu,
        "addItemWithTitle:action:keyEquivalent:",
        ns(title),
        sel(action),
        ns(key)
    );
    if !target.is_null() {
        set!(m, "setTarget:", target)
    }
    m
}
pub unsafe fn submenu(bar: Id, title: &str) -> Id {
    let item = obj!(
        bar,
        "addItemWithTitle:action:keyEquivalent:",
        ns(title),
        NIL,
        ns("")
    );
    let menu = obj!(obj!(class("NSMenu"), "alloc"), "initWithTitle:", ns(title));
    set!(item, "setSubmenu:", menu);
    menu
}
