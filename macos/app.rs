//! QR Paste for Apple silicon. UI objects live on the AppKit main thread.
#[macro_use]
mod native;
mod drawing;
mod model;
use drawing::{MacCanvas, bounds, font, palette};
use model::{Input, Page};
use native::*;
use qr_paste::{
    desktop::*,
    paint::{ButtonState, Screen, Surface},
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
};

#[derive(Clone, Copy)]
struct Ui {
    win: Id,
    root: Id,
    logo: Id,
    pic: Id,
    buttons: [Id; 11],
    read: Id,
    read_scroll: Id,
    edit: Id,
    edit_scroll: Id,
    copy_menu: Id,
    paste_menu: Id,
    open_menu: Id,
    save_menu: Id,
}
type Job = Result<Vec<Page>, &'static str>;
#[derive(Default)]
struct State {
    creating: bool,
    pages: Vec<Page>,
    index: usize,
    job: Option<Receiver<Job>>,
    draft: Draft,
    copied: bool,
    error: Option<&'static str>,
}
impl State {
    fn value(&self) -> Option<&qr_paste::Payload> {
        self.pages.get(self.index)?.value.as_ref()
    }
}
thread_local! {
 static HOVER:Cell<Id>=const{Cell::new(NIL)};
 static LAST_FOCUS:Cell<Id>=const{Cell::new(NIL)};
 static EDIT_SIZE:Cell<i32>=const{Cell::new(0)};
 static UI:Cell<Option<Ui>>=const{Cell::new(None)};
 static STATE:RefCell<State>=RefCell::new(State::default());
}
fn ui() -> Ui {
    UI.get().unwrap()
}
fn creating() -> bool {
    STATE.with_borrow(|s| s.creating)
}
fn result_text() -> Option<String> {
    STATE.with_borrow(|s| s.value().map(|v| v.text.clone()))
}

unsafe fn dimensions(root: Id) -> Layout {
    let size = msg!(Rect, root, "bounds");
    Layout::new(
        (size.w.round() as i32).max(MIN_W),
        (size.h.round() as i32).max(MIN_H),
    )
}
unsafe fn backing(win: Id) -> f64 {
    msg!(f64, win, "backingScaleFactor").max(1.)
}
unsafe fn repaint() {
    let Some(u) = UI.get() else { return };
    for v in std::iter::once(u.root).chain(u.buttons) {
        set!(v, "setNeedsDisplay:", true);
    }
}
unsafe extern "C" fn redraw(_: Id, _: Id, _: Id) {
    repaint()
}
// With AppKit's ring disabled, redraw our own border when Tab moves focus.
unsafe extern "C" fn update_focus(_: Id, _: Id, _: Id) {
    let Some(u) = UI.get() else { return };
    let current = obj!(u.win, "firstResponder");
    let previous = LAST_FOCUS.replace(current);
    if current != previous {
        for button in u.buttons {
            if button == previous || button == current {
                set!(button, "setNeedsDisplay:", true);
            }
        }
    }
}
unsafe extern "C" fn appearance(_: Id, _: Id) {
    repaint()
}
unsafe extern "C" fn draw_window(root: Id, _: Id, _: Rect) {
    let Some(u) = UI.get() else { return };
    let l = dimensions(root);
    let focused = obj!(u.win, "firstResponder") == u.edit;
    let pal = palette(root);
    let surface = MacCanvas(backing(u.win));
    STATE.with_borrow(|s| {
        surface.render(
            &Screen {
                create: s.creating,
                focused,
                draft: &s.draft,
                value: s.value(),
                pages: s.pages.len(),
                index: s.index,
                busy: s.job.is_some(),
                copied: s.copied,
                error: s.error,
            },
            &l,
            pal,
        )
    });
}
unsafe extern "C" fn draw_action(button: Id, _: Id, _: Rect) {
    let Some(u) = UI.get() else { return };
    let id = msg!(isize, button, "tag") as i32;
    let pal = palette(button);
    let state = ButtonState {
        disabled: !msg!(bool, button, "isEnabled"),
        down: msg!(bool, obj!(button, "cell"), "isHighlighted"),
        hover: HOVER.get() == button,
        focus: msg!(bool, u.win, "isKeyWindow") && obj!(u.win, "firstResponder") == button,
        create: creating(),
    };
    MacCanvas(backing(u.win)).button(id, dimensions(u.root).bounds(id), pal, state)
}
unsafe extern "C" fn enter(button: Id, _: Id, _: Id) {
    HOVER.set(button);
    set!(button, "setNeedsDisplay:", true)
}
unsafe extern "C" fn leave(button: Id, _: Id, _: Id) {
    if HOVER.get() == button {
        HOVER.set(NIL)
    }
    set!(button, "setNeedsDisplay:", true)
}
unsafe fn action_class() -> Id {
    let c = objc_allocateClassPair(class("NSButton"), c"QRPasteAction".as_ptr(), 0);
    assert!(!c.is_null());
    method(c, "isFlipped", flipped as *const (), "B@:");
    method(
        c,
        "drawRect:",
        draw_action as *const (),
        "v@:{CGRect={CGPoint=dd}{CGSize=dd}}",
    );
    method(c, "mouseEntered:", enter as *const (), "v@:@");
    method(c, "mouseExited:", leave as *const (), "v@:@");
    objc_registerClassPair(c);
    c
}
unsafe fn actions(root: Id) -> [Id; 11] {
    let cls = action_class();
    [
        (SCAN_TAB, "Scan QR", "scanTab:"),
        (CREATE_TAB, "Create QR", "createTab:"),
        (PASTE, "Paste image", "pasteInput:"),
        (OPEN, "Open image", "openImage:"),
        (TEXT_PASTE, "Paste text", "pasteInput:"),
        (USE_SCAN, "Use scan", "useScan:"),
        (CLEAR, "Clear", "clearInput:"),
        (COPY, "Copy text", "primaryAction:"),
        (SAVE, "Save PNG", "primaryAction:"),
        (BACK, "Previous QR code", "previousCode:"),
        (NEXT, "Next QR code", "nextCode:"),
    ]
    .map(|(id, title, action)| {
        let b = obj!(
            obj!(cls, "alloc"),
            "initWithFrame:",
            rect(0., 0., 100., 40.)
        );
        set!(b, "setBordered:", false);
        // Surface::button already draws the keyboard focus border. The native
        // button cell otherwise superimposes a smaller ring across the title.
        set!(b, "setFocusRingType:", NS_FOCUS_RING_NONE);
        set!(obj!(b, "cell"), "setFocusRingType:", NS_FOCUS_RING_NONE);
        set!(b, "setTitle:", ns(title));
        set!(b, "setAccessibilityLabel:", ns(title));
        set!(b, "setTag:", id as isize);
        set!(b, "setTarget:", root);
        set!(b, "setAction:", sel(action));
        if matches!(id, BACK | NEXT) {
            set!(b, "setToolTip:", ns(title))
        }
        let track = obj!(
            obj!(class("NSTrackingArea"), "alloc"),
            "initWithRect:options:owner:userInfo:",
            rect(0., 0., 0., 0.),
            0x221usize,
            b,
            NIL
        );
        set!(b, "addTrackingArea:", track);
        set!(track, "release");
        set!(root, "addSubview:", b);
        b
    })
}
unsafe fn layout() {
    let Some(u) = UI.get() else { return };
    let l = dimensions(u.root);
    let size = if l.header_y < 30 { 30 } else { 36 };
    frame(
        u.logo,
        bounds([l.card[0], l.header_y - size / 2, size, size]),
    );
    let [x, y, w, h] = l.preview;
    let pad = (w.min(h) / 28).clamp(4, 18);
    frame(u.pic, bounds([x + pad, y + pad, w - pad * 2, h - pad * 2]));
    for button in u.buttons {
        let id = msg!(isize, button, "tag") as i32;
        frame(button, bounds(l.bounds(id)))
    }
    let previous = EDIT_SIZE.replace(l.font);
    for (scroll, text, id) in [
        (u.read_scroll, u.read, RESULT),
        (u.edit_scroll, u.edit, DRAFT),
    ] {
        frame(scroll, bounds(l.bounds(id)));
        let sz = msg!(Size, scroll, "contentSize");
        set!(text, "setMinSize:", sz);
        if l.font != previous {
            set!(text, "setFont:", font(l.font, 400))
        }
        let now = msg!(Rect, text, "frame");
        set!(
            text,
            "setFrameSize:",
            Size {
                w: sz.w,
                h: now.h.max(sz.h)
            }
        );
        set!(text, "sizeToFit");
    }
    repaint()
}
unsafe fn refresh() {
    let u = ui();
    let (create, busy, pages, value, can_clear, has_draft, ready, thumb) = STATE.with_borrow(|s| {
        let page = s.pages.get(s.index);
        (
            s.creating,
            s.job.is_some(),
            s.pages.len(),
            s.value().map(|v| v.text.clone()),
            !s.pages.is_empty() || s.error.is_some(),
            s.draft.bytes > 0,
            s.draft.code.is_some(),
            if s.creating {
                None
            } else {
                page.map(|p| p.preview.clone())
            },
        )
    });
    let has_scan = value.is_some();
    let many = pages > 1 && !create;
    for button in u.buttons {
        let id = msg!(isize, button, "tag") as i32;
        show(
            button,
            match id {
                SCAN_TAB | CREATE_TAB | CLEAR => true,
                TEXT_PASTE | USE_SCAN | SAVE => create,
                BACK | NEXT => many,
                _ => !create,
            },
        );
        enable(
            button,
            match id {
                SCAN_TAB | CREATE_TAB | TEXT_PASTE => true,
                SAVE => ready,
                CLEAR => {
                    if create {
                        has_draft
                    } else {
                        !busy && can_clear
                    }
                }
                USE_SCAN | COPY => has_scan && !busy,
                BACK | NEXT => !busy && many,
                _ => !busy,
            },
        );
    }
    show(u.pic, thumb.is_some());
    set!(
        u.pic,
        "setImage:",
        thumb.as_deref().map(|p| png_image(p)).unwrap_or(NIL)
    );
    show(u.read_scroll, !create && has_scan);
    show(u.edit_scroll, create);
    enable(u.save_menu, create && ready);
    enable(u.open_menu, !busy);
    set!(u.copy_menu, "setTarget:", if create { NIL } else { u.root });
    set!(
        u.copy_menu,
        "setAction:",
        sel(if create { "copy:" } else { "copyResult:" })
    );
    set!(
        u.paste_menu,
        "setTarget:",
        if create { NIL } else { u.root }
    );
    set!(
        u.paste_menu,
        "setAction:",
        sel(if create { "paste:" } else { "pasteInput:" })
    );
    let txt = value.unwrap_or_default();
    if str_of(obj!(u.read, "string")) != txt {
        set!(u.read, "setString:", ns(&txt));
        set!(u.read, "scrollPoint:", Point { x: 0., y: 0. });
    }
    let status = STATE.with_borrow(|s| {
        if s.creating {
            s.draft.error.unwrap_or(if ready {
                "QR code ready"
            } else {
                "Enter text to begin"
            })
        } else {
            s.error.unwrap_or(if busy {
                "Scanning"
            } else if has_scan {
                "QR code decoded"
            } else {
                "Drop an image here or press Command V"
            })
        }
    });
    set!(u.pic, "setAccessibilityLabel:", ns(status));
    repaint();
}
unsafe fn switch(create: bool) {
    STATE.with_borrow_mut(|s| s.creating = create);
    let u = ui();
    refresh();
    msg!(
        bool,
        u.win,
        "makeFirstResponder:",
        if create { u.edit } else { NIL }
    );
}
unsafe extern "C" fn scan_tab(_: Id, _: Id, _: Id) {
    switch(false)
}
unsafe extern "C" fn create_tab(_: Id, _: Id, _: Id) {
    switch(true)
}
unsafe extern "C" fn resize(_: Id, _: Id, _: Id) {
    layout()
}
unsafe extern "C" fn flipped(_: Id, _: Id) -> bool {
    true
}
unsafe extern "C" fn terminate(_: Id, _: Id, _: Id) -> bool {
    true
}
unsafe extern "C" fn changed(_: Id, _: Id, _: Id) {
    let Some(u) = UI.get() else { return };
    let input = str_of(obj!(u.edit, "string"));
    let draft = model::draft(&input);
    STATE.with_borrow_mut(|s| s.draft = draft);
    refresh();
}
unsafe extern "C" fn use_scan(_: Id, _: Id, _: Id) {
    if let Some(value) = result_text() {
        let u = ui();
        msg!(bool, u.win, "makeFirstResponder:", u.edit);
        set!(u.edit, "selectAll:", NIL);
        set!(u.edit, "insertText:", ns(&value));
        changed(NIL, NIL, NIL)
    }
}
unsafe extern "C" fn clear(_: Id, _: Id, _: Id) {
    if creating() {
        let u = ui();
        set!(u.edit, "setString:", ns(""));
        set!(
            obj!(u.edit, "undoManager"),
            "removeAllActionsWithTarget:",
            u.edit
        );
        msg!(bool, u.win, "makeFirstResponder:", u.edit);
        changed(NIL, NIL, NIL)
    } else {
        STATE.with_borrow_mut(|s| {
            s.index = 0;
            s.pages.clear();
            s.job = None;
            s.error = None;
            s.copied = false
        });
        refresh()
    }
}
unsafe fn move_by(step: usize) {
    STATE.with_borrow_mut(|s| {
        let n = s.pages.len();
        if n > 1 {
            s.index = if step == 0 {
                (s.index + n - 1) % n
            } else {
                (s.index + 1) % n
            };
            s.copied = false;
        }
    });
    refresh()
}
unsafe extern "C" fn prev(_: Id, _: Id, _: Id) {
    move_by(0)
}
unsafe extern "C" fn next(_: Id, _: Id, _: Id) {
    move_by(1)
}
unsafe fn finish(result: Job) {
    STATE.with_borrow_mut(|s| {
        s.job = None;
        s.pages.clear();
        s.index = 0;
        s.copied = false;
        s.error = None;
        match result {
            Ok(pages) => {
                s.pages = pages;
                if s.value().is_none() {
                    s.error = Some("No QR code found. Try a closer screenshot.")
                }
            }
            Err(e) => s.error = Some(e),
        }
    });
    refresh();
}
unsafe fn poll_later() {
    set!(
        ui().root,
        "performSelector:withObject:afterDelay:",
        sel("pollScan:"),
        NIL,
        0.035f64
    )
}
unsafe extern "C" fn poll(_: Id, _: Id, _: Id) {
    let result = STATE.with_borrow(|s| s.job.as_ref().map(Receiver::try_recv));
    match result {
        None => (),
        Some(Ok(r)) => finish(r),
        Some(Err(TryRecvError::Empty)) => poll_later(),
        Some(Err(_)) => finish(Err("Could not read this image.")),
    }
}
unsafe fn scan(source: Input) {
    if STATE.with_borrow(|s| s.job.is_some()) {
        return;
    }
    let (tx, rx) = mpsc::channel();
    STATE.with_borrow_mut(|s| {
        s.job = Some(rx);
        s.index = 0;
        s.pages.clear();
        s.copied = false;
        s.error = None;
    });
    switch(false);
    if std::thread::Builder::new()
        .name("QR reader".into())
        .spawn(move || {
            let _ = tx.send(model::process(source));
        })
        .is_err()
    {
        finish(Err("Unable to start scan."));
        return;
    }
    poll_later()
}

const TYPES: &[&str] = &[
    "public.file-url",
    "public.png",
    "public.jpeg",
    "public.tiff",
    "public.webp",
    "com.compuserve.gif",
    "com.microsoft.bmp",
];
unsafe fn receive(pb: Id) -> bool {
    let url = obj!(class("NSURL"), "URLFromPasteboard:", pb);
    if !url.is_null() && msg!(bool, url, "isFileURL") {
        scan(Input::File(PathBuf::from(str_of(obj!(url, "path")))));
        return true;
    }
    for t in &TYPES[1..] {
        let mut d = obj!(pb, "dataForType:", ns(t));
        if d.is_null() {
            continue;
        }
        if *t == "public.tiff" {
            let rep = obj!(class("NSBitmapImageRep"), "imageRepWithData:", d);
            if rep.is_null() {
                continue;
            }
            let w = msg!(isize, rep, "pixelsWide");
            let h = msg!(isize, rep, "pixelsHigh");
            if w <= 0 || h <= 0 || w > 16384 || h > 16384 || w * h > 32000000 {
                continue;
            }
            d = obj!(
                rep,
                "representationUsingType:properties:",
                4usize,
                obj!(class("NSDictionary"), "dictionary")
            );
        }
        if let Some(b) = bytes(d) {
            scan(Input::Bytes(b));
            return true;
        }
    }
    false
}
unsafe extern "C" fn drag(_: Id, _: Id, sender: Id) -> usize {
    let pb = obj!(sender, "draggingPasteboard");
    if !STATE.with_borrow(|s| s.job.is_some())
        && !obj!(pb, "availableTypeFromArray:", strings(TYPES)).is_null()
    {
        1
    } else {
        0
    }
}
unsafe extern "C" fn drop_image(_: Id, _: Id, sender: Id) -> bool {
    receive(obj!(sender, "draggingPasteboard"))
}
unsafe extern "C" fn paste(_: Id, _: Id, _: Id) {
    let u = ui();
    if creating() {
        msg!(bool, u.win, "makeFirstResponder:", u.edit);
        set!(u.edit, "pasteAsPlainText:", NIL);
    } else if !receive(obj!(class("NSPasteboard"), "generalPasteboard")) {
        finish(Err("Copy an image or a file in Finder, then paste again."))
    }
}
unsafe extern "C" fn open(_: Id, _: Id, _: Id) {
    if STATE.with_borrow(|s| s.job.is_some()) {
        return;
    }
    let panel = obj!(class("NSOpenPanel"), "openPanel");
    set!(
        panel,
        "setAllowedFileTypes:",
        strings(&["png", "jpg", "jpeg", "bmp", "gif", "webp"])
    );
    set!(panel, "setAllowsMultipleSelection:", false);
    set!(panel, "setCanChooseDirectories:", false);
    if msg!(isize, panel, "runModal") == 1 {
        let path = str_of(obj!(obj!(panel, "URL"), "path"));
        if !path.is_empty() {
            scan(Input::File(path.into()))
        }
    }
}
unsafe extern "C" fn open_file(_: Id, _: Id, _: Id, file: Id) -> bool {
    if UI.get().is_none() || STATE.with_borrow(|s| s.job.is_some()) {
        return false;
    }
    scan(Input::File(str_of(file).into()));
    true
}
unsafe extern "C" fn save(_: Id, _: Id, _: Id) {
    if !creating() {
        return;
    }
    let png = match STATE.with_borrow(|s| s.draft.code.as_ref().map(model::png)) {
        None => return,
        Some(Ok(bytes)) => bytes,
        Some(Err(e)) => {
            STATE.with_borrow_mut(|s| s.draft.error = Some(e));
            repaint();
            return;
        }
    };
    let panel = obj!(class("NSSavePanel"), "savePanel");
    set!(panel, "setAllowedFileTypes:", strings(&["png"]));
    set!(panel, "setAllowsOtherFileTypes:", false);
    set!(panel, "setCanCreateDirectories:", true);
    set!(panel, "setNameFieldStringValue:", ns("QR-Paste.png"));
    if msg!(isize, panel, "runModal") != 1 {
        return;
    }
    let dest = obj!(panel, "URL");
    let ok = msg!(bool, data(&png), "writeToURL:atomically:", dest, true);
    STATE.with_borrow_mut(|s| {
        s.draft.saved = ok;
        s.draft.error = (!ok).then_some("Could not save. Choose a different folder.");
    });
    refresh();
}
unsafe extern "C" fn copy(_: Id, _: Id, sender: Id) {
    let Some(t) = result_text() else { return };
    let u = ui();
    if sender == u.copy_menu {
        #[repr(C)]
        struct Range {
            location: usize,
            length: usize,
        }
        if msg!(Range, u.read, "selectedRange").length > 0 {
            set!(u.read, "copy:", sender);
            return;
        }
    }
    let pb = obj!(class("NSPasteboard"), "generalPasteboard");
    msg!(isize, pb, "clearContents");
    let ok = msg!(
        bool,
        pb,
        "setString:forType:",
        ns(&t),
        ns("public.utf8-plain-text")
    );
    STATE.with_borrow_mut(|s| {
        s.copied = ok;
        s.error = (!ok).then_some("Could not copy the text.");
    });
    refresh()
}
unsafe extern "C" fn go(o: Id, c: Id, sender: Id) {
    if creating() {
        save(o, c, sender)
    } else {
        copy(o, c, sender)
    }
}
unsafe fn register() -> Id {
    let cls = objc_allocateClassPair(class("NSView"), c"QRPasteContent".as_ptr(), 0);
    assert!(!cls.is_null());
    for (name, f) in [
        ("scanTab:", scan_tab as *const ()),
        ("createTab:", create_tab as *const ()),
        ("pasteInput:", paste as *const ()),
        ("openImage:", open as *const ()),
        ("savePNG:", save as *const ()),
        ("useScan:", use_scan as *const ()),
        ("clearInput:", clear as *const ()),
        ("primaryAction:", go as *const ()),
        ("copyResult:", copy as *const ()),
        ("previousCode:", prev as *const ()),
        ("nextCode:", next as *const ()),
        ("pollScan:", poll as *const ()),
        ("textDidChange:", changed as *const ()),
        ("windowDidResize:", resize as *const ()),
        ("windowDidUpdate:", update_focus as *const ()),
        ("windowDidChangeBackingProperties:", resize as *const ()),
        ("textDidBeginEditing:", redraw as *const ()),
        ("textDidEndEditing:", redraw as *const ()),
        ("windowDidBecomeKey:", redraw as *const ()),
        ("windowDidResignKey:", redraw as *const ()),
    ] {
        method(cls, name, f, "v@:@")
    }
    method(
        cls,
        "viewDidChangeEffectiveAppearance",
        appearance as *const (),
        "v@:",
    );
    method(
        cls,
        "drawRect:",
        draw_window as *const (),
        "v@:{CGRect={CGPoint=dd}{CGSize=dd}}",
    );
    method(cls, "isFlipped", flipped as *const (), "B@:");
    method(
        cls,
        "applicationShouldTerminateAfterLastWindowClosed:",
        terminate as *const (),
        "B@:@",
    );
    method(
        cls,
        "application:openFile:",
        open_file as *const (),
        "B@:@@",
    );
    method(cls, "draggingEntered:", drag as *const (), "Q@:@");
    method(cls, "draggingUpdated:", drag as *const (), "Q@:@");
    method(
        cls,
        "performDragOperation:",
        drop_image as *const (),
        "B@:@",
    );
    objc_registerClassPair(cls);
    cls
}
unsafe fn setup(app: Id) {
    let screen = obj!(class("NSScreen"), "mainScreen");
    let visible = msg!(Rect, screen, "visibleFrame");
    let (w, h) = startup_size(visible.w as i32, visible.h as i32 - 30);
    let r = rect(0., 0., w as f64, h as f64);
    let win = obj!(
        obj!(class("NSWindow"), "alloc"),
        "initWithContentRect:styleMask:backing:defer:",
        r,
        15usize,
        2usize,
        false
    );
    set!(win, "setReleasedWhenClosed:", false);
    set!(win, "setTitle:", ns("QR Paste"));
    set!(
        win,
        "setContentMinSize:",
        Size {
            w: MIN_W as f64,
            h: MIN_H as f64
        }
    );
    set!(win, "center");
    let root = obj!(obj!(register(), "alloc"), "initWithFrame:", r);
    set!(win, "setContentView:", root);
    set!(win, "setDelegate:", root);
    set!(app, "setDelegate:", root);
    set!(root, "registerForDraggedTypes:", strings(TYPES));
    let logo = view("NSImageView");
    set!(logo, "setImage:", obj!(app, "applicationIconImage"));
    let pic = view("NSImageView");
    set!(pic, "setImageScaling:", 3usize);
    set!(logo, "setImageScaling:", 3usize);
    set!(logo, "setAccessibilityLabel:", ns("QR Paste"));
    let (read_scroll, read) = text_area(false);
    let (edit_scroll, edit) = text_area(true);
    set!(edit, "setDelegate:", root);
    set!(read, "setAccessibilityLabel:", ns("Decoded text"));
    set!(edit, "setAccessibilityLabel:", ns("Text or link"));
    let bar = init("NSMenu");
    let m = submenu(bar, "QR Paste");
    menu_item(
        m,
        app,
        "About QR Paste",
        "orderFrontStandardAboutPanel:",
        "",
    );
    menu_item(m, app, "Hide QR Paste", "hide:", "h");
    menu_item(m, app, "Quit QR Paste", "terminate:", "q");
    let f = submenu(bar, "File");
    set!(f, "setAutoenablesItems:", false);
    let open_menu = menu_item(f, root, "Open Image…", "openImage:", "o");
    let save_menu = menu_item(f, root, "Save PNG…", "savePNG:", "s");
    menu_item(f, win, "Close Window", "performClose:", "w");
    let e = submenu(bar, "Edit");
    menu_item(e, NIL, "Undo", "undo:", "z");
    menu_item(e, NIL, "Redo", "redo:", "Z");
    menu_item(e, NIL, "Cut", "cut:", "x");
    let copy_menu = menu_item(e, root, "Copy", "copyResult:", "c");
    let paste_menu = menu_item(e, root, "Paste", "pasteInput:", "v");
    menu_item(e, NIL, "Select All", "selectAll:", "a");
    let v = submenu(bar, "View");
    menu_item(v, root, "Scan QR", "scanTab:", "1");
    menu_item(v, root, "Create QR", "createTab:", "2");
    let window_menu = submenu(bar, "Window");
    menu_item(window_menu, win, "Minimize", "performMiniaturize:", "m");
    menu_item(window_menu, win, "Zoom", "performZoom:", "");
    set!(app, "setMainMenu:", bar);
    let buttons = actions(root);
    let u = Ui {
        win,
        root,
        logo,
        pic,
        buttons,
        read,
        read_scroll,
        edit,
        edit_scroll,
        copy_menu,
        paste_menu,
        open_menu,
        save_menu,
    };
    for child in [logo, pic, read_scroll, edit_scroll] {
        set!(root, "addSubview:", child)
    }
    UI.set(Some(u));
    layout();
    refresh();
    set!(win, "makeKeyAndOrderFront:", NIL);
    // On first presentation AppKit can focus the first button. Start with
    // Scan selected and leave keyboard focus on the window until Tab is used.
    msg!(bool, win, "makeFirstResponder:", NIL);
    repaint();
    set!(app, "activateIgnoringOtherApps:", true);
}
pub fn run() {
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let app = obj!(class("NSApplication"), "sharedApplication");
        msg!(bool, app, "setActivationPolicy:", 0isize);
        setup(app);
        #[cfg(test)]
        verify_launch_focus();
        #[cfg(not(test))]
        if let Some(file) = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .filter(|p| p.is_file())
        {
            scan(Input::File(file))
        }
        objc_autoreleasePoolPop(pool);
        #[cfg(not(test))]
        set!(app, "run");
    }
}

// Run from tests/mac_focus.rs on the AppKit main thread, before entering the event loop.
#[cfg(test)]
unsafe fn verify_launch_focus() {
    let u = ui();
    set!(u.win, "displayIfNeeded");
    assert!(!creating());
    assert_eq!(obj!(u.win, "firstResponder"), u.win);
    for button in u.buttons {
        for control in [button, obj!(button, "cell")] {
            assert_eq!(msg!(usize, control, "focusRingType"), NS_FOCUS_RING_NONE);
        }
    }
    switch(true);
    assert_eq!(obj!(u.win, "firstResponder"), u.edit);
    switch(false);
    assert_eq!(obj!(u.win, "firstResponder"), u.win);
    set!(u.win, "orderOut:", NIL);
    println!("AppKit startup and tab focus passed");
}
