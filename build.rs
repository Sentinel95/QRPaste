use std::{env, fs, path::PathBuf, process::Command};

// A black tile with a white QR glyph. Keep the same identity on all taskbars.
fn icon() -> Vec<u8> {
    let sizes = [16u32, 20, 24, 32, 36, 40, 48, 64, 128, 256];
    let mut data = vec![0u8, 0, 1, 0, sizes.len() as u8, 0];
    let mut pixels = Vec::new();
    for n in sizes {
        let offset = 6 + 16 * sizes.len() as u32 + pixels.len() as u32;
        let size = 4 * n * n;
        let mask = n * n.div_ceil(32) * 4;
        data.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        data.extend((40 + size + mask).to_le_bytes());
        data.extend(offset.to_le_bytes());
        for x in [40, n, n * 2, 0x200001, 0, size, 0, 0, 0, 0] {
            pixels.extend(x.to_le_bytes());
        }
        let mut and_mask = vec![0u8; mask as usize];
        for y in (0..n).rev() {
            for x in 0..n {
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
                if a == 0 {
                    let offset = (n - 1 - y) * n.div_ceil(32) * 4 + x / 8;
                    and_mask[offset as usize] |= 0x80 >> (x % 8);
                }
                pixels.extend([(mark / a.max(1)) as u8; 3]);
                pixels.push((a * 255 / 16) as u8);
            }
        }
        pixels.extend(and_mask);
    }
    data.extend(pixels);
    data
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app.rc");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("app.ico"), icon()).unwrap();
    fs::copy("assets/app.rc", out.join("app.rc")).unwrap();
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join(r"Windows Kits\10\bin");
    let rc = fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join(r"x64\rc.exe"))
        .filter(|f| f.exists())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    let ok = Command::new(rc)
        .current_dir(&out)
        .args(["/nologo", "/fo", "app.res", "app.rc"])
        .status()
        .expect("Install the Windows SDK with Visual Studio Build Tools");
    assert!(ok.success());
    println!(
        "cargo:rustc-link-arg-bins={}",
        out.join("app.res").display()
    );
}
