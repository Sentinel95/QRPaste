//! Exercise pure layout separately from the live HWND tests.
use crate::layout::*;
use crate::ui::px;
use windows_sys::Win32::Foundation::RECT;

#[test]
fn moving_to_a_smaller_display() {
    let target = RECT {
        left: -1366,
        top: 50,
        right: 0,
        bottom: 770,
    };
    let large = RECT {
        left: -1300,
        top: 120,
        right: 350,
        bottom: 1190,
    };
    assert_eq!(fit_bounds(large, target), Some([-1366, 50, 1366, 720]));
    let small = RECT {
        left: -1110,
        top: 80,
        right: -500,
        bottom: 540,
    };
    assert_eq!(fit_bounds(small, target), None);
    let offscreen = RECT {
        left: 920,
        top: 23,
        right: 1540,
        bottom: 503,
    };
    assert!(inside(
        fit_bounds(offscreen, target).unwrap(),
        [-1366, 50, 1366, 720]
    ));
    let snapped = RECT {
        left: -1374,
        top: 42,
        right: -683,
        bottom: 778,
    };
    assert_eq!(fit_bounds(snapped, target), None);
}

fn inside([x, y, w, h]: Area, [a, b, c, d]: Area) -> bool {
    w > 0 && h > 0 && x >= a && y >= b && x + w <= a + c && y + h <= b + d
}
fn separate([x, y, w, h]: Area, [a, b, c, d]: Area) -> bool {
    x + w <= a || a + c <= x || y + h <= b || b + d <= y
}
fn verify(l: Layout) {
    let scan = l.bounds(crate::SCAN_TAB);
    let create = l.bounds(crate::CREATE_TAB);
    let header = [0, 0, l.w, l.paste[1]];
    assert!(inside(scan, header) && inside(create, header) && separate(scan, create));
    assert!(scan[0] >= l.card[0] + if l.header_y < 30 { 132 } else { 158 });
    if l.w >= 590 {
        assert!(create[0] + create[2] <= l.w - l.card[0] - 97);
    }
    assert!(inside(l.bounds(crate::DRAFT), l.edit));
    let outer = [0, 0, l.w, l.h];
    let parts = [l.paste, l.open, l.clear, l.card];
    for (i, r) in parts.iter().enumerate() {
        assert!(inside(*r, outer), "{l:?}");
        for other in &parts[..i] {
            assert!(separate(*r, *other), "{l:?}")
        }
    }
    assert!(
        inside(l.preview, l.card) && inside(l.panel, l.card) && inside(l.rule, l.card),
        "{l:?}"
    );
    assert!(
        separate(l.preview, l.panel) && separate(l.preview, l.rule) && separate(l.panel, l.rule),
        "{l:?}"
    );
    assert!(l.edit[2] >= 296 && l.edit[3] >= 40, "{l:?}");
    let controls = [l.edit, l.back, l.next, l.copy];
    for (i, r) in controls.iter().enumerate() {
        assert!(inside(*r, l.panel), "{l:?}");
        for other in &controls[..i] {
            assert!(separate(*r, *other), "{l:?}");
        }
    }
}

#[test]
fn layout_sweep() {
    let mut count = 0;
    for w in (MIN_W..=2560).step_by(4).chain([
        353, 519, 520, 521, 599, 600, 601, 632, 768, 3440, 5120, 7680,
    ]) {
        for h in (MIN_H..=1500).step_by(4).chain([
            361,
            459,
            460,
            461,
            1080,
            2160,
            4320,
            w * 6 / 5,
            w * 6 / 5 + 1,
        ]) {
            verify(Layout::new(w, h));
            count += 1;
        }
    }
    eprintln!("{count} layout cases checked");
}
#[test]
fn placement_respects_taskbar_origin_and_scale() {
    for (w, h) in [
        (800, 552),
        (1280, 672),
        (1366, 728),
        (1920, 1032),
        (2560, 1392),
        (2560, 1032),
        (1080, 1872),
        (3440, 1392),
        (3840, 2088),
        (5120, 1392),
        (7680, 4224),
    ] {
        for d in [96, 120, 144, 168, 192, 240, 288] {
            let work = RECT {
                left: -w,
                top: 71,
                right: 0,
                bottom: 71 + h,
            };
            let border = (px(16, d), px(39, d));
            let result = startup(work, d, border);
            assert!(inside(result, [-w, 71, w, h]));
            let [x, y, ww, hh] = result;
            assert!((2 * x + ww + w).abs() <= 1 && (2 * (y - 71) + hh - h).abs() <= 1);
            let cw = ww - border.0;
            let ch = hh - border.1;
            let scale = scale_for(cw, ch, d);
            let layout = Layout::new(dip(cw, scale).max(MIN_W), dip(ch, scale).max(MIN_H));
            verify(layout);
            assert!(px(layout.w, scale) <= cw + 2 && px(layout.h, scale) <= ch + 2);
            if w >= 1280 && h >= 672 && d == 96 {
                assert!(cw > 632 && ch > 424);
                assert!(layout.preview[2] > 192 && layout.preview[3] > 192);
            }
        }
    }
}
