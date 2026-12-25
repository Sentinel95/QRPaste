//! QR Model 2 creation using the same version and mask tables as the reader.
use crate::{ecc, symbol};
use image::{GrayImage, Luma};

pub const SIDE: u32 = 1024;
pub const TOO_LONG: &str = "Too much data for one QR code. Shorten the text.";
const ALPHA: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

#[derive(Clone, Debug)]
pub struct Code {
    pub modules: Vec<u8>,
    pub n: usize,
}
impl Code {
    /// Crisp black and white, integer module size and at least four blank
    /// modules on every side. Output size never depends on preview scaling.
    pub fn image(&self) -> GrayImage {
        let n = self.n as u32;
        let unit = SIDE / (n + 8);
        let pad = (SIDE - unit * n) / 2;
        let mut image = GrayImage::from_pixel(SIDE, SIDE, Luma([255]));
        for (i, &bit) in self.modules.iter().enumerate() {
            if bit == 0 {
                continue;
            }
            let x = pad + (i as u32 % n) * unit;
            let y = pad + (i as u32 / n) * unit;
            for row in y..y + unit {
                let start = (row * SIDE + x) as usize;
                image.as_mut()[start..start + unit as usize].fill(0);
            }
        }
        image
    }
}

#[derive(Clone, Copy)]
enum Mode {
    Number,
    Alpha,
    Byte,
}
impl Mode {
    fn choose(text: &str) -> Self {
        if text.bytes().all(|b| b.is_ascii_digit()) {
            Self::Number
        } else if text.bytes().all(|b| ALPHA.contains(&b)) {
            Self::Alpha
        } else {
            Self::Byte
        }
    }
    fn id(self) -> usize {
        match self {
            Self::Number => 1,
            Self::Alpha => 2,
            Self::Byte => 4,
        }
    }
    fn count_bits(self, v: usize) -> usize {
        let i = if v < 10 {
            0
        } else if v < 27 {
            1
        } else {
            2
        };
        (match self {
            Self::Number => [10, 12, 14],
            Self::Alpha => [9, 11, 13],
            Self::Byte => [8, 16, 16],
        })[i]
    }
    fn bits(self, s: &str, v: usize) -> usize {
        let n = s.len();
        let payload = match self {
            Self::Number => 10 * (n / 3) + [0, 4, 7][n % 3],
            Self::Alpha => 11 * (n / 2) + 6 * (n % 2),
            Self::Byte => 8 * n + if s.is_ascii() { 0 } else { 12 },
        };
        4 + self.count_bits(v) + payload
    }
}

#[derive(Default)]
struct Stream {
    bytes: Vec<u8>,
    len: usize,
}
impl Stream {
    fn put(&mut self, v: usize, count: usize) {
        for bit in (0..count).rev() {
            if self.len.is_multiple_of(8) {
                self.bytes.push(0);
            }
            self.bytes[self.len / 8] |= (((v >> bit) & 1) as u8) << (7 - self.len % 8);
            self.len += 1;
        }
    }
}
fn capacity(v: usize, level: usize) -> usize {
    let mut modules = (16 * v + 128) * v + 64;
    if v >= 2 {
        let centers = v / 7 + 2;
        modules -= (25 * centers - 10) * centers - 55;
        if v >= 7 {
            modules -= 36;
        }
    }
    modules / 8 - ecc::BLOCKS[level][v - 1] as usize * ecc::PARITY[level][v - 1] as usize
}
fn data(text: &str, mode: Mode, v: usize, level: usize) -> Vec<u8> {
    let mut stream = Stream::default();
    if !text.is_ascii() {
        stream.put(7, 4);
        stream.put(26, 8);
    } // UTF-8 ECI
    stream.put(mode.id(), 4);
    stream.put(text.len(), mode.count_bits(v));
    match mode {
        Mode::Number => {
            for chunk in text.as_bytes().chunks(3) {
                let n = chunk
                    .iter()
                    .fold(0usize, |n, b| n * 10 + (b - b'0') as usize);
                stream.put(n, [0, 4, 7, 10][chunk.len()]);
            }
        }
        Mode::Alpha => {
            for chunk in text.as_bytes().chunks(2) {
                let n = chunk.iter().fold(0usize, |n, b| {
                    n * 45 + ALPHA.iter().position(|v| v == b).unwrap()
                });
                stream.put(n, if chunk.len() == 1 { 6 } else { 11 });
            }
        }
        Mode::Byte => {
            for byte in text.bytes() {
                stream.put(byte as usize, 8);
            }
        }
    }
    let max = capacity(v, level);
    stream.put(0, 4.min(max * 8 - stream.len));
    let left = max - stream.bytes.len();
    stream
        .bytes
        .extend([0xec, 0x11].into_iter().cycle().take(left));
    stream.bytes
}

fn interleave(input: &[u8], v: usize, level: usize) -> Vec<u8> {
    let blocks = ecc::BLOCKS[level][v - 1] as usize;
    let degree = ecc::PARITY[level][v - 1] as usize;
    let short = input.len() / blocks;
    let split = blocks - input.len() % blocks;
    let mut out = vec![0; input.len() + blocks * degree];
    let mut offset = 0;
    for i in 0..blocks {
        let end = offset + short + usize::from(i >= split);
        let slice = &input[offset..end];
        for j in 0..short {
            out[j * blocks + i] = slice[j];
        }
        if i >= split {
            out[short * blocks + i - split] = slice[short];
        }
        for (j, b) in ecc::parity(slice, degree).into_iter().enumerate() {
            out[input.len() + j * blocks + i] = b;
        }
        offset = end;
    }
    out
}

fn patterns(v: usize, n: usize) -> Vec<u8> {
    let mut a = vec![0; n * n];
    for i in 0..n {
        let b = (i % 2 == 0) as u8;
        a[6 * n + i] = b;
        a[i * n + 6] = b;
    }
    for (cx, cy) in [(3usize, 3usize), (n - 4, 3), (3, n - 4)] {
        for y in cy.saturating_sub(4)..=(cy + 4).min(n - 1) {
            for x in cx.saturating_sub(4)..=(cx + 4).min(n - 1) {
                let distance = cx.abs_diff(x).max(cy.abs_diff(y));
                a[y * n + x] = (!matches!(distance, 2 | 4)) as u8;
            }
        }
    }
    if v > 1 {
        let count = v / 7 + 2;
        let step = if v == 32 {
            26
        } else {
            2 * ((4 * v + 2 * count + 1) / (2 * count - 2))
        };
        let center = |i: usize| {
            if i == 0 {
                6
            } else {
                n - 7 - step * (count - 1 - i)
            }
        };
        for i in 0..count {
            for j in 0..count {
                if (i == 0 && (j == 0 || j + 1 == count)) || (i + 1 == count && j == 0) {
                    continue;
                }
                let (cx, cy) = (center(i), center(j));
                for y in cy - 2..=cy + 2 {
                    for x in cx - 2..=cx + 2 {
                        a[y * n + x] = (cx.abs_diff(x).max(cy.abs_diff(y)) != 1) as u8;
                    }
                }
            }
        }
    }
    if v >= 7 {
        let mut info = v << 12;
        for k in (12..18).rev() {
            if info & (1 << k) != 0 {
                info ^= 0x1f25 << (k - 12);
            }
        }
        info |= v << 12;
        for k in 0..18 {
            let (x, y) = (n - 11 + k % 3, k / 3);
            let bit = ((info >> k) & 1) as u8;
            a[y * n + x] = bit;
            a[x * n + y] = bit;
        }
    }
    a[(n - 8) * n + 8] = 1;
    a
}
fn put_format(a: &mut [u8], n: usize, level: usize, m: usize) {
    let info = symbol::format_word((level << 3) | m);
    for i in 0..15 {
        let bit = ((info >> i) & 1) as u8;
        let (x, y) = match i {
            0..=5 => (8, i),
            6 => (8, 7),
            7 => (8, 8),
            8 => (7, 8),
            _ => (14 - i, 8),
        };
        a[y * n + x] = bit;
        let (x, y) = if i < 8 {
            (n - 1 - i, 8)
        } else {
            (8, n - 15 + i)
        };
        a[y * n + x] = bit;
    }
}
fn place(text: &str, mode: Mode, v: usize, level: usize) -> (Vec<u8>, Vec<bool>) {
    let n = 17 + 4 * v;
    let mut a = patterns(v, n);
    let fixed = symbol::reserved(n, v);
    let raw = interleave(&data(text, mode, v, level), v, level);
    let (mut col, mut up, mut k) = (n - 1, true, 0);
    while col > 0 {
        if col == 6 {
            col -= 1;
        }
        for row in 0..n {
            let y = if up { n - 1 - row } else { row };
            for x in [col, col - 1] {
                let i = y * n + x;
                if fixed[i] {
                    continue;
                }
                if k < raw.len() * 8 {
                    a[i] = (raw[k / 8] >> (7 - k % 8)) & 1;
                }
                k += 1;
            }
        }
        col = col.saturating_sub(2);
        up = !up;
    }
    debug_assert_eq!(k / 8, raw.len());
    (a, fixed)
}

// ISO QR masking penalties for long runs, finder lookalikes, solid squares and balance.
fn penalty(a: &[u8], n: usize) -> usize {
    let mut cost = 0;
    for i in 0..n {
        for (start, step) in [(i * n, 1), (i, n)] {
            let (mut prev, mut len, mut bits) = (2u8, 0, 0u16);
            for j in 0..n {
                let b = a[start + step * j];
                if b == prev {
                    len += 1;
                } else {
                    len = 1;
                    prev = b;
                }
                if len == 5 {
                    cost += 3;
                } else if len > 5 {
                    cost += 1;
                }
                bits = ((bits << 1) | b as u16) & 2047;
                if j >= 10 && matches!(bits, 0b00001011101 | 0b10111010000) {
                    cost += 40;
                }
            }
        }
    }
    for y in 1..n {
        for x in 1..n {
            let i = y * n + x;
            if a[i] == a[i - 1] && a[i] == a[i - n] && a[i] == a[i - n - 1] {
                cost += 3;
            }
        }
    }
    let dark = a.iter().map(|&x| x as usize).sum::<usize>();
    cost + 10 * ((20 * dark).abs_diff(10 * n * n) / (n * n))
}
fn masked(raw: &[u8], fixed: &[bool], n: usize, level: usize, m: usize) -> Vec<u8> {
    let mut a = raw.to_vec();
    for (i, cell) in a.iter_mut().enumerate() {
        if !fixed[i] && symbol::mask(m, i % n, i / n) {
            *cell ^= 1;
        }
    }
    put_format(&mut a, n, level, m);
    a
}
pub fn generate(text: &str) -> Result<Code, &'static str> {
    if text.is_empty() {
        return Err("Enter text to create a QR code.");
    }
    if text.len() > 7089 {
        return Err(TOO_LONG);
    }
    let mode = Mode::choose(text);
    // Prefer medium error correction. For very long messages allow low.
    let (v, level) = [0, 1]
        .into_iter()
        .find_map(|level| {
            (1..=40)
                .find(|&v| mode.bits(text, v) <= 8 * capacity(v, level))
                .map(|v| (v, level))
        })
        .ok_or(TOO_LONG)?;
    let n = 17 + 4 * v;
    let (raw, fixed) = place(text, mode, v, level);
    let modules = (0..8)
        .map(|m| masked(&raw, &fixed, n, level, m))
        .min_by_key(|a| penalty(a, n))
        .unwrap();
    Ok(Code { modules, n })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_independent_grids() {
        let reference = include_bytes!("../tests/standard.bin");
        let mut p = 0;
        for v in 1..=40 {
            let n = 17 + 4 * v;
            for level in 0..4 {
                let s = format!("V{v:02}{level}");
                let (raw, fixed) = place(&s, Mode::Alpha, v, level);
                let a = masked(&raw, &fixed, n, level, (v + level * 3) % 8);
                for (i, &b) in a.iter().enumerate() {
                    let target = reference[p + i / 8] >> (7 - i % 8) & 1;
                    assert_eq!(
                        b,
                        target,
                        "version {v}, level {level}, at {},{}",
                        i % n,
                        i / n
                    );
                }
                p += (n * n).div_ceil(8);
            }
        }
    }
    #[test]
    fn independent_numeric_and_byte() {
        for (s, v, l, m, reference) in [
            (
                "https://example.org/qr?test=1",
                4,
                2,
                3,
                include_bytes!("../tests/link.bin").as_slice(),
            ),
            (
                "0001234567890",
                1,
                1,
                5,
                include_bytes!("../tests/digits.bin").as_slice(),
            ),
            (
                "WIFI:T:WPA;S:Home Office;P:example123;;",
                5,
                3,
                4,
                include_bytes!("../tests/wifi.bin").as_slice(),
            ),
        ] {
            let (raw, fixed) = place(s, Mode::choose(s), v, l);
            assert_eq!(masked(&raw, &fixed, 17 + 4 * v, l, m), reference);
        }
    }
    #[test]
    fn round_trip_and_capacity() {
        for s in [
            "Hello, QR Paste!".to_owned(),
            "\u{4e16}\u{754c} \u{1f44b} - Kumusta!\n  Line 2  ".to_owned(),
            "0".repeat(7089),
            "A".repeat(4296),
            "x".repeat(2953),
            "Z".repeat(412),
            " ".repeat(15),
            "\u{20b1}".repeat(983),
        ] {
            let qr = generate(&s).unwrap();
            let decoded = symbol::decode(&qr.modules, qr.n).unwrap();
            assert_eq!(decoded.text, s);
        }
        for s in [
            "".to_owned(),
            "0".repeat(7090),
            "A".repeat(4297),
            "x".repeat(2954),
            "\u{20b1}".repeat(985),
        ] {
            assert!(generate(&s).is_err());
        }
    }
}
