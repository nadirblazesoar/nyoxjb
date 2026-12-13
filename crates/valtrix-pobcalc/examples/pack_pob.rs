// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Packs the Lua code of a Path of Building (PoE 2) checkout into the engine pack the
//! app bundles (`crates/valtrix-pobcalc/assets/pob.pack`). Developer-side, once per
//! Path of Building release.
//!
//! ```text
//! cargo run -p valtrix-pobcalc --example pack_pob -- <PathOfBuilding-PoE2 checkout> [tree version]
//! ```
//!
//! Kept: every `src/**/*.lua` except the data exporter (`src/Export`), the current
//! passive tree (`src/TreeData/<version>/tree.lua`, default `1_0`) and the pure-Lua
//! helper libraries of `runtime/lua`. Images, the older trees and the runtime binaries
//! are left out. Pack format: see `crates/valtrix-pobcalc/src/pack.rs`.
//!
//! Path of Building Community (PoE 2) is MIT licensed; see `assets/SOURCE.txt`.

use std::io::Write;
use std::path::{Path, PathBuf};

const OUT: &str = "crates/valtrix-pobcalc/assets/pob.pack";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(
        args.first()
            .expect("usage: pack_pob <PathOfBuilding-PoE2 checkout> [tree version]"),
    );
    let tree = args.get(1).map_or("1_0", String::as_str);

    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    collect(&root, &root.join("src"), &mut files, &|rel| {
        rel.ends_with(".lua") && !rel.starts_with("src/Export/") && !rel.starts_with("src/TreeData/")
    });
    let tree_file = format!("src/TreeData/{tree}/tree.lua");
    files.push((
        tree_file.clone(),
        std::fs::read(root.join(&tree_file)).expect("tree.lua"),
    ));
    collect(&root, &root.join("runtime/lua"), &mut files, &|rel| {
        rel.ends_with(".lua")
    });
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut raw = Vec::new();
    raw.extend_from_slice(&(files.len() as u32).to_le_bytes());
    for (name, data) in &files {
        raw.extend_from_slice(&(name.len() as u16).to_le_bytes());
        raw.extend_from_slice(name.as_bytes());
        raw.extend_from_slice(&(data.len() as u32).to_le_bytes());
        raw.extend_from_slice(data);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(&raw).expect("compress");
    let packed = z.finish().expect("compress");

    let mut out = b"VXPOB1\n".to_vec();
    out.extend_from_slice(&packed);
    std::fs::write(OUT, &out).expect("write pack");
    println!(
        "{} files, {:.1} MB of Lua -> {OUT} ({:.2} MB)",
        files.len(),
        raw.len() as f64 / 1_048_576.0,
        out.len() as f64 / 1_048_576.0
    );
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>, keep: &dyn Fn(&str) -> bool) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).expect("read dir").flatten().collect();
    entries.sort_by_key(|e| e.path());
    for e in entries {
        let path = e.path();
        if path.is_dir() {
            collect(root, &path, out, keep);
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .expect("inside root")
            .to_string_lossy()
            .replace('\\', "/");
        if keep(&rel) {
            out.push((rel, std::fs::read(&path).expect("read file")));
        }
    }
}
