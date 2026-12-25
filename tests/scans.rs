use image::{GrayImage, Luma, imageops};
use qr_paste::scan;

#[test]
fn dense_and_small_screenshots() {
    let patterns = include_bytes!("standard.bin");
    let mut p = 0;
    for v in 1usize..=40 {
        let n = v * 4 + 17;
        let count = (n * n).div_ceil(8);
        for level in 0..4 {
            let pixels: Vec<u8> = (0..n * n)
                .map(|i| (patterns[p + i / 8] >> (7 - i % 8)) & 1)
                .collect();
            p += count;
            let raster = raster(&pixels, 3);
            check(&raster, &format!("V{v:02}{level}"));
        }
    }
}
const LINK: &[u8] = include_bytes!("link.bin");
const URL: &str = "https://example.org/qr?test=1";
fn raster(grid: &[u8], k: u32) -> GrayImage {
    let n = (grid.len() as f64).sqrt() as u32;
    GrayImage::from_fn(n * k, n * k, |x, y| {
        Luma([if grid[((y / k) * n + x / k) as usize] == 1 {
            0
        } else {
            255
        }])
    })
}
fn check(g: &GrayImage, s: &str) {
    let found = scan(g);
    assert_eq!(
        found.len(),
        1,
        "{}x{} expected {s}, got {found:?}",
        g.width(),
        g.height()
    );
    assert_eq!(found[0].result.text, s);
}
#[test]
fn payloads() {
    let cases: [(&[u8], &str); 6] = [
        (LINK, URL),
        (
            include_bytes!("wifi.bin"),
            "WIFI:T:WPA;S:Home Office;P:example123;;",
        ),
        (include_bytes!("digits.bin"), "0001234567890"),
        (
            include_bytes!("utf8.bin"),
            "Kumusta, \u{4e16}\u{754c}! \u{1f44b}\nSecond line.",
        ),
        (
            include_bytes!("mixed.bin"),
            "ORDER 00123456789 \u{b7} sample",
        ),
        (include_bytes!("binary.bin"), "00 AB CD FF"),
    ];
    for (grid, s) in cases {
        for scale in [1, 2, 3, 7, 12] {
            check(&raster(grid, scale), s);
        }
    }
}
#[test]
fn screenshots() {
    let mut g = GrayImage::from_pixel(1920, 1080, Luma([238]));
    for i in 0..75 {
        for j in 0..170 {
            if (i * 77 + j * 41) % 11 < 6 {
                continue;
            }
            for dy in 0..7 {
                for dx in 0..4 {
                    g.put_pixel(70 + j * 6 + dx, 50 + i * 12 + dy, Luma([50]));
                }
            }
        }
    }
    imageops::replace(&mut g, &raster(LINK, 6), 1290, 237);
    check(&g, URL);
    imageops::replace(&mut g, &raster(include_bytes!("digits.bin"), 5), 1300, 575);
    let results = scan(&g);
    assert_eq!(results.len(), 2);
    assert_eq!(results[1].result.text, "0001234567890");
}
#[test]
fn transforms() {
    let mut g = raster(LINK, 7);
    check(&imageops::rotate90(&g), URL);
    check(&imageops::flip_horizontal(&g), URL);
    check(
        &imageops::resize(&g, 163, 163, imageops::FilterType::Triangle),
        URL,
    );
    check(&imageops::blur(&g, 1.4), URL);
    for y in 92..117 {
        for x in 92..117 {
            g.put_pixel(x, y, Luma([255]));
        }
    }
    check(&g, URL);
    imageops::invert(&mut g);
    check(&g, URL);
}
#[test]
fn rotated() {
    let g = raster(LINK, 8);
    for deg in [12f32, 30., 45., 74., 125., 195.] {
        let (s, c) = deg.to_radians().sin_cos();
        let rotated = GrayImage::from_fn(420, 420, |x, y| {
            let (x, y) = (x as f32 - 210., y as f32 - 210.);
            let (u, v) = (132. + c * x + s * y, 132. + c * y - s * x);
            if u >= 0. && v >= 0. && u < 264. && v < 264. {
                *g.get_pixel(u as u32, v as u32)
            } else {
                Luma([255])
            }
        });
        check(&rotated, URL);
    }
}
#[test]
fn negative() {
    for (w, h) in [(1, 1), (20, 80), (500, 500)] {
        assert!(scan(&GrayImage::new(w, h)).is_empty());
    }
    let mut seed = 0x43210001u32;
    let noise = GrayImage::from_fn(1280, 720, |_, _| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        Luma([(seed >> 24) as u8])
    });
    assert!(scan(&noise).is_empty());
}
