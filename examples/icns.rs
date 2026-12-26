//! Produce an ICNS using the same glyph as the Windows application.
#[path = "../assets/icon.rs"]
mod glyph;
use image::{ImageEncoder, Rgba, RgbaImage, codecs::png::PngEncoder};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::env::args_os()
        .nth(1)
        .ok_or("Supply the output ICNS path")?;
    let mut data = b"icns\0\0\0\0".to_vec();
    for (size, tags) in [
        (16, "icp4"),
        (32, "icp5ic11"),
        (64, "icp6ic12"),
        (128, "ic07"),
        (256, "ic08ic13"),
        (512, "ic09ic14"),
        (1024, "ic10"),
    ] {
        let bitmap = RgbaImage::from_fn(size, size, |x, y| Rgba(glyph::pixel(size, x, y)));
        let mut png = Vec::new();
        PngEncoder::new(&mut png).write_image(
            bitmap.as_raw(),
            size,
            size,
            image::ExtendedColorType::Rgba8,
        )?;
        for tag in tags.as_bytes().as_chunks::<4>().0 {
            data.extend_from_slice(tag);
            data.extend(((png.len() + 8) as u32).to_be_bytes());
            data.extend_from_slice(&png);
        }
    }
    let n = data.len() as u32;
    data[4..8].copy_from_slice(&n.to_be_bytes());
    std::fs::write(file, data)?;
    Ok(())
}
