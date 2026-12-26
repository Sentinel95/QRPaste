#[path = "assets/icon.rs"]
mod glyph;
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
                let rgba = glyph::pixel(n, x, y);
                if rgba[3] == 0 {
                    let offset = (n - 1 - y) * n.div_ceil(32) * 4 + x / 8;
                    and_mask[offset as usize] |= 0x80 >> (x % 8);
                }
                pixels.extend(rgba);
            }
        }
        pixels.extend(and_mask);
    }
    data.extend(pixels);
    data
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.rs");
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
