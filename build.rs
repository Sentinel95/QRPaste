use std::{env, fs, path::PathBuf, process::Command};

// Generate a multi-size application icon with smooth corners.
fn icon() -> Vec<u8> {
    let sizes = [16u32, 24, 32, 40, 48, 64, 128, 256];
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
        for y in (0..n).rev() {
            for x in 0..n {
                let mut a = 0;
                let mut mark = 0;
                for j in 0..4 {
                    for i in 0..4 {
                        let p = |v, k| (v as f32 + (k as f32 + 0.5) / 4.) * 32. / n as f32;
                        let (u, v) = (p(x, i), p(y, j));
                        if ((u - 16.).abs() - 8.).max(0.).powi(2)
                            + ((v - 16.).abs() - 8.).max(0.).powi(2)
                            > 64.
                        {
                            continue;
                        }
                        a += 1;
                        let boxmark = |a: f32, b: f32| {
                            let r = (u - a).abs().max((v - b).abs());
                            (2.0..5.).contains(&r)
                        };
                        if boxmark(10., 10.)
                            || boxmark(22., 10.)
                            || boxmark(10., 22.)
                            || ((17.0..27.).contains(&u)
                                && (17.0..27.).contains(&v)
                                && ((u < 20.5 && v < 23.)
                                    || (u >= 23.5 && v >= 21.)
                                    || (u < 24. && v > 23.)
                                    || (u > 23. && v < 20.5)))
                        {
                            mark += 1;
                        }
                    }
                }
                let t = (x + y) as f32 / (2 * n) as f32;
                for base in [243. - 13. * t, 94. - 36. * t, 116. - 44. * t] {
                    pixels.push((base + (255. - base) * mark as f32 / a.max(1) as f32) as u8);
                }
                pixels.push((a * 255 / 16) as u8);
            }
        }
        pixels.resize(pixels.len() + mask as usize, 0);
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
