//! Derives the Windows icon from `assets/icon5.png` at build time.
//! The PNG is the only source asset; the .ico lives in OUT_DIR as build output.

use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let png_path = manifest.join("assets").join("icon5.png");
    println!("cargo:rerun-if-changed={}", png_path.display());

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ico_path = out_dir.join("app.ico");
    build_ico(&png_path, &ico_path);

    winresource::WindowsResource::new()
        .set_icon(ico_path.to_str().unwrap())
        .set("FileDescription", "Lupa de muestreo")
        .set("ProductName", "Lupa")
        .set("OriginalFilename", "lupa.exe")
        .set("InternalName", "lupa")
        .compile()
        .expect("incrustar el icono en el ejecutable");
}

fn build_ico(png: &Path, out: &Path) {
    let img = image::open(png)
        .expect("leer assets/icon5.png")
        .to_rgba8();
    // Pad to square so the mark is never distorted in Explorer.
    let (w, h) = img.dimensions();
    let side = w.max(h);
    let mut square = image::RgbaImage::from_pixel(side, side, image::Rgba([0, 0, 0, 0]));
    image::imageops::overlay(
        &mut square,
        &img,
        ((side - w) / 2) as i64,
        ((side - h) / 2) as i64,
    );

    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut entries = Vec::new();
    for &s in &sizes {
        let resized = image::imageops::resize(
            &square,
            s,
            s,
            image::imageops::FilterType::Lanczos3,
        );
        let mut png_bytes = Vec::new();
        resized
            .write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .expect("codificar tamaño de icono");
        entries.push((s, png_bytes));
    }

    // ICO: ICONDIR + ICONDIRENTRY[] + PNG payloads (PNG-in-ICO).
    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let header = 6 + 16 * entries.len();
    let mut offset = header;
    for (s, data) in &entries {
        let dim = if *s >= 256 { 0u8 } else { *s as u8 };
        ico.push(dim);
        ico.push(dim);
        ico.push(0);
        ico.push(0);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += data.len();
    }
    for (_, data) in &entries {
        ico.extend_from_slice(data);
    }
    std::fs::write(out, ico).expect("escribir app.ico en OUT_DIR");
}
