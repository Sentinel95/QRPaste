//! AppKit drawing primitives for the same logical canvas that Win32 paints.
//! All coordinates are in a flipped view. Use backing pixels only for QR modules.
use super::native::*;
use qr_paste::{
    desktop::*,
    encode::Code,
    paint::{Align, Surface},
};

pub fn bounds([x, y, w, h]: Area) -> Rect {
    rect(x as f64, y as f64, w as f64, h as f64)
}

pub unsafe fn rgb(c: u32) -> Id {
    let channel = |n: u32| ((c >> n) & 255) as f64 / 255.;
    obj!(
        class("NSColor"),
        "colorWithSRGBRed:green:blue:alpha:",
        channel(16),
        channel(8),
        channel(0),
        1.0f64
    )
}

pub unsafe fn palette(view: Id) -> Palette {
    let appearance = obj!(view, "effectiveAppearance");
    let names = strings(&["NSAppearanceNameAqua", "NSAppearanceNameDarkAqua"]);
    let best = obj!(appearance, "bestMatchFromAppearancesWithNames:", names);
    let dark = str_of(best) == "NSAppearanceNameDarkAqua";
    let space = obj!(class("NSColorSpace"), "sRGBColorSpace");
    let accent = obj!(color("controlAccentColor"), "colorUsingColorSpace:", space);
    let mut base = 0x0067c0;
    if !accent.is_null() {
        let ch = |key: &str| (msg!(f64, accent, key).clamp(0., 1.) * 255.).round() as u32;
        base = (ch("redComponent") << 16) | (ch("greenComponent") << 8) | ch("blueComponent");
    }
    let ws = obj!(class("NSWorkspace"), "sharedWorkspace");
    if msg!(bool, ws, "accessibilityDisplayShouldIncreaseContrast") {
        return if dark {
            Palette::contrast_theme(0, 0xffffff, 0xffffff, 0, 0xbcbcbc)
        } else {
            Palette::contrast_theme(0xffffff, 0, 0, 0xffffff, 0x606060)
        };
    }
    Palette::standard(dark, base)
}

pub unsafe fn font(size: i32, weight: i32) -> Id {
    let weight = match weight {
        700.. => 0.40,
        600.. => 0.30,
        500.. => 0.18,
        _ => 0.0,
    };
    obj!(
        class("NSFont"),
        "systemFontOfSize:weight:",
        size as f64,
        weight
    )
}
unsafe fn path(rect: Rect, radius: f64) -> Id {
    if radius == 0. {
        obj!(class("NSBezierPath"), "bezierPathWithRect:", rect)
    } else {
        obj!(
            class("NSBezierPath"),
            "bezierPathWithRoundedRect:xRadius:yRadius:",
            rect,
            radius,
            radius
        )
    }
}

// Use explicit line artwork for the toolbar. The Windows icon font is not installed on Mac.
unsafe fn icon(code: char, r: Area, size: i32, ink: u32) {
    let lines: &[&[(u8, u8)]] = match code {
        '\u{e77f}' => &[
            &[(8, 3), (4, 3), (3, 4), (3, 21), (4, 22), (10, 22)],
            &[(8, 2), (16, 2), (16, 6), (8, 6), (8, 2)],
            &[(16, 3), (19, 3), (20, 4), (20, 7)],
            &[(12, 10), (22, 10), (22, 22), (12, 22), (12, 10)],
        ],
        '\u{e8da}' => &[
            &[
                (8, 20),
                (3, 20),
                (2, 19),
                (2, 5),
                (3, 4),
                (10, 4),
                (13, 7),
                (21, 7),
                (22, 8),
                (22, 12),
            ],
            &[(2, 10), (21, 10)],
            &[
                (11, 16),
                (14, 13),
                (20, 13),
                (23, 16),
                (23, 20),
                (20, 23),
                (14, 23),
                (11, 20),
                (11, 16),
            ],
            &[(15, 20), (20, 15), (16, 15)],
            &[(20, 15), (20, 19)],
        ],
        '\u{e74d}' => &[
            &[(2, 6), (22, 6)],
            &[(9, 5), (9, 2), (15, 2), (15, 5)],
            &[(5, 6), (6, 21), (7, 22), (17, 22), (18, 21), (19, 6)],
            &[(10, 10), (10, 18)],
            &[(14, 10), (14, 18)],
        ],
        '\u{e8c8}' => &[
            &[
                (7, 6),
                (4, 6),
                (3, 7),
                (3, 21),
                (4, 22),
                (15, 22),
                (16, 21),
                (16, 19),
            ],
            &[
                (9, 3),
                (10, 2),
                (20, 2),
                (21, 3),
                (21, 16),
                (20, 17),
                (10, 17),
                (9, 16),
                (9, 3),
            ],
        ],
        '\u{e74e}' => &[
            &[(3, 2), (17, 2), (22, 7), (22, 22), (3, 22), (3, 2)],
            &[(7, 2), (7, 9), (16, 9), (16, 2)],
            &[(7, 22), (7, 14), (18, 14), (18, 22)],
        ],
        '\u{e76b}' => &[&[(16, 3), (7, 12), (16, 21)]],
        '\u{e76c}' => &[&[(8, 3), (17, 12), (8, 21)]],
        '\u{e73e}' => &[&[(3, 12), (9, 18), (21, 6)]],
        '\u{e7ba}' => &[
            &[(12, 2), (23, 22), (1, 22), (12, 2)],
            &[(12, 9), (12, 14)],
            &[(12, 17), (12, 18)],
        ],
        '\u{e8c6}' => &[
            &[
                (3, 2),
                (15, 16),
                (14, 19),
                (16, 22),
                (20, 22),
                (22, 19),
                (21, 16),
                (18, 15),
                (15, 16),
            ],
            &[
                (21, 2),
                (9, 16),
                (10, 19),
                (8, 22),
                (4, 22),
                (2, 19),
                (3, 16),
                (6, 15),
                (9, 16),
            ],
        ],
        '\u{e8c1}' => &[
            &[(2, 5), (18, 5)],
            &[(10, 2), (10, 5)],
            &[(15, 5), (12, 11), (7, 16), (3, 18)],
            &[(5, 9), (11, 16)],
            &[(12, 22), (17, 10), (22, 22)],
            &[(14, 18), (20, 18)],
        ],
        '\u{e8a7}' => &[
            &[(13, 3), (21, 3), (21, 11)],
            &[(21, 3), (3, 21)],
            &[(3, 13), (3, 21), (11, 21)],
        ],
        _ => &[
            &[
                (2, 12),
                (5, 5),
                (12, 2),
                (19, 5),
                (22, 12),
                (19, 19),
                (12, 22),
                (5, 19),
                (2, 12),
            ],
            &[(12, 6), (12, 12), (17, 14)],
        ],
    };
    let area = bounds(r);
    let unit = size as f64 / 24.;
    let point = |(x, y): (u8, u8)| Point {
        x: area.x + area.w / 2. + (x as f64 - 12.) * unit,
        y: area.y + area.h / 2. + (y as f64 - 12.) * unit,
    };
    let p = obj!(class("NSBezierPath"), "bezierPath");
    for line in lines {
        set!(p, "moveToPoint:", point(line[0]));
        for pt in &line[1..] {
            set!(p, "lineToPoint:", point(*pt))
        }
    }
    set!(p, "setLineWidth:", (unit * 1.65).max(1.));
    set!(p, "setLineCapStyle:", 1isize);
    set!(p, "setLineJoinStyle:", 1isize);
    set!(rgb(ink), "setStroke");
    set!(p, "stroke");
}

/// Call only in drawRect, where AppKit supplies the current graphics context.
pub struct MacCanvas(pub f64);
impl Surface for MacCanvas {
    fn mac_keys(&self) -> bool {
        true
    }
    fn logo(&self, _: Area) {} // NSImageView uses the original, multi-resolution application icon.
    fn fill(&self, r: Area, c: u32) {
        unsafe {
            set!(rgb(c), "setFill");
            set!(path(bounds(r), 0.), "fill");
        }
    }
    fn box_at(&self, r: Area, fill: u32, border: u32, radius: i32) {
        unsafe {
            let mut area = bounds(r);
            let outline = fill != border && area.w > 1. && area.h > 1.;
            if outline {
                area.x += 0.5;
                area.y += 0.5;
                area.w -= 1.;
                area.h -= 1.;
            }
            let p = path(area, (radius as f64).min(area.w.min(area.h) / 2.));
            set!(rgb(fill), "setFill");
            set!(p, "fill");
            if outline {
                set!(rgb(border), "setStroke");
                set!(p, "setLineWidth:", 1.0f64);
                set!(p, "stroke");
            }
        }
    }
    fn label(&self, text: &str, r: Area, size: i32, weight: i32, c: u32, align: Align) {
        unsafe {
            if let Some(ch @ '\u{e000}'..='\u{f8ff}') = text.chars().next() {
                icon(ch, r, size, c);
                return;
            }
            if text.is_empty() || r[2] <= 0 {
                return;
            }
            let area = bounds(r);
            let attrs = obj!(class("NSMutableDictionary"), "dictionary");
            set!(attrs, "setObject:forKey:", font(size, weight), ns("NSFont"));
            set!(attrs, "setObject:forKey:", rgb(c), ns("NSColor"));
            let mut s = ns(text);
            let mut sz = msg!(Size, s, "sizeWithAttributes:", attrs);
            if sz.w > area.w {
                set!(
                    attrs,
                    "setObject:forKey:",
                    font(size - 1, weight),
                    ns("NSFont")
                );
                sz = msg!(Size, s, "sizeWithAttributes:", attrs);
                let mut sub = text;
                while sz.w > area.w && !sub.is_empty() {
                    sub = &sub[..sub.char_indices().next_back().unwrap().0];
                    s = ns(&format!("{sub}…"));
                    sz = msg!(Size, s, "sizeWithAttributes:", attrs);
                }
            }
            // Measured placement avoids the architecture-dependent NSTextAlignment constants.
            let (x, y) = super::model::text_origin(r, sz.w, sz.h, align, self.0);
            set!(s, "drawAtPoint:withAttributes:", Point { x, y }, attrs);
        }
    }
    fn generated(&self, qr: &Code, r: Area) -> bool {
        unsafe {
            let Some(grid) = super::model::grid(r, qr.n, self.0) else {
                self.label(
                    "Enlarge the window for a preview",
                    r,
                    13,
                    600,
                    0x333333,
                    Align::Center,
                );
                return true;
            };
            let p = obj!(class("NSBezierPath"), "bezierPath");
            for (y, row) in qr.modules.chunks(qr.n).enumerate() {
                let mut x = 0;
                while x < row.len() {
                    if row[x] == 0 {
                        x += 1;
                        continue;
                    }
                    let start = x;
                    while x < row.len() && row[x] != 0 {
                        x += 1;
                    }
                    let a = grid.area(start, y, x - start);
                    set!(p, "appendBezierPathWithRect:", rect(a[0], a[1], a[2], a[3]));
                }
            }
            set!(rgb(0), "setFill");
            set!(p, "fill");
            grid.unit < 2
        }
    }
}
