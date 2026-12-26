//! Exercise hidden native controls without reading or replacing the user's clipboard.
use super::*;
use image::{ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;

/// The screenshots produced here exercise the shared painter with both shortcut
/// sets. They use the GDI backend, so they are previews, not native Mac captures.
#[test]
fn compare_desktop_layouts() {
    use crate::resize_tests::resize;
    unsafe {
        let hwnd = window();
        assert!(!hwnd.is_null());
        let pair = |name: &str| {
            for (key, prefix) in [(false, "windows"), (true, "mac-preview")] {
                MAC_KEYS.set(key);
                snapshot(hwnd, &format!("{prefix}-{name}.png"));
            }
            MAC_KEYS.set(false);
        };
        for dark in [true, false] {
            let p = theme::Palette::standard(dark, 0x0067c0);
            theme::SIMULATED.set(Some(p));
            SendMessageW(hwnd, WM_SETTINGCHANGE, 0, 0);
            resize(hwnd, 967, 554, 96);
            action(hwnd, SCAN_TAB);
            action(hwnd, CLEAR);
            pair(if dark { "scan" } else { "light-scan" });
            run_scan(hwnd, Source::Bytes(fixture(false), false));
            pair(if dark { "decoded" } else { "light-decoded" });
            action(hwnd, CREATE_TAB);
            action(hwnd, CLEAR);
            pair(if dark {
                "create-empty"
            } else {
                "light-create-empty"
            });
            let msg = wide("Kumusta!\r\nThis is my first QR code.");
            let field = GetDlgItem(hwnd, DRAFT);
            SendMessageW(field, EM_SETSEL, 0, -1);
            SendMessageW(field, EM_REPLACESEL, 1, msg.as_ptr() as isize);
            assert!(STATE.with_borrow(|s| s.draft.code.is_some()));
            pair(if dark { "create" } else { "light-create" });
            resize(hwnd, 512, 700, 96);
            pair(if dark {
                "portrait-create"
            } else {
                "light-portrait-create"
            });
        }
        theme::SIMULATED.set(None);
        TEST_DPI.set(None);
        DestroyWindow(hwnd);
    }
}

pub(super) fn fixture(two: bool) -> Vec<u8> {
    let qr = include_bytes!("../tests/link.bin");
    let mut img =
        RgbaImage::from_pixel(if two { 550 } else { 260 }, 260, Rgba([255, 255, 255, 255]));
    for dy in 0..198 {
        for dx in 0..198 {
            if qr[(dy / 6 * 33 + dx / 6) as usize] != 0 {
                img.put_pixel(31 + dx, 31 + dy, Rgba([14, 21, 35, 255]));
                if two {
                    img.put_pixel(312 + dx, 31 + dy, Rgba([14, 21, 35, 255]));
                }
            }
        }
    }
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}
pub(super) unsafe fn snapshot(hwnd: HWND, path: &str) {
    let Some(folder) = std::env::var_os("QR_TEST_OUTPUT") else {
        return;
    };
    let (w, h) = layout::client(hwnd);
    let dc = GetDC(hwnd);
    let mem = CreateCompatibleDC(dc);
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits = null_mut();
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    assert!(!bmp.is_null());
    let old = SelectObject(mem, bmp);
    paint(hwnd, mem);
    for id in PASTE..=USE_SCAN {
        let ctl = GetDlgItem(hwnd, id);
        if GetWindowLongW(ctl, GWL_STYLE) as u32 & WS_VISIBLE == 0 {
            continue;
        }
        let mut r = RECT::default();
        GetWindowRect(ctl, &mut r);
        let mut pt = POINT {
            x: r.left,
            y: r.top,
        };
        ScreenToClient(hwnd, &mut pt);
        let s = SaveDC(mem);
        SetViewportOrgEx(mem, pt.x, pt.y, null_mut());
        IntersectClipRect(mem, 0, 0, r.right - r.left, r.bottom - r.top);
        SendMessageW(
            ctl,
            WM_PRINTCLIENT,
            mem as usize,
            (PRF_CLIENT | PRF_ERASEBKGND) as isize,
        );
        RestoreDC(mem, s);
    }
    GdiFlush();
    let mut raw = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
    for p in raw.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = 255;
    }
    let output = std::path::PathBuf::from(folder);
    RgbaImage::from_raw(w as u32, h as u32, raw)
        .unwrap()
        .save(output.join(path))
        .unwrap();
    SelectObject(mem, old);
    DeleteObject(bmp);
    DeleteDC(mem);
    ReleaseDC(hwnd, dc);
}
pub(super) unsafe fn run_scan(hwnd: HWND, source: Source) {
    start(hwnd, source);
    wait_for_scan(hwnd)
}
pub(super) unsafe fn wait_for_scan(hwnd: HWND) {
    for _ in 0..400 {
        SendMessageW(hwnd, WM_TIMER, 1, 0);
        if !STATE.with_borrow(|s| s.busy) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("scan timed out")
}

#[test]
fn simulated_clipboard_roundtrip() {
    use crate::mock_clipboard::*;
    use windows_sys::Win32::System::Memory::*;
    unsafe {
        let hwnd = window();
        assert!(!hwnd.is_null());
        let sample = fixture(false);
        for as_png in [true, false] {
            let (fmt, bytes) = if as_png {
                (RegisterClipboardFormatW(w!("PNG")), sample.clone())
            } else {
                let mut out = Cursor::new(Vec::new());
                image::load_from_memory(&sample)
                    .unwrap()
                    .to_rgb8()
                    .write_to(&mut out, ImageFormat::Bmp)
                    .unwrap();
                (8u32, out.into_inner()[14..].to_vec())
            };
            assert_ne!(OpenClipboard(hwnd), 0);
            assert_ne!(EmptyClipboard(), 0);
            let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            let data = GlobalLock(h);
            assert!(!data.is_null());
            copy_nonoverlapping(bytes.as_ptr(), data.cast(), bytes.len());
            GlobalUnlock(h);
            assert!(!SetClipboardData(fmt, h).is_null());
            CloseClipboard();
            // Simulate Ctrl with the message so live keyboard activity and
            // focus changes on other test windows cannot overwrite it.
            let key = |key: u16| MSG {
                hwnd,
                message: WM_KEYDOWN,
                wParam: key as usize,
                ..Default::default()
            };
            assert!(!keyboard_with_modifiers(hwnd, &key(VK_V), false, false));
            assert!(keyboard_with_modifiers(hwnd, &key(VK_V), true, false));
            wait_for_scan(hwnd);
            let expected = "https://example.org/qr?test=1";
            assert_eq!(
                STATE.with_borrow(|s| s.text().map(str::to_owned)),
                Some(expected.to_owned())
            );
            assert_ne!(IsClipboardFormatAvailable(fmt), 0);
            assert!(!keyboard_with_modifiers(hwnd, &key(VK_C), false, false));
            assert!(keyboard_with_modifiers(hwnd, &key(VK_C), true, false));
            assert_ne!(OpenClipboard(hwnd), 0);
            let txt = GetClipboardData(13);
            assert!(!txt.is_null());
            let p = GlobalLock(txt);
            assert!(!p.is_null());
            assert!(GlobalSize(txt) >= wide(expected).len() * 2);
            assert_eq!(
                std::slice::from_raw_parts(p.cast::<u16>(), wide(expected).len()),
                wide(expected)
            );
            GlobalUnlock(txt);
            EmptyClipboard();
            CloseClipboard();
            action(hwnd, CLEAR);
        }
        DestroyWindow(hwnd);
    }
}
#[test]
fn appearance_changes_preserve_scan() {
    unsafe {
        let hwnd = window();
        assert!(!hwnd.is_null());
        let actual = theme::system();
        assert_eq!(theme::current(), actual);
        eprintln!(
            "Detected dark={}, contrast={}, primary=#{:06x}",
            actual.dark, actual.high, actual.primary
        );
        let edit = GetDlgItem(hwnd, RESULT);
        let a = theme::Palette::standard(false, 0x0067c0);
        let b = theme::Palette::standard(true, 0x0067c0);
        let c = theme::Palette::contrast_theme(0, 0xffffff, 0xffdd00, 0, 0xa0a0a0);
        let d = theme::Palette::standard(true, 0x864fc1);
        for (p, path) in [(a, "light-empty.png"), (b, "dark-empty.png")] {
            theme::SIMULATED.set(Some(p));
            SendMessageW(hwnd, WM_SETTINGCHANGE, 0, 0);
            assert_eq!(theme::current(), p);
            snapshot(hwnd, path);
        }
        run_scan(hwnd, Source::Bytes(fixture(false), false));
        let expected = STATE.with_borrow(|s| s.text().unwrap().to_owned());
        SendMessageW(edit, EM_SETSEL, 2, 12);
        for (p, message, path) in [
            (a, WM_THEMECHANGED, "light.png"),
            (b, WM_SETTINGCHANGE, "dark.png"),
            (d, WM_DWMCOLORIZATIONCOLORCHANGED, "accent.png"),
            (c, WM_SYSCOLORCHANGE, "contrast.png"),
        ] {
            theme::SIMULATED.set(Some(p));
            SendMessageW(hwnd, message, 0, 0);
            SendMessageW(hwnd, WM_TIMER, 3, 0);
            assert_eq!(theme::current(), p);
            assert_eq!(
                STATE.with_borrow(|s| s.text().unwrap().to_owned()),
                expected
            );
            assert_eq!(SendMessageW(edit, EM_GETSEL, 0, 0), 2 | (12 << 16));
            let dc = GetDC(edit);
            let brush = SendMessageW(hwnd, WM_CTLCOLORSTATIC, dc as usize, edit as isize) as HBRUSH;
            assert!(!brush.is_null());
            assert_eq!(GetTextColor(dc), ui::color(p.ink));
            assert_eq!(GetBkColor(dc), ui::color(p.card));
            ReleaseDC(edit, dc);
            SendMessageW(edit, EM_SETSEL, 0, 0);
            snapshot(hwnd, path);
            SendMessageW(edit, EM_SETSEL, 2, 12);
        }
        theme::SIMULATED.set(None);
        SendMessageW(hwnd, WM_ACTIVATEAPP, 1, 0);
        assert_eq!(theme::current(), actual);
        DestroyWindow(hwnd);
    }
}
#[test]
fn window_and_actions() {
    unsafe {
        let hwnd = window();
        assert!(
            !hwnd.is_null(),
            "Window initialization failed: {:?}",
            std::io::Error::last_os_error()
        );
        assert_eq!(IsWindowEnabled(GetDlgItem(hwnd, COPY)), 0);
        snapshot(hwnd, "empty.png");
        let sample = fixture(true);
        if let Some(folder) = std::env::var_os("QR_TEST_OUTPUT") {
            std::fs::write(
                std::path::PathBuf::from(folder).join("fixture.png"),
                &sample,
            )
            .unwrap();
        }
        run_scan(hwnd, Source::Bytes(sample, false));
        assert_eq!(STATE.with_borrow(|s| s.pages.len()), 2);
        let mut buf = [0u16; 100];
        let edit = GetDlgItem(hwnd, RESULT);
        let n = GetWindowTextW(edit, buf.as_mut_ptr(), 100);
        assert_eq!(
            String::from_utf16_lossy(&buf[..n as usize]),
            "https://example.org/qr?test=1"
        );
        assert_ne!(IsWindowEnabled(GetDlgItem(hwnd, COPY)), 0);
        SendMessageW(hwnd, WM_COMMAND, NEXT as usize, 0);
        assert_eq!(STATE.with_borrow(|s| s.index), 1);
        snapshot(hwnd, "decoded.png");
        SendMessageW(hwnd, WM_COMMAND, CLEAR as usize, 0);
        assert_eq!(GetWindowTextLengthW(edit), 0);
        assert_eq!(IsWindowEnabled(GetDlgItem(hwnd, COPY)), 0);
        run_scan(hwnd, Source::Bytes(vec![0, 1, 2, 3], false));
        assert!(STATE.with_borrow(|s| s.error.is_some()));
        let mut data = Cursor::new(vec![]);
        RgbaImage::new(50, 50)
            .write_to(&mut data, ImageFormat::Png)
            .unwrap();
        run_scan(hwnd, Source::Bytes(data.into_inner(), false));
        snapshot(hwnd, "nocode.png");
        assert!(STATE.with_borrow(|s| s.text().is_none()));
        assert_eq!(IsWindowEnabled(GetDlgItem(hwnd, COPY)), 0);
        DestroyWindow(hwnd);
    }
}
