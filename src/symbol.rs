//! Model 2 format recovery, unmasking, and segment decoding.
use crate::ecc;

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Payload {
    pub text: String,
    pub kind: &'static str,
}

fn kind(text: &str) -> &'static str {
    let prefix = text
        .split_once(':')
        .map(|(p, _)| p.trim().to_ascii_lowercase())
        .unwrap_or_default();
    match prefix.as_str() {
        "http" | "https" | "ftp" => "Link",
        "wifi" => "Wi-Fi",
        "smsto" | "sms" | "mms" | "mmsto" => "Message",
        "tel" => "Phone",
        "mailto" | "matmsg" => "Email",
        "geo" => "Location",
        "mecard" | "vcard" => "Contact",
        "begin" if text.to_ascii_uppercase().starts_with("BEGIN:VCARD") => "Contact",
        "begin" => "Event",
        "otpauth" => "Authenticator",
        _ => "Text",
    }
}

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
}
impl Bits<'_> {
    fn read(&mut self, n: usize) -> Option<usize> {
        let mut v = 0;
        for _ in 0..n {
            let b = *self.data.get(self.pos / 8)?;
            v = (v << 1) | ((b >> (7 - self.pos % 8)) & 1) as usize;
            self.pos += 1;
        }
        Some(v)
    }
}

fn convert(data: &[u8], cp: u32) -> Option<String> {
    if data.is_empty() {
        return Some(String::new());
    }
    if cp == 0 || cp == 65001 {
        if let Ok(s) = std::str::from_utf8(data) {
            return Some(s.to_owned());
        }
        if cp == 65001 {
            return None;
        }
    }
    if cp == 0 || cp == 28591 {
        return Some(data.iter().map(|&b| b as char).collect());
    }
    if cp == 1201 {
        if !data.len().is_multiple_of(2) {
            return None;
        }
        let words: Vec<_> = data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_be_bytes([b[0], b[1]]))
            .collect();
        return String::from_utf16(&words).ok();
    }
    if cp == u32::MAX {
        return None;
    }
    convert_legacy(data, cp)
}

#[cfg(windows)]
fn convert_legacy(data: &[u8], cp: u32) -> Option<String> {
    let mut buf = vec![0u16; data.len() * 2];
    let n = unsafe {
        windows_sys::Win32::Globalization::MultiByteToWideChar(
            cp,
            8,
            data.as_ptr(),
            data.len() as i32,
            buf.as_mut_ptr(),
            buf.len() as i32,
        )
    };
    if n <= 0 {
        return None;
    }
    String::from_utf16(&buf[..n as usize]).ok()
}

#[cfg(target_os = "macos")]
fn convert_legacy(data: &[u8], cp: u32) -> Option<String> {
    use std::ffi::c_void;
    type Ref = *const c_void;
    #[repr(C)]
    struct Range {
        location: isize,
        length: isize,
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringConvertWindowsCodepageToEncoding(cp: u32) -> u32;
        fn CFStringCreateWithBytes(a: Ref, p: *const u8, len: isize, enc: u32, external: u8)
        -> Ref;
        fn CFStringGetLength(s: Ref) -> isize;
        fn CFStringGetCharacters(s: Ref, range: Range, output: *mut u16);
        fn CFRelease(value: Ref);
    }
    unsafe {
        let enc = CFStringConvertWindowsCodepageToEncoding(cp);
        if enc == u32::MAX {
            return None;
        }
        let s =
            CFStringCreateWithBytes(std::ptr::null(), data.as_ptr(), data.len() as isize, enc, 0);
        if s.is_null() {
            return None;
        }
        let length = CFStringGetLength(s);
        let mut buf = vec![0; length as usize];
        CFStringGetCharacters(
            s,
            Range {
                location: 0,
                length,
            },
            buf.as_mut_ptr(),
        );
        CFRelease(s);
        String::from_utf16(&buf).ok()
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn convert_legacy(_: &[u8], _: u32) -> Option<String> {
    None
}

fn parse(data: &[u8], version: usize) -> Option<Payload> {
    let mut bits = Bits { data, pos: 0 };
    let group = if version <= 9 {
        0
    } else if version <= 26 {
        1
    } else {
        2
    };
    let mut cp = 0;
    let mut gs1 = false;
    let mut text = String::new();
    let mut bytes = Vec::new();
    let mut binary = false;
    const ALPHA: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
    while bits.pos + 4 <= data.len() * 8 {
        let mode = bits.read(4)?;
        let mut part = Vec::new();
        let mut enc = 0;
        match mode {
            0 => break,
            1 => {
                let mut n = bits.read([10, 12, 14][group])?;
                while n != 0 {
                    let m = n.min(3);
                    let val = bits.read([0, 4, 7, 10][m])?;
                    if val >= [0, 10, 100, 1000][m] {
                        return None;
                    }
                    part.extend(format!("{val:0m$}").bytes());
                    n -= m;
                }
            }
            2 => {
                let mut n = bits.read([9, 11, 13][group])?;
                while n >= 2 {
                    let val = bits.read(11)?;
                    part.push(*ALPHA.get(val / 45)?);
                    part.push(ALPHA[val % 45]);
                    n -= 2;
                }
                if n == 1 {
                    part.push(*ALPHA.get(bits.read(6)?)?);
                }
                if gs1 {
                    let mut out = Vec::new();
                    let mut it = part.iter().copied().peekable();
                    while let Some(c) = it.next() {
                        out.push(if c == b'%' && it.next_if_eq(&b'%').is_none() {
                            29
                        } else {
                            c
                        });
                    }
                    part = out;
                }
            }
            3 => {
                bits.read(16)?;
                continue;
            }
            4 => {
                enc = cp;
                let n = bits.read([8, 16, 16][group])?;
                for _ in 0..n {
                    part.push(bits.read(8)? as u8);
                }
            }
            5 | 9 => {
                gs1 = true;
                if mode == 9 {
                    bits.read(8)?;
                }
                continue;
            }
            7 => {
                let a = bits.read(8)?;
                let code = if a < 128 {
                    a
                } else if a < 192 {
                    ((a & 63) << 8) | bits.read(8)?
                } else if a < 224 {
                    ((a & 31) << 16) | bits.read(16)?
                } else {
                    return None;
                };
                cp = match code {
                    0 | 2 => 437,
                    1 | 3 => 28591,
                    4..=11 => 28588 + code as u32,
                    15 => 28603,
                    17 => 28605,
                    20 => 932,
                    21 => 1250,
                    22 => 1251,
                    23 => 1252,
                    24 => 1256,
                    25 => 1201,
                    26 => 65001,
                    27 | 170 => 20127,
                    28 => 950,
                    29 => 54936,
                    30 => 949,
                    _ => u32::MAX,
                };
                continue;
            }
            8 | 13 => {
                let jp = mode == 8;
                if !jp && bits.read(4)? != 1 {
                    return None;
                }
                enc = if jp { 932 } else { 936 };
                let n = bits.read([8, 10, 12][group])?;
                for _ in 0..n {
                    let val = bits.read(13)?;
                    let stride = if jp { 192 } else { 96 };
                    let base = (val / stride) * 256 + val % stride;
                    let offset = if jp {
                        if base < 0x1f00 { 0x8140 } else { 0xc140 }
                    } else if base < 0x0a00 {
                        0xa1a1
                    } else {
                        0xa6a1
                    };
                    part.extend_from_slice(&u16::try_from(base + offset).ok()?.to_be_bytes());
                }
            }
            _ => return None,
        }
        if let Some(s) = convert(&part, enc) {
            text.push_str(&s);
        } else {
            binary = true;
        }
        bytes.extend(part);
    }
    if bytes.is_empty() {
        return None;
    }
    if binary
        || text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t' | '\u{1d}'))
    {
        text = bytes
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        return Some(Payload {
            text,
            kind: "Binary (hex)",
        });
    }
    Some(Payload {
        kind: kind(&text),
        text,
    })
}

pub(crate) fn format_word(d: usize) -> usize {
    let mut b = d << 10;
    for i in (10..=14).rev() {
        if b & (1 << i) != 0 {
            b ^= 0x537 << (i - 10);
        }
    }
    ((d << 10) | b) ^ 0x5412
}
fn format(n: usize, at: impl Fn(usize, usize) -> u8) -> Option<usize> {
    let mut a = 0;
    let mut b = 0;
    for i in 0..15 {
        let (x, y) = match i {
            0..=5 => (8, i),
            6 => (8, 7),
            7 => (8, 8),
            8 => (7, 8),
            _ => (14 - i, 8),
        };
        a |= (at(x, y) as usize) << i;
        let (x, y) = if i < 8 {
            (n - 1 - i, 8)
        } else {
            (8, n - 15 + i)
        };
        b |= (at(x, y) as usize) << i;
    }
    (0..32)
        .filter_map(|d| {
            let f = format_word(d);
            let dist = (a ^ f).count_ones().min((b ^ f).count_ones());
            (dist <= 3).then_some((dist, d))
        })
        .min()
        .map(|(_, d)| d)
}

pub(crate) fn mask(k: usize, x: usize, y: usize) -> bool {
    match k {
        0 => (x + y) % 2 == 0,
        1 => y % 2 == 0,
        2 => x % 3 == 0,
        3 => (x + y) % 3 == 0,
        4 => (y / 2 + x / 3) % 2 == 0,
        5 => (x * y) % 6 == 0,
        6 => ((x * y) % 2 + (x * y) % 3) % 2 == 0,
        _ => ((x + y) % 2 + (x * y) % 3) % 2 == 0,
    }
}

pub(crate) fn reserved(n: usize, v: usize) -> Vec<bool> {
    let mut used = vec![false; n * n];
    for y in 0..n {
        for x in 0..n {
            used[y * n + x] = x == 6
                || y == 6
                || (x < 9 && (y < 9 || y >= n - 8))
                || (x >= n - 8 && y < 9)
                || (v >= 7 && ((x < 6 && y >= n - 11) || (y < 6 && x >= n - 11)));
        }
    }
    if v > 1 {
        let count = v / 7 + 2;
        let step = if v == 32 {
            26
        } else {
            (4 * v + 2 * count + 1) / (2 * count - 2) * 2
        };
        let center = |i| {
            if i == 0 {
                6
            } else {
                n - 7 - (count - 1 - i) * step
            }
        };
        for i in 0..count {
            for j in 0..count {
                if (i == 0 && (j == 0 || j == count - 1)) || (j == 0 && i == count - 1) {
                    continue;
                }
                for y in center(i) - 2..=center(i) + 2 {
                    for x in center(j) - 2..=center(j) + 2 {
                        used[y * n + x] = true;
                    }
                }
            }
        }
    }
    used
}

pub fn decode(grid: &[u8], n: usize) -> Option<Payload> {
    let v = (n - 17) / 4;
    for mirror in [false, true] {
        let at = |x: usize, y: usize| {
            if mirror {
                grid[x * n + y]
            } else {
                grid[y * n + x]
            }
        };
        let Some(f) = format(n, at) else { continue };
        let used = reserved(n, v);
        let mut raw = Vec::new();
        let mut word = 0u8;
        let mut bits = 0;
        let mut col = n - 1;
        let mut up = true;
        while col > 0 {
            if col == 6 {
                col -= 1;
            }
            for row in 0..n {
                let y = if up { n - 1 - row } else { row };
                for x in [col, col - 1] {
                    if !used[y * n + x] {
                        word = (word << 1) | (at(x, y) ^ mask(f & 7, x, y) as u8);
                        bits += 1;
                        if bits == 8 {
                            raw.push(word);
                            bits = 0;
                        }
                    }
                }
            }
            up = !up;
            if col < 2 {
                break;
            }
            col -= 2;
        }
        if let Some(p) = ecc::unpack(&raw, v, f >> 3).and_then(|d| parse(&d, v)) {
            return Some(p);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_versions_and_levels() {
        let patterns = include_bytes!("../tests/standard.bin");
        let mut p = 0;
        for v in 1..=40 {
            let n = v * 4 + 17;
            for level in 0..4 {
                let mut pixels = Vec::new();
                for i in 0..n * n {
                    pixels.push((patterns[p + i / 8] >> (7 - i % 8)) & 1);
                }
                p += (n * n).div_ceil(8);
                let result = decode(&pixels, n);
                assert_eq!(
                    result.map(|r| r.text),
                    Some(format!("V{v:02}{level}")),
                    "v{v} level {level}"
                );
            }
        }
    }
}
