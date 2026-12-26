use image::{ImageEncoder, ImageReader, Limits};
use qr_paste::{Payload, encode, scan};
use std::{
    io::{Cursor, Read},
    path::PathBuf,
};
pub const MAX: usize = 128 * 1024 * 1024;
const BAD: &str = "Choose a valid image or paste a screenshot.";
const BIG: &str = "Image too large. Try a smaller screenshot.";
pub enum Input {
    Bytes(Vec<u8>),
    File(PathBuf),
}
pub struct Page {
    pub preview: Vec<u8>,
    pub value: Option<Payload>,
}
use qr_paste::{
    desktop::{Area, Draft},
    paint::Align,
};

pub fn draft(text: &str) -> Draft {
    let mut draft = Draft::default();
    if !text.is_empty() {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        draft.bytes = text.len();
        match encode::generate(&text) {
            Ok(code) => draft.code = Some(code),
            Err(message) => draft.error = Some(message),
        }
    }
    draft
}

pub fn png(code: &encode::Code) -> Result<Vec<u8>, &'static str> {
    let im = code.image();
    let mut png = vec![];
    image::codecs::png::PngEncoder::new_with_quality(
        &mut png,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::NoFilter,
    )
    .write_image(&im, im.width(), im.height(), image::ExtendedColorType::L8)
    .map_err(|_| "Unable to create the PNG.")?;
    Ok(png)
}
pub fn process(source: Input) -> Result<Vec<Page>, &'static str> {
    let bytes = match source {
        Input::File(path) => {
            let f = std::fs::File::open(path).map_err(|_| "Unable to open that image.")?;
            if !f.metadata().is_ok_and(|m| m.is_file()) {
                return Err(BAD);
            }
            let mut out = Vec::new();
            f.take((MAX + 1) as u64)
                .read_to_end(&mut out)
                .map_err(|_| BAD)?;
            out
        }
        Input::Bytes(b) => b,
    };
    if bytes.len() > MAX {
        return Err(BIG);
    }
    let reader = || {
        ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()
            .map_err(|_| BAD)
    };
    let (w, h) = reader()?.into_dimensions().map_err(|_| BAD)?;
    if w == 0 || h == 0 {
        return Err(BAD);
    }
    if w > 16384 || h > 16384 || u64::from(w) * u64::from(h) > 32_000_000 {
        return Err(BIG);
    }
    let mut r = reader()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(192 * 1024 * 1024);
    r.limits(limits);
    let mut src = r.decode().map_err(|_| BAD)?.into_rgba8();
    for p in src.pixels_mut() {
        let a = u32::from(p[3]);
        if a != 255 {
            for ch in 0..3 {
                p[ch] = ((u32::from(p[ch]) * a + 255 * (255 - a) + 127) / 255) as u8
            }
            p[3] = 255;
        }
    }
    let hits = scan(&image::imageops::grayscale(&src));
    let thumb = |x, y, w: u32, h: u32| {
        let c = image::imageops::crop_imm(&src, x, y, w, h);
        let size = w.max(h).min(1024);
        let t = if w.max(h) > size {
            image::imageops::thumbnail(
                &*c,
                (w * size / w.max(h)).max(1),
                (h * size / w.max(h)).max(1),
            )
        } else {
            c.to_image()
        };
        let mut b = vec![];
        image::codecs::png::PngEncoder::new(&mut b)
            .write_image(&t, t.width(), t.height(), image::ExtendedColorType::Rgba8)
            .map_err(|_| BAD)?;
        Ok::<_, &'static str>(b)
    };
    if hits.is_empty() {
        return Ok(vec![Page {
            preview: thumb(0, 0, w, h)?,
            value: None,
        }]);
    }
    hits.into_iter()
        .map(|hit| {
            let (cx, cy) = hit.center;
            let radius = (hit.side / 2).max(12);
            let x = cx.saturating_sub(radius);
            let y = cy.saturating_sub(radius);
            Ok(Page {
                preview: thumb(x, y, w.min(cx + radius) - x, h.min(cy + radius) - y)?,
                value: Some(hit.result),
            })
        })
        .collect()
}

pub fn text_origin([x, y, w, h]: Area, tw: f64, th: f64, align: Align, scale: f64) -> (f64, f64) {
    let snap = |n: f64| (n * scale).round() / scale;
    let offset = match align {
        Align::Left => 0.,
        Align::Center => (w as f64 - tw) / 2.,
    };
    (
        snap(x as f64 + offset),
        snap(y as f64 + (h as f64 - th) / 2.),
    )
}

pub struct Grid {
    x: i32,
    y: i32,
    pub unit: i32,
    scale: f64,
}
impl Grid {
    pub fn area(&self, x: usize, y: usize, len: usize) -> [f64; 4] {
        [
            self.x + x as i32 * self.unit,
            self.y + y as i32 * self.unit,
            len as i32 * self.unit,
            self.unit,
        ]
        .map(|n| n as f64 / self.scale)
    }
}
pub fn grid([x, y, w, h]: Area, side: usize, scale: f64) -> Option<Grid> {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let side = side as i32;
    let unit = px(w.min(h) - 6) / (side + 8);
    if unit <= 0 {
        return None;
    }
    Some(Grid {
        x: px(x) + (px(w) - unit * side) / 2,
        y: px(y) + (px(h) - unit * side) / 2,
        unit,
        scale,
    })
}
