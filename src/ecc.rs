//! Correct QR Model 2 codewords and reassemble data blocks.
// Format bits order M, L, H, Q. Index is version minus one.
pub(crate) const BLOCKS: [[u8; 40]; 4] = [
    [
        1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23,
        25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49,
    ],
    [
        1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13,
        14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25,
    ],
    [
        1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35,
        37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81,
    ],
    [
        1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29,
        34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68,
    ],
];
pub(crate) const PARITY: [[u8; 40]; 4] = [
    [
        10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    ],
    [
        7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30,
        30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30,
        30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
];

const TABLE: ([u8; 510], [usize; 256]) = {
    let mut power = [0; 510];
    let mut log = [0; 256];
    let mut x = 1usize;
    let mut i = 0;
    while i < 255 {
        power[i] = x as u8;
        power[i + 255] = x as u8;
        log[x] = i;
        x <<= 1;
        if x > 255 {
            x ^= 0x11d;
        }
        i += 1;
    }
    (power, log)
};
fn mul(a: u8, b: u8) -> u8 {
    if a == 0 || b == 0 {
        0
    } else {
        TABLE.0[TABLE.1[a as usize] + TABLE.1[b as usize]]
    }
}
fn inv(a: u8) -> u8 {
    TABLE.0[255 - TABLE.1[a as usize]]
}

// Systematic Reed-Solomon parity in the same QR field as the reader.
pub(crate) fn parity(data: &[u8], degree: usize) -> Vec<u8> {
    let mut generator = vec![1];
    for &root in &TABLE.0[..degree] {
        generator.push(0);
        for j in (1..generator.len()).rev() {
            generator[j] ^= mul(generator[j - 1], root);
        }
    }
    let mut remainder = vec![0; degree];
    for &b in data {
        let lead = b ^ remainder[0];
        remainder.rotate_left(1);
        remainder[degree - 1] = 0;
        for (dst, &coef) in remainder.iter_mut().zip(&generator[1..]) {
            *dst ^= mul(lead, coef);
        }
    }
    remainder
}
fn eval(p: &[u8], x: u8) -> u8 {
    p.iter().fold(0, |v, &b| mul(v, x) ^ b)
}

fn repair(block: &mut [u8], parity: usize) -> Option<()> {
    let mut s = [0u8; 30];
    for (i, v) in s[..parity].iter_mut().enumerate() {
        *v = eval(block, TABLE.0[i]);
    }
    if s.iter().all(|&v| v == 0) {
        return Some(());
    }
    // Berlekamp-Massey, coefficients in ascending powers.
    let mut loc = [0u8; 31];
    loc[0] = 1;
    let mut prev = loc;
    let (mut len, mut shift, mut last) = (0usize, 1usize, 1u8);
    for i in 0..parity {
        let mut d = s[i];
        for j in 1..=len {
            d ^= mul(loc[j], s[i - j]);
        }
        if d == 0 {
            shift += 1;
            continue;
        }
        let old = loc;
        for j in shift..=parity {
            loc[j] ^= mul(mul(d, inv(last)), prev[j - shift]);
        }
        if 2 * len <= i {
            len = i + 1 - len;
            prev = old;
            last = d;
            shift = 1;
        } else {
            shift += 1;
        }
    }
    if len == 0 || len * 2 > parity {
        return None;
    }
    let mut indices = Vec::new();
    for i in 0..block.len() {
        let x = TABLE.0[block.len() - 1 - i];
        if eval(&loc[..=len], x) == 0 {
            indices.push((i, x));
        }
    }
    if indices.len() != len {
        return None;
    }
    // Solve the first len syndrome equations for the error values.
    let mut a = [[0u8; 16]; 15];
    for (j, &(_, x)) in indices.iter().enumerate() {
        let mut v = 1;
        for row in &mut a[..len] {
            row[j] = v;
            v = mul(v, x);
        }
    }
    for i in 0..len {
        a[i][len] = s[i];
    }
    for i in 0..len {
        let k = (i..len).find(|&j| a[j][i] != 0)?;
        a.swap(k, i);
        let b = inv(a[i][i]);
        for cell in &mut a[i][i..=len] {
            *cell = mul(*cell, b);
        }
        let pivot = a[i];
        for (j, row) in a[..len].iter_mut().enumerate() {
            if i == j {
                continue;
            }
            let b = row[i];
            for k in i..=len {
                row[k] ^= mul(pivot[k], b);
            }
        }
    }
    for (i, &(j, _)) in indices.iter().enumerate() {
        block[j] ^= a[i][len];
    }
    (0..parity)
        .all(|i| eval(block, TABLE.0[i]) == 0)
        .then_some(())
}

pub fn unpack(raw: &[u8], v: usize, level: usize) -> Option<Vec<u8>> {
    let count = BLOCKS[level][v - 1] as usize;
    let parity = PARITY[level][v - 1] as usize;
    let short = (raw.len() / count).checked_sub(parity)?;
    let split = count - raw.len() % count;
    let data_size = raw.len() - count * parity;
    let mut out = Vec::with_capacity(data_size);
    for i in 0..count {
        let mut block = Vec::with_capacity(short + 1 + parity);
        for j in 0..short {
            block.push(raw[j * count + i]);
        }
        if i >= split {
            block.push(raw[short * count + i - split]);
        }
        let n = block.len();
        for j in 0..parity {
            block.push(raw[data_size + j * count + i]);
        }
        repair(&mut block, parity)?;
        out.extend_from_slice(&block[..n]);
    }
    Some(out)
}

#[cfg(test)]
mod test {
    #[test]
    fn correct_errors_up_to_capacity() {
        for n in 7..=30 {
            let mut data = [0u8; 140];
            for j in 0..n / 2 {
                data[(j * 29 + 9) % 140] = (j * 13 + 1) as u8;
            }
            assert!(super::repair(&mut data, n).is_some());
            assert_eq!(data, [0; 140]);
        }
    }
}
