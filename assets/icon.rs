// Shared by the Windows resource compiler and the Mac icon generator.
pub fn pixel(n: u32, x: u32, y: u32) -> [u8; 4] {
    let mut a = 0;
    let mut mark = 0;
    for j in 0..4 {
        for i in 0..4 {
            let p = |v, k| (v as f32 + (k as f32 + 0.5) / 4.) * 32. / n as f32;
            let (u, v) = (p(x, i), p(y, j));
            let radius = ((u - 16.).abs() - 9.)
                .max(0.)
                .hypot(((v - 16.).abs() - 9.).max(0.));
            if radius > 7. {
                continue;
            }
            a += 1;
            // A thin neutral rim separates the black silhouette from dark surfaces.
            if radius > 7. - (22. / n as f32).clamp(0.35, 0.9) {
                mark += 85;
                continue;
            }
            let finder = |cx: f32, cy: f32| {
                let r = (u - cx).abs().max((v - cy).abs());
                let inner = if n <= 20 { 2.25 } else { 2.5 };
                (inner..5.).contains(&r) || (n >= 24 && r < 1.05)
            };
            let eye = finder(9., 9.) || finder(23., 9.) || finder(9., 23.);
            if eye
                || ((18.0..28.).contains(&u)
                    && (18.0..28.).contains(&v)
                    && ((u < 21.5 && v < 24.5)
                        || (u >= 24.5 && v < 21.5)
                        || (u >= 21.5 && v >= 24.5)
                        || ((21.5..24.5).contains(&u) && v >= 21.5)))
            {
                mark += 255;
            }
        }
    }
    let grey = (mark / a.max(1)) as u8;
    [grey, grey, grey, (a * 255 / 16) as u8]
}
