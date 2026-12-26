#[path = "../macos/model.rs"]
mod model;
use model::*;
use qr_paste::{
    desktop::*,
    encode::Code,
    paint::{Align, ButtonState, Screen, Surface},
};
use std::cell::RefCell;
fn create(s: &str) -> Result<Vec<u8>, &'static str> {
    let d = draft(s);
    png(&d.code.ok_or(d.error.unwrap_or("no text"))?)
}
#[test]
fn mac_png_and_paste() {
    for s in [
        "123",
        "https://example.org/q",
        "Kumusta! 👋\r\nMac 你好",
        "WIFI:T:WPA;S:sample;P:123;;",
        &"x".repeat(2953),
    ] {
        let png = create(s).unwrap();
        let image = image::load_from_memory(&png).unwrap();
        assert_eq!((image.width(), image.height()), (1024, 1024));
        let results = process(Input::Bytes(png)).unwrap();
        assert_eq!(
            results[0].value.as_ref().unwrap().text,
            s.replace("\r\n", "\n")
        );
        assert!(image::load_from_memory(&results[0].preview).is_ok());
    }
    assert!(create("").is_err());
    assert!(create(&"x".repeat(2954)).is_err());
    assert!(process(Input::Bytes(vec![0, 3, 4])).is_err());
}
#[test]
fn mac_files_and_screenshots() {
    let mut dir = std::env::temp_dir();
    dir.push(format!("qr-paste-{}-sample.png", std::process::id()));
    let img = image::load_from_memory(&create("Select me").unwrap())
        .unwrap()
        .into_luma8();
    let mut screen = image::GrayImage::from_pixel(2240, 1150, image::Luma([238]));
    image::imageops::replace(&mut screen, &img, 50, 50);
    let other = image::load_from_memory(&create("Second").unwrap())
        .unwrap()
        .into_luma8();
    image::imageops::replace(&mut screen, &other, 1160, 50);
    screen.save(&dir).unwrap();
    let mut got = process(Input::File(dir.clone()))
        .unwrap()
        .into_iter()
        .map(|p| p.value.unwrap().text)
        .collect::<Vec<_>>();
    std::fs::remove_file(dir).unwrap();
    got.sort();
    assert_eq!(got, ["Second", "Select me"]);
}

#[test]
fn mac_adaptive_canvas() {
    for w in (MIN_W..=3480).step_by(4) {
        for h in (MIN_H..=2000).step_by(12) {
            let l = Layout::new(w, h);
            let [x, y, p, q] = l.preview;
            let [a, b, c, d] = l.panel;
            assert!(p >= 140 && q >= 42 && c >= 296 && d >= 120, "{l:?}");
            assert!(x + p <= a || y + q <= b);
            assert!(a + c <= w - l.card[0] && b + d <= h - 40);
            assert!(l.bounds(COPY) == l.bounds(SAVE));
            assert_eq!(l.bounds(OPEN), l.bounds(USE_SCAN));
            assert_eq!(l.bounds(PASTE), l.bounds(TEXT_PASTE));
            assert!(l.bounds(DRAFT)[3] >= 26);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Op {
    Box(Area, u32, u32, i32),
    Fill(Area, u32),
    Logo(Area),
    Text(String, Area, i32, i32, u32, Align),
    Qr(Area, usize),
}
struct Record(bool, RefCell<Vec<Op>>);
impl Surface for Record {
    fn mac_keys(&self) -> bool {
        self.0
    }
    fn logo(&self, r: Area) {
        self.1.borrow_mut().push(Op::Logo(r))
    }
    fn box_at(&self, r: Area, f: u32, b: u32, n: i32) {
        self.1.borrow_mut().push(Op::Box(r, f, b, n))
    }
    fn fill(&self, r: Area, f: u32) {
        self.1.borrow_mut().push(Op::Fill(r, f))
    }
    fn label(&self, t: &str, r: Area, size: i32, weight: i32, c: u32, a: Align) {
        self.1
            .borrow_mut()
            .push(Op::Text(t.into(), r, size, weight, c, a))
    }
    fn generated(&self, code: &Code, r: Area) -> bool {
        self.1.borrow_mut().push(Op::Qr(r, code.n));
        false
    }
}
fn record(mac: bool, l: &Layout, s: &Screen, p: Palette) -> Vec<Op> {
    let canvas = Record(mac, RefCell::default());
    canvas.render(s, l, p);
    for id in [
        SCAN_TAB, CREATE_TAB, CLEAR, PASTE, OPEN, COPY, TEXT_PASTE, USE_SCAN, SAVE, BACK, NEXT,
    ] {
        let bits = ButtonState {
            create: s.create,
            disabled: matches!(id, COPY | USE_SCAN) && s.value.is_none(),
            ..ButtonState::default()
        };
        canvas.button(id, l.bounds(id), p, bits);
    }
    canvas.1.into_inner()
}
#[test]
fn scan_and_create_have_one_outline_with_or_without_keyboard_focus() {
    // The MacBook capture shows an 826 x 530 point client area at 2x.
    for (w, h) in [(826, 530), (967, 554), (512, 700), (MIN_W, MIN_H)] {
        let layout = Layout::new(w, h);
        for dark in [false, true] {
            let p = Palette::standard(dark, 0x999999);
            for id in [SCAN_TAB, CREATE_TAB] {
                for focus in [false, true] {
                    let state = ButtonState {
                        create: id == CREATE_TAB,
                        focus,
                        ..ButtonState::default()
                    };
                    let surface = Record(true, RefCell::default());
                    let area = layout.bounds(id);
                    let [_, _, width, height] = area;
                    surface.button(id, area, p, state);
                    let shapes = surface.1.into_inner();
                    let outlines = shapes
                        .iter()
                        .filter_map(|op| match op {
                            Op::Box(r, fill, stroke, _) if fill != stroke => Some((*r, *stroke)),
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(
                        outlines,
                        [(
                            [1, 1, width - 2, height - 2],
                            if focus { p.ink } else { p.edge }
                        )]
                    );
                    assert!(shapes.contains(&Op::Box(
                        [width / 2 - 14, height - 4, 28, 3],
                        p.accent,
                        p.accent,
                        1,
                    )));
                }
            }
        }
    }
}
#[test]
fn mac_and_windows_have_matching_drawing_commands() {
    let blank = draft("");
    let ready = draft("Kumusta!\nThis is my first QR code.");
    let sample = process(Input::Bytes(
        create("https://example.org/qr?test=1").unwrap(),
    ))
    .unwrap();
    for (w, h) in [
        (826, 530),
        (967, 554),
        (967, 570),
        (900, 540),
        (1424, 892),
        (352, 360),
        (512, 520),
        (599, 660),
        (600, 660),
        (600, 725),
        (1100, 780),
    ] {
        let l = Layout::new(w, h);
        for dark in [true, false] {
            for create in [true, false] {
                for filled in [true, false] {
                    let s = Screen {
                        create,
                        focused: create,
                        draft: if filled { &ready } else { &blank },
                        pages: usize::from(filled),
                        value: if filled {
                            sample[0].value.as_ref()
                        } else {
                            None
                        },
                        index: 0,
                        busy: false,
                        error: None,
                        copied: false,
                    };
                    let pal = Palette::standard(dark, 0x0067c0);
                    let win = record(false, &l, &s, pal);
                    let mut mac = record(true, &l, &s, pal);
                    for op in &mut mac {
                        if let Op::Text(t, ..) = op {
                            assert!(!t.contains("Ctrl") && !t.contains("Win +"));
                            *t = t
                                .replace("⌘ +", "Ctrl +")
                                .replace("⇧⌃⌘4", "Win + Shift + S");
                        }
                    }
                    assert_eq!(
                        mac, win,
                        "{w}x{h} dark={dark} create={create} filled={filled}"
                    );
                }
            }
        }
    }
}
#[test]
fn screenshot_prompts_stay_centered_on_retina() {
    for (w, h) in [
        (967, 554),
        (967, 570),
        (900, 540),
        (512, 520),
        (600, 660),
        (1424, 892),
        (832, 1136),
    ] {
        let l = Layout::new(w, h);
        let [x, y, p, q] = l.preview;
        for create in [true, false] {
            let canvas = Record(true, RefCell::default());
            canvas.empty(false, l.preview, create, Palette::standard(true, 0x0067c0));
            let ops = canvas.1.into_inner();
            let mut labels = 0;
            for op in ops {
                if let Op::Text(_, r, .., align) = op {
                    labels += 1;
                    assert_eq!(align, Align::Center);
                    for scale in [1., 2.] {
                        for width in [72.25, 143.5, 175.75] {
                            let (left, top) = text_origin(r, width, 19., align, scale);
                            let mid = (x as f64 + p as f64 / 2.) * scale;
                            assert!(((left + width / 2.) * scale - mid).abs() <= 0.501);
                            assert!(top >= y as f64 && top + 19. <= (y + q) as f64);
                        }
                    }
                }
            }
            assert_eq!(labels, 2);
        }
    }
}
#[test]
fn crisp_grid_has_four_quiet_modules_on_each_edge() {
    for (w, h) in [(352, 360), (599, 660), (900, 540), (967, 554), (1424, 892)] {
        let rect = Layout::new(w, h).preview;
        let [x, y, w, h] = rect.map(f64::from);
        for scale in [1.0, 2.0] {
            for side in (21..=177).step_by(4) {
                let Some(g) = grid(rect, side, scale) else {
                    assert!((w.min(h) - 6.) * scale < (side + 8) as f64);
                    continue;
                };
                let [left, top, len, unit] = g.area(0, 0, side);
                for n in [left, top, len, unit] {
                    assert_eq!((n * scale).fract(), 0.)
                }
                assert!(left >= x + 4. * unit && top >= y + 4. * unit);
                assert!(left + len <= x + w - 4. * unit && top + len <= y + h - 4. * unit);
                assert!(((left + len / 2. - x - w / 2.) * scale).abs() <= 0.5);
                assert!(((top + len / 2. - y - h / 2.) * scale).abs() <= 0.5);
            }
        }
    }
}
