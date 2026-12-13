//! Packs the art `tools/repoe_icons.py` downloaded into the icon pack the app bundles
//! (`crates/valtrix-app/assets/icons/icons.pack`). Developer-side, once per patch.
//!
//! ```text
//! python -I tools/repoe_icons.py
//! cargo run -p valtrix-app --example pack_icons -- target/icon-src <pob2 checkout>
//! ```
//!
//! Item art is kept up to 192 px on its long side (aspect kept: weapons are tall),
//! skill gem icons to 48 px, runes and essences to 40 px; each is stored as a 128-colour PNG (or a lossless WebP
//! when that is smaller). The passive tree sprite sheets of Path of
//! Building (`src/TreeData/<version>/skills.webp`, `frame.webp`) are stored as they
//! are, because the sprite rectangles in `valtrix-build/data/tree.json` refer to
//! their pixels. Pack format: see `crates/valtrix-app/src/icons.rs`.
//!
//! The art is © Grinding Gear Games (item and skill art extracted via RePoE,
//! passive tree art via Path of Building); it is removed on request.

use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::imageops::FilterType;

/// Encoded bytes, width, height.
type Image = (Vec<u8>, u32, u32);

/// Item art: long side in pixels. A two-handed weapon fills a 2×4-cell slot of the
/// paper doll (up to 100 × 200 points, more on a scaled display), so the art keeps its
/// full RePoE resolution up to this size.
const LONG_SIDE: u32 = 192;
/// Skill gem icons are drawn at 44 px at most.
const GEM_SIDE: u32 = 48;
/// Runes, soul cores and essences are drawn at 18 px beside a modifier.
const MARK_SIDE: u32 = 40;
/// Palette size of the PNGs (128 keeps the art clean at this size).
const COLORS: usize = 128;
const OUT: &str = "crates/valtrix-app/assets/icons/icons.pack";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let src = PathBuf::from(args.first().map_or("target/icon-src", String::as_str));
    let pob = args.get(1).map(PathBuf::from);
    let version = args.get(2).map_or("1_0", String::as_str);

    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(src.join("manifest.json")).expect("manifest.json")).expect("json");
    let names = manifest["names"].as_object().expect("names");

    let mut images: Vec<(Vec<u8>, u32, u32)> = Vec::new();
    let mut by_path: HashMap<String, u32> = HashMap::new();
    let mut index: BTreeMap<String, u32> = BTreeMap::new();
    let mut missing = 0usize;
    let mut raw_bytes = 0usize;
    for (name, dds) in names {
        let dds = dds.as_str().unwrap_or_default();
        let art = dds.strip_suffix(".dds").unwrap_or(dds);
        if let Some(&i) = by_path.get(art) {
            index.insert(name.clone(), i);
            continue;
        }
        let file = src.join("art").join(format!("{art}.webp"));
        let Ok(bytes) = std::fs::read(&file) else {
            missing += 1;
            continue;
        };
        raw_bytes += bytes.len();
        let side = if art.contains("/SkillIcons/") {
            GEM_SIDE
        } else if name.starts_with("socket:") || name.starts_with("essence:") {
            MARK_SIDE
        } else {
            LONG_SIDE
        };
        let Some(img) = shrink(&bytes, side) else {
            eprintln!("undecodable: {}", file.display());
            missing += 1;
            continue;
        };
        let i = images.len() as u32;
        images.push(img);
        by_path.insert(art.to_owned(), i);
        index.insert(name.clone(), i);
    }
    // Passive tree sprite sheets, unchanged: from a PoB checkout, else carried over
    // from the current pack.
    if pob.is_none() {
        for (key, entry) in sheets_from_pack(Path::new(OUT)) {
            let i = images.len() as u32;
            images.push(entry);
            index.insert(key, i);
        }
    }
    if let Some(pob) = &pob {
        for (key, file) in [("sheet:tree-icons", "skills.webp"), ("sheet:tree-frames", "frame.webp")] {
            let path = pob.join("src").join("TreeData").join(version).join(file);
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let img = image::load_from_memory(&bytes).expect("sheet");
            let i = images.len() as u32;
            images.push((bytes, img.width(), img.height()));
            index.insert(key.to_owned(), i);
        }
    }

    let pack = write_pack(&images, &index);
    let out = Path::new(OUT);
    std::fs::create_dir_all(out.parent().unwrap()).expect("mkdir");
    std::fs::write(out, &pack).expect("write");
    println!(
        "{} names, {} images ({} missing), source {:.1} MB → {} {:.2} MB",
        index.len(),
        images.len(),
        missing,
        raw_bytes as f64 / 1e6,
        out.display(),
        pack.len() as f64 / 1e6
    );
}

/// Decodes, downscales to `long_side` and re-encodes (the smaller of a 128-colour
/// PNG and a lossless WebP).
fn shrink(bytes: &[u8], long_side: u32) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    let k = long_side as f32 / w.max(h) as f32;
    let img = if k < 1.0 {
        let (nw, nh) = (
            ((w as f32 * k).round() as u32).max(1),
            ((h as f32 * k).round() as u32).max(1),
        );
        image::imageops::resize(&img, nw, nh, FilterType::Lanczos3)
    } else {
        img
    };
    let (w, h) = img.dimensions();
    let mut webp = Cursor::new(Vec::new());
    image::codecs::webp::WebPEncoder::new_lossless(&mut webp)
        .encode(img.as_raw(), w, h, image::ExtendedColorType::Rgba8)
        .ok()?;
    let webp = webp.into_inner();
    let png = indexed_png(&img);
    Some((png.filter(|p| p.len() < webp.len()).unwrap_or(webp), w, h))
}

/// 256-colour palette PNG (NeuQuant), alpha kept in the `tRNS` chunk.
fn indexed_png(img: &image::RgbaImage) -> Option<Vec<u8>> {
    let nq = color_quant::NeuQuant::new(3, COLORS, img.as_raw());
    let map = nq.color_map_rgba();
    let indices: Vec<u8> = img.pixels().map(|p| nq.index_of(&p.0) as u8).collect();
    let (colors, _) = map.as_chunks::<4>();
    let rgb: Vec<u8> = colors.iter().flat_map(|c| [c[0], c[1], c[2]]).collect();
    let alpha: Vec<u8> = colors.iter().map(|c| c[3]).collect();
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width(), img.height());
        enc.set_color(png::ColorType::Indexed);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_palette(rgb);
        enc.set_trns(alpha);
        enc.set_compression(png::Compression::High);
        let mut w = enc.write_header().ok()?;
        w.write_image_data(&indices).ok()?;
    }
    Some(out)
}

/// `VXICONS1`, image table (offset, length, width, height), name table, image data.
/// The `sheet:*` images of an existing pack (format: see `write_pack`).
fn sheets_from_pack(path: &Path) -> Vec<(String, Image)> {
    let Ok(b) = std::fs::read(path) else {
        return Vec::new();
    };
    let u16_ = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]) as usize;
    let u32_ = |at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize;
    if !b.starts_with(b"VXICONS1") {
        return Vec::new();
    }
    let count = u32_(8);
    let table = 12;
    let names_at = table + count * 12;
    let n_names = u32_(names_at);
    let mut at = names_at + 4;
    let mut names = Vec::new();
    for _ in 0..n_names {
        let len = u16_(at);
        let name = String::from_utf8_lossy(&b[at + 2..at + 2 + len]).into_owned();
        let i = u32_(at + 2 + len);
        names.push((name, i));
        at += 2 + len + 4;
    }
    let data = at;
    names
        .into_iter()
        .filter(|(n, _)| n.starts_with("sheet:"))
        .map(|(n, i)| {
            let e = table + i * 12;
            let (off, len) = (u32_(e), u32_(e + 4));
            let (w, h) = (u16_(e + 8) as u32, u16_(e + 10) as u32);
            (n, (b[data + off..data + off + len].to_vec(), w, h))
        })
        .collect()
}

fn write_pack(images: &[(Vec<u8>, u32, u32)], index: &BTreeMap<String, u32>) -> Vec<u8> {
    let mut out = b"VXICONS1".to_vec();
    out.extend((images.len() as u32).to_le_bytes());
    let mut offset = 0u32;
    for (bytes, w, h) in images {
        out.extend(offset.to_le_bytes());
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend((*w as u16).to_le_bytes());
        out.extend((*h as u16).to_le_bytes());
        offset += bytes.len() as u32;
    }
    out.extend((index.len() as u32).to_le_bytes());
    for (name, i) in index {
        out.extend((name.len() as u16).to_le_bytes());
        out.extend(name.as_bytes());
        out.extend(i.to_le_bytes());
    }
    for (bytes, _, _) in images {
        out.extend(bytes);
    }
    out
}
