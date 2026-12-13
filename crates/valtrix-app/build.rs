// free signals: https://194-242-56-10.sslip.io/m/gh
//! Embeds the Valtrix logo as the executable's icon (Explorer, taskbar pin, Alt+Tab).
//! The pixels come from `src/icon.rs`, the same code that draws the window and tray icons.

use std::io::Write;
use std::path::PathBuf;

#[path = "src/icon.rs"]
mod icon;

/// A `.ico` with uncompressed 32-bit BMP images (valid for every size up to 256).
fn ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<(u32, Vec<u8>)> = sizes
        .iter()
        .map(|&s| {
            let rgba = icon::logo_rgba(s);
            let mut bmp = Vec::new();
            let mask_row = s.div_ceil(32) * 4;
            let header: [u32; 10] = [40, s, s * 2, 0, 0, s * s * 4 + mask_row * s, 0, 0, 0, 0];
            for (i, v) in header.iter().enumerate() {
                match i {
                    // biPlanes (u16) + biBitCount (u16) share the 4th dword.
                    3 => bmp.extend_from_slice(&[1, 0, 32, 0]),
                    _ => bmp.extend_from_slice(&v.to_le_bytes()),
                }
            }
            for y in (0..s).rev() {
                for x in 0..s {
                    let i = ((y * s + x) * 4) as usize;
                    bmp.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
                }
            }
            bmp.extend(std::iter::repeat_n(0u8, (mask_row * s) as usize));
            (s, bmp)
        })
        .collect();

    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (s, bmp) in &images {
        let dim = if *s >= 256 { 0 } else { *s as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(bmp.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += bmp.len() as u32;
    }
    for (_, bmp) in &images {
        out.extend_from_slice(bmp);
    }
    out
}

fn main() {
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let ico_path = out.join("valtrix.ico");
    std::fs::write(&ico_path, ico(&[16, 20, 24, 32, 40, 48, 64, 256])).expect("write icon");
    let rc_path = out.join("valtrix.rc");
    let mut rc = std::fs::File::create(&rc_path).expect("write rc");
    writeln!(rc, "1 ICON \"{}\"", ico_path.display().to_string().replace('\\', "/")).expect("write rc");
    drop(rc);
    embed_resource::compile(&rc_path, embed_resource::NONE)
        .manifest_optional()
        .expect("embed icon resource");
}
