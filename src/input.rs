//! Native clipboard and file access. The viewer never subscribes to clipboard changes.
#![allow(unsafe_op_in_unsafe_fn)]
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, codecs::bmp::BmpDecoder};
use qr_paste::{Payload, scan};
use std::{
    ffi::OsString,
    io::{Cursor, Read},
    mem::size_of,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    ptr::*,
    thread,
    time::Duration,
};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::Memory::*,
        UI::{Controls::Dialogs::*, Shell::*},
    },
    core::w,
};

#[cfg(test)]
use crate::mock_clipboard::*;
#[cfg(not(test))]
use windows_sys::Win32::System::DataExchange::*;

const MAX: usize = 128 * 1024 * 1024;
const LARGE: &str = "Image too large. Try snipping just the QR code.";
const BAD: &str = "Can't read this image. Try PNG, JPEG, BMP, GIF or WebP.";
const BUSY: &str = "Clipboard busy. Try pasting again.";
const EMPTY: &str = "No image on the clipboard. Copy an image or take a snip first.";
const COPY_FAIL: &str = "Couldn't copy the result. Try again.";
const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const CF_HDROP: u32 = 15;
const CF_DIBV5: u32 = 17;

type Result<T> = std::result::Result<T, &'static str>;
pub enum Source {
    File(PathBuf),
    Bytes(Vec<u8>, bool),
}
pub struct Picture {
    pub w: i32,
    pub h: i32,
    pub bgra: Vec<u8>,
}
pub struct Page {
    pub thumb: Picture,
    pub payload: Option<Payload>,
}

struct Clipboard;
impl Clipboard {
    unsafe fn open(hwnd: HWND) -> Result<Self> {
        for _ in 0..10 {
            if OpenClipboard(hwnd) != 0 {
                return Ok(Self);
            }
            thread::sleep(Duration::from_millis(8));
        }
        Err(BUSY)
    }
}
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}

pub unsafe fn paste(hwnd: HWND) -> Result<Source> {
    let _guard = Clipboard::open(hwnd)?;
    let mut error = EMPTY;
    for fmt in [
        RegisterClipboardFormatW(w!("PNG")),
        RegisterClipboardFormatW(w!("image/png")),
        CF_DIBV5,
        CF_DIB,
    ] {
        if fmt == 0 || IsClipboardFormatAvailable(fmt) == 0 {
            continue;
        }
        let h = GetClipboardData(fmt);
        if h.is_null() {
            continue;
        }
        let size = GlobalSize(h);
        if size > MAX {
            error = LARGE;
            continue;
        }
        if size == 0 {
            continue;
        }
        let addr = GlobalLock(h);
        if addr.is_null() {
            continue;
        }
        let bytes = std::slice::from_raw_parts(addr.cast::<u8>(), size).to_vec();
        GlobalUnlock(h);
        let dib = fmt == CF_DIB || fmt == CF_DIBV5;
        if !dib && !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            continue;
        }
        return Ok(Source::Bytes(bytes, dib));
    }
    if IsClipboardFormatAvailable(CF_HDROP) != 0 {
        let h = GetClipboardData(CF_HDROP);
        if !h.is_null() {
            return drop_file(h).ok_or(BAD);
        }
    }
    Err(error)
}
pub unsafe fn copy(hwnd: HWND, text: &str) -> Result<()> {
    let mut data: Vec<u16> = text.encode_utf16().collect();
    data.push(0);
    let _guard = Clipboard::open(hwnd)?;
    let h = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
    if h.is_null() {
        return Err(COPY_FAIL);
    }
    let p = GlobalLock(h);
    if p.is_null() {
        GlobalFree(h);
        return Err(COPY_FAIL);
    }
    copy_nonoverlapping(data.as_ptr(), p.cast(), data.len());
    GlobalUnlock(h);
    if EmptyClipboard() == 0 || SetClipboardData(CF_UNICODETEXT, h).is_null() {
        GlobalFree(h);
        return Err(COPY_FAIL);
    }
    Ok(())
}
pub unsafe fn drop_file(h: HDROP) -> Option<Source> {
    let mut buf = vec![0u16; 32768];
    let n = DragQueryFileW(h, 0, buf.as_mut_ptr(), buf.len() as u32) as usize;
    if n == 0 || n >= buf.len() - 1 {
        return None;
    }
    Some(Source::File(OsString::from_wide(&buf[..n]).into()))
}
pub unsafe fn choose(hwnd: HWND) -> Option<Source> {
    let mut buf = vec![0u16; 32768];
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrTitle: w!("Open a QR image"),
        lpstrFilter: w!("Images\0*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.webp\0All files\0*.*\0\0"),
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        Flags: OFN_NOCHANGEDIR
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_EXPLORER
            | OFN_DONTADDTORECENT,
        ..Default::default()
    };
    if GetOpenFileNameW(&mut dlg) == 0 {
        return None;
    }
    let n = buf.iter().position(|&x| x == 0)?;
    Some(Source::File(OsString::from_wide(&buf[..n]).into()))
}

fn decode_bytes(bytes: &[u8], dib: bool) -> Result<DynamicImage> {
    if bytes.len() > MAX {
        return Err(LARGE);
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(192 * 1024 * 1024);
    let cursor = Cursor::new(bytes);
    let check = |(w, h): (u32, u32)| {
        if w == 0 || h == 0 {
            Err(BAD)
        } else if w > 16384 || h > 16384 || w as u64 * h as u64 > 32_000_000 {
            Err(LARGE)
        } else {
            Ok(())
        }
    };
    if dib {
        // A clipboard bitmap starts with its DIB, without the 14-byte BMP file header.
        // Read the common BGR/BGRA layouts directly, including top-down CF_DIBV5.
        if bytes.len() >= 40 {
            let u32at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
            let header = u32at(0) as usize;
            let w = u32at(4);
            let signed_h = u32at(8) as i32;
            let h = signed_h.unsigned_abs();
            let bpp = u16::from_le_bytes([bytes[14], bytes[15]]);
            let compression = u32at(16);
            if matches!(header, 40 | 52 | 56 | 108 | 124)
                && matches!(bpp, 24 | 32)
                && matches!(compression, 0 | 3 | 6)
            {
                check((w, h))?;
                if header > bytes.len() {
                    return Err(BAD);
                }
                let masks = if header == 40 {
                    match compression {
                        3 => 12,
                        6 => 16,
                        _ => 0,
                    }
                } else {
                    0
                };
                let start = header + masks + u32at(32) as usize * 4;
                let step = bpp as usize / 8;
                let stride = (w as usize * step).next_multiple_of(4);
                if start + stride * h as usize > bytes.len() {
                    return Err(BAD);
                }
                let alpha = step == 4 && header + masks >= 56 && u32at(52) == 0xff000000;
                let rgb_order = compression != 0 && u32at(40) == 0xff && u32at(48) == 0xff0000;
                let rgba = image::RgbaImage::from_fn(w, h, |x, y| {
                    let row = if signed_h < 0 { y } else { h - y - 1 };
                    let i = start + row as usize * stride + x as usize * step;
                    let a = if alpha { bytes[i + 3] } else { 255 };
                    let (r, b) = if rgb_order { (0, 2) } else { (2, 0) };
                    image::Rgba([bytes[i + r], bytes[i + 1], bytes[i + b], a])
                });
                return Ok(DynamicImage::ImageRgba8(rgba));
            }
        }
        let mut d = BmpDecoder::new_without_file_header(cursor).map_err(|_| BAD)?;
        check(d.dimensions())?;
        d.set_limits(limits).map_err(|_| LARGE)?;
        DynamicImage::from_decoder(d).map_err(|_| BAD)
    } else {
        let mut reader = ImageReader::new(cursor)
            .with_guessed_format()
            .map_err(|_| BAD)?;
        reader.limits(limits);
        let decoder = reader.into_decoder().map_err(|_| BAD)?;
        check(decoder.dimensions())?;
        DynamicImage::from_decoder(decoder).map_err(|_| BAD)
    }
}
fn picture(img: &image::RgbaImage) -> Picture {
    // Retain detail for larger displays. The decoder always uses the full image.
    let ratio = (1440. / img.width().max(img.height()) as f64).min(1.);
    let w = (img.width() as f64 * ratio).round().max(1.) as u32;
    let h = (img.height() as f64 * ratio).round().max(1.) as u32;
    let mut bgra = image::imageops::thumbnail(img, w, h).into_raw();
    for p in bgra.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    Picture {
        w: w as i32,
        h: h as i32,
        bgra,
    }
}
pub fn process(source: Source) -> Result<Vec<Page>> {
    let mut img = match source {
        Source::File(path) => {
            let mut bytes = Vec::new();
            let f = std::fs::File::open(path)
                .map_err(|_| "Can't open this file. Try another image.")?;
            if !f.metadata().is_ok_and(|m| m.is_file()) {
                return Err(BAD);
            }
            f.take((MAX + 1) as u64)
                .read_to_end(&mut bytes)
                .map_err(|_| BAD)?;
            decode_bytes(&bytes, false)?
        }
        Source::Bytes(data, dib) => decode_bytes(&data, dib)?,
    }
    .into_rgba8();
    // Old DIB producers occasionally leave all alpha bytes zero.
    let no_alpha = img.pixels().all(|p| p[3] == 0);
    for p in img.pixels_mut() {
        let a = p[3] as u32;
        if a < 255 && !no_alpha {
            for i in 0..3 {
                p[i] = ((p[i] as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
            }
        }
        p[3] = 255;
    }
    let gray = image::imageops::grayscale(&img);
    let results = scan(&gray);
    if results.is_empty() {
        return Ok(vec![Page {
            thumb: picture(&img),
            payload: None,
        }]);
    }
    Ok(results
        .into_iter()
        .map(|found| {
            let (x, y) = found.center;
            let r = (found.side / 2).max(12);
            let left = x.saturating_sub(r);
            let top = y.saturating_sub(r);
            let width = (x + r).min(img.width()) - left;
            let height = (y + r).min(img.height()) - top;
            let crop = image::imageops::crop_imm(&img, left, top, width, height).to_image();
            Page {
                thumb: picture(&crop),
                payload: Some(found.result),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_dib() {
        let grid = include_bytes!("../tests/link.bin");
        let width = 99usize;
        for (header, bpp) in [(40usize, 24usize), (40, 32), (124, 32)] {
            for bottom_up in [true, false] {
                let stride = (width * bpp / 8).next_multiple_of(4);
                let mut d = vec![0; header + stride * width];
                d[0] = header as u8;
                d[4] = width as u8;
                d[8..12].copy_from_slice(&(if bottom_up { 99i32 } else { -99 }).to_le_bytes());
                d[12] = 1;
                d[14] = bpp as u8;
                if header == 124 {
                    d[16] = 3;
                    d[42] = 255;
                    d[45] = 255;
                    d[48] = 255;
                    d[55] = 255;
                }
                for y in 0..width {
                    for x in 0..width {
                        let row = if bottom_up { 98 - y } else { y };
                        let i = header + stride * row + x * bpp / 8;
                        let b = if grid[y / 3 * 33 + x / 3] == 1 {
                            0
                        } else {
                            255
                        };
                        d[i..i + 3].fill(b);
                        if header == 124 {
                            d[i + 3] = 255;
                        }
                    }
                }
                let pages = process(Source::Bytes(d, true)).unwrap();
                assert_eq!(
                    pages[0].payload.as_ref().unwrap().text,
                    "https://example.org/qr?test=1"
                );
            }
        }
    }
    #[test]
    fn common_inputs() {
        let grid = include_bytes!("../tests/link.bin");
        let mut img = image::RgbaImage::from_fn(246, 246, |x, y| {
            let i = y / 6;
            let j = x / 6;
            let b = if (4..37).contains(&i)
                && (4..37).contains(&j)
                && grid[((i - 4) * 33 + j - 4) as usize] == 1
            {
                0
            } else {
                255
            };
            image::Rgba([b, b, b, 255])
        });
        use image::ImageFormat::*;
        for fmt in [Bmp, Png, Jpeg, Gif, WebP, Png] {
            let mut cursor = Cursor::new(Vec::new());
            if fmt == Jpeg {
                DynamicImage::ImageRgba8(img.clone())
                    .to_rgb8()
                    .write_to(&mut cursor, fmt)
                    .unwrap();
            } else {
                img.write_to(&mut cursor, fmt).unwrap();
            }
            let bytes = cursor.into_inner();
            for dib in [false, true] {
                if dib && fmt != Bmp {
                    continue;
                }
                let src = Source::Bytes(bytes[if dib { 14 } else { 0 }..].to_vec(), dib);
                let pages = process(src).unwrap_or_else(|err| panic!("{fmt:?} dib={dib} {err}"));
                assert_eq!(
                    pages[0].payload.as_ref().unwrap().text,
                    "https://example.org/qr?test=1"
                );
            }
            if fmt == WebP {
                for p in img.pixels_mut() {
                    if p[0] == 255 {
                        *p = image::Rgba([0, 0, 0, 0])
                    }
                }
            }
        }
        assert!(process(Source::Bytes(vec![0; 24], true)).is_err());
        assert!(process(Source::Bytes(vec![1, 2, 3], false)).is_err());
    }
}
