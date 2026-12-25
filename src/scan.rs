//! Scan a luminance image in both polarities. Coordinates use pixel corners.
use crate::{Payload, symbol};
#[derive(Clone, Copy, Debug, Default)]
struct Point {
    x: f32,
    y: f32,
}
impl Point {
    fn add(self, p: Self) -> Self {
        Self {
            x: self.x + p.x,
            y: self.y + p.y,
        }
    }
    fn sub(self, p: Self) -> Self {
        Self {
            x: self.x - p.x,
            y: self.y - p.y,
        }
    }
    fn times(self, k: f32) -> Self {
        Self {
            x: self.x * k,
            y: self.y * k,
        }
    }
    fn norm(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    fn span(self) -> f32 {
        self.x.abs().max(self.y.abs())
    }
}

struct Plane {
    w: usize,
    h: usize,
    b: Vec<u8>,
}
impl Plane {
    fn new(w: usize, h: usize, p: &[u8], local: bool) -> Self {
        let mut b = vec![0; w * h];
        if local {
            // Smooth a map of tile means. Keep a small bias in flat areas.
            let step = 12;
            let tw = w.div_ceil(step);
            let th = h.div_ceil(step);
            let mut means = vec![0u32; tw * th];
            for y in 0..h {
                for x in 0..w {
                    means[y / step * tw + x / step] += p[y * w + x] as u32;
                }
            }
            for ty in 0..th {
                for tx in 0..tw {
                    means[ty * tw + tx] /=
                        ((w - tx * step).min(step) * (h - ty * step).min(step)) as u32;
                }
            }
            for ty in 0..th {
                for tx in 0..tw {
                    let mut sum = 0;
                    let mut count = 0;
                    for yi in ty.saturating_sub(2)..=(ty + 2).min(th - 1) {
                        for xi in tx.saturating_sub(2)..=(tx + 2).min(tw - 1) {
                            sum += means[yi * tw + xi];
                            count += 1;
                        }
                    }
                    let t = (sum / count).clamp(10, 245);
                    for y in ty * step..((ty + 1) * step).min(h) {
                        for x in tx * step..((tx + 1) * step).min(w) {
                            b[y * w + x] = (p[y * w + x] as u32 + 4 < t) as u8;
                        }
                    }
                }
            }
        } else {
            let mut hist = [0u64; 256];
            for &x in p {
                hist[x as usize] += 1;
            }
            let sum = p.iter().map(|&x| x as u64).sum::<u64>();
            let n = p.len() as u64;
            let (mut a, mut sa, mut best, mut cut) = (0, 0, 0., 127u8);
            for (i, &cnt) in hist.iter().enumerate() {
                a += cnt;
                sa += i as u64 * cnt;
                if a == 0 || a == n {
                    continue;
                }
                let score = (a * (n - a)) as f64
                    * (sa as f64 / a as f64 - (sum - sa) as f64 / (n - a) as f64).powi(2);
                if score > best {
                    cut = i as u8;
                    best = score;
                }
            }
            for (z, &x) in b.iter_mut().zip(p) {
                *z = (x <= cut) as u8;
            }
        }
        Plane { w, h, b }
    }
    fn sample(&self, p: Point, dark: u8) -> u8 {
        if p.x < 0. || p.y < 0. || p.x >= self.w as f32 || p.y >= self.h as f32 {
            return 0;
        }
        (self.b[p.y as usize * self.w + p.x as usize] == dark) as u8
    }

    // Recenter on a 1:1:3:1:1 stripe through a finder pattern.
    fn cross(&self, x: usize, y: usize, vert: bool, expected: f32) -> Option<(f32, f32)> {
        let (mid, limit, step, base) = if vert {
            (y, self.h, self.w, x)
        } else {
            (x, self.w, 1, y * self.w)
        };
        let ink = self.b[base + mid * step];
        let cap = (expected * 5.5).ceil() as usize;
        let mut l = mid;
        let mut r = mid + 1;
        let mut runs = [0usize; 5];
        let mut center = 0.;
        for j in 0..3 {
            let (a, b) = (l, r);
            let color = ink ^ (j as u8 % 2);
            while l > 0 && self.b[base + (l - 1) * step] == color {
                l -= 1;
                if a - l > cap {
                    return None;
                }
            }
            while r < limit && self.b[base + r * step] == color {
                r += 1;
                if r - b > cap {
                    return None;
                }
            }
            if j == 0 {
                center = (l + r) as f32 * 0.5;
                runs[2] = r - l;
            } else {
                runs[2 - j] = a - l;
                runs[2 + j] = r - b;
            }
        }
        let unit = ratio(&runs)?;
        if (unit - expected).abs() > expected * 0.55 {
            return None;
        }
        Some((center, unit))
    }
    fn finders(&self) -> Vec<Finder> {
        let mut hits: Vec<Finder> = Vec::new();
        for y in 0..self.h {
            let row = &self.b[y * self.w..(y + 1) * self.w];
            let mut runs = [0; 5];
            let mut start = 0;
            for x in 1..=self.w {
                if x < self.w && row[x] == row[start] {
                    continue;
                }
                runs.rotate_left(1);
                runs[4] = x - start;
                start = x;
                let Some(rough) = ratio(&runs) else { continue };
                let cx = x - runs[4] - runs[3] - runs[2].div_ceil(2);
                let ink = row[cx];
                let Some((cy, vy)) = self.cross(cx, y, true, rough) else {
                    continue;
                };
                if self.b[cy as usize * self.w + cx] != ink {
                    continue;
                }
                let Some((xx, hx)) = self.cross(cx, cy as usize, false, vy) else {
                    continue;
                };
                let Some((yy, hy)) = self.cross(xx as usize, cy as usize, true, hx) else {
                    continue;
                };
                let p = Point { x: xx, y: yy };
                let pitch = (hx + hy) * 0.5;
                if let Some(h) = hits.iter_mut().find(|h| {
                    h.ink == ink
                        && h.p.sub(p).span() < pitch * 1.25
                        && (h.pitch - pitch).abs() < pitch * 0.6
                }) {
                    h.votes += 1;
                    h.p = h.p.add(p.sub(h.p).times(1. / h.votes as f32));
                    h.pitch += (pitch - h.pitch) / h.votes as f32;
                } else if hits.len() < 1024 {
                    hits.push(Finder {
                        p,
                        pitch,
                        ink,
                        votes: 1,
                    });
                }
            }
        }
        hits.retain(|h| h.votes >= 2 || h.pitch < 1.6);
        hits.sort_by_key(|h| std::cmp::Reverse(h.votes));
        hits.truncate(56);
        hits
    }
}

fn ratio(run: &[usize; 5]) -> Option<f32> {
    if run.contains(&0) {
        return None;
    }
    let m = run.iter().sum::<usize>() as f32 / 7.;
    if (run[2] as f32 - 3. * m).abs() > 1.1 * m {
        return None;
    }
    for i in [0, 1, 3, 4] {
        if (run[i] as f32 - m).abs() > 0.72 * m {
            return None;
        }
    }
    Some(m)
}
#[derive(Clone, Copy)]
struct Finder {
    p: Point,
    pitch: f32,
    ink: u8,
    votes: usize,
}
#[derive(Clone, Copy)]
struct Frame {
    a: Point,
    u: Point,
    v: Point,
    g: f32,
    h: f32,
}
impl Frame {
    fn at(self, x: f32, y: f32) -> Point {
        let w = 1. + self.g * x + self.h * y;
        self.a
            .add(self.u.times(x * (1. + self.g) / w))
            .add(self.v.times(y * (1. + self.h) / w))
    }
    fn corrected(self, p: Point, r: f32) -> Option<Self> {
        let d = p.sub(self.a);
        let det = self.u.x * self.v.y - self.u.y * self.v.x;
        let x = (d.x * self.v.y - d.y * self.v.x) / det;
        let y = (self.u.x * d.y - self.u.y * d.x) / det;
        let k = (1. - 2. * r) / (1. - x - y);
        let g = x * k / r - 1.;
        let h = y * k / r - 1.;
        if !(g.abs() < 0.45 && h.abs() < 0.45) {
            return None;
        }
        Some(Self { g, h, ..self })
    }
}

struct Candidate {
    ids: [usize; 3],
    frame: Frame,
    ink: u8,
    estimated: f32,
    score: f32,
}
fn candidates(hits: &[Finder]) -> Vec<Candidate> {
    let mut list = Vec::new();
    for (i, a) in hits.iter().enumerate() {
        for (j, b) in hits.iter().enumerate() {
            if i == j || a.ink != b.ink {
                continue;
            }
            let u = b.p.sub(a.p);
            for (k, c) in hits.iter().enumerate().skip(j + 1) {
                if k == i || c.ink != a.ink {
                    continue;
                }
                let v = c.p.sub(a.p);
                let min = a.pitch.min(b.pitch).min(c.pitch);
                let max = a.pitch.max(b.pitch).max(c.pitch);
                if max / min > 2. || u.norm().min(v.norm()) < 10. * min {
                    continue;
                }
                let ortho = (u.x * v.x + u.y * v.y).abs() / (u.norm() * v.norm());
                let skew = (u.norm() - v.norm()).abs() / u.norm().max(v.norm());
                if ortho > 0.35 || skew > 0.4 {
                    continue;
                }
                let (u, v) = if u.x * v.y > u.y * v.x {
                    (u, v)
                } else {
                    (v, u)
                };
                // The axial run measured through a rotated square is longer by 1/cos.
                let pitch = (2. * a.pitch + b.pitch + c.pitch) / 4.;
                let estimated = ((u.norm().powi(2) / u.span() + v.norm().powi(2) / v.span())
                    / (2. * pitch)
                    - 10.)
                    / 4.;
                if !(0.05..=51.).contains(&estimated) {
                    continue;
                }
                let score = ortho
                    + skew
                    + (max / min - 1.) * 0.6
                    + 0.3 * pitch / (a.votes.min(b.votes).min(c.votes) as f32);
                list.push(Candidate {
                    ids: [i, j, k],
                    frame: Frame {
                        a: a.p,
                        u,
                        v,
                        g: 0.,
                        h: 0.,
                    },
                    ink: a.ink,
                    estimated,
                    score,
                });
            }
        }
    }
    list.sort_by(|a, b| a.score.total_cmp(&b.score));
    list.truncate(96);
    list
}

#[derive(Debug)]
pub struct Found {
    pub result: Payload,
    pub center: (u32, u32),
    pub side: u32,
}
impl Candidate {
    fn read(&self, img: &Plane, budget: &mut i32) -> Option<Found> {
        let f = self.frame;
        let mut versions: Vec<_> = (1usize..=40).collect();
        versions.sort_by(|&a, &b| {
            (a as f32 - self.estimated)
                .abs()
                .total_cmp(&(b as f32 - self.estimated).abs())
        });
        for v in versions
            .into_iter()
            .take(5 + (self.estimated * 0.26) as usize)
        {
            let n = 17 + 4 * v;
            let size = (n - 7) as f32;
            let sample = |frame: Frame, x: usize, y: usize| {
                img.sample(
                    frame.at((x as f32 - 3.) / size, (y as f32 - 3.) / size),
                    self.ink,
                )
            };
            let mut good = 0;
            for (x, y) in [(0, 0), (0, n - 7), (n - 7, 0)] {
                for j in 0usize..7 {
                    for i in 0usize..7 {
                        if sample(f, x + i, y + j) == (i.abs_diff(3).max(j.abs_diff(3)) != 2) as u8
                        {
                            good += 1;
                        }
                    }
                }
            }
            if good < 111 {
                continue;
            }
            let attempt = |frame: Frame| {
                let mut grid = Vec::with_capacity(n * n);
                for y in 0..n {
                    for x in 0..n {
                        grid.push(sample(frame, x, y));
                    }
                }
                symbol::decode(&grid, n).map(|result| {
                    let mid = frame.at(0.5, 0.5);
                    let side = (f.u.span() + f.v.x.abs().min(f.v.y.abs()))
                        .max(f.v.span() + f.u.x.abs().min(f.u.y.abs()));
                    Found {
                        result,
                        center: (mid.x as u32, mid.y as u32),
                        side: (side * (n as f32 + 6.) / size) as u32,
                    }
                })
            };
            if *budget <= 0 {
                return None;
            }
            *budget -= 1;
            if let Some(ok) = attempt(f) {
                return Some(ok);
            }
            if v == 1 {
                continue;
            }
            // Search for the far alignment pattern to estimate perspective.
            let r = (n as f32 - 10.) / size;
            let pred = f.at(r, r);
            let du = f.u.times(1. / size);
            let dv = f.v.times(1. / size);
            let radius = (size * 0.15).clamp(3., 10.);
            let mut marks = Vec::new();
            for j in -(radius as i32 * 2)..=radius as i32 * 2 {
                for i in -(radius as i32 * 2)..=radius as i32 * 2 {
                    let p = pred
                        .add(du.times(i as f32 * 0.5))
                        .add(dv.times(j as f32 * 0.5));
                    if img.sample(p, self.ink) == 0 {
                        continue;
                    }
                    let mut wrong = 0;
                    for dy in -2i32..=2 {
                        for dx in -2i32..=2 {
                            let pt = p.add(du.times(dx as f32)).add(dv.times(dy as f32));
                            if img.sample(pt, self.ink) != (dx.abs().max(dy.abs()) != 1) as u8 {
                                wrong += 1
                            }
                        }
                    }
                    if wrong <= 3 {
                        marks.push((wrong * 500 + i * i + j * j, p));
                    }
                }
            }
            marks.sort_by_key(|m| m.0);
            for &(_, p) in marks.iter().take(3) {
                if let Some(t) = f.corrected(p, r) {
                    *budget -= 1;
                    if let Some(ok) = attempt(t) {
                        return Some(ok);
                    }
                }
            }
        }
        None
    }
}
pub fn scan(gray: &image::GrayImage) -> Vec<Found> {
    let (w, h) = (gray.width() as usize, gray.height() as usize);
    if w < 21 || h < 21 {
        return vec![];
    }
    let mut out = Vec::new();
    for local in [false, true] {
        let plane = Plane::new(w, h, gray.as_raw(), local);
        let hits = plane.finders();
        let mut used = vec![false; hits.len()];
        let mut budget = 280;
        for c in candidates(&hits) {
            if budget <= 0 || out.len() >= 16 {
                break;
            }
            if c.ids.iter().any(|&i| used[i]) {
                continue;
            }
            if let Some(ok) = c.read(&plane, &mut budget) {
                for i in c.ids {
                    used[i] = true;
                }
                out.push(ok);
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    out.sort_by_key(|f| (f.center.1, f.center.0));
    out
}
