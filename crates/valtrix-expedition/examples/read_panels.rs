// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Developer check of the panel reader on a RuneHelper checkout (real panels in nine client
//! languages with the right answers): `read_panels <RuneHelper>/tests/data [-v]`, or
//! `read_panels <picture.png> [window height]` for one picture of a window (or of a part of it).

use std::path::Path;

use valtrix_expedition::{GameLang, Picture, read};

fn load(path: &Path) -> (usize, usize, Vec<u8>) {
    let img = image::open(path).expect("picture").to_rgba8();
    let (w, h) = img.dimensions();
    let bgra = img.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    (w as usize, h as usize, bgra)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = Path::new(args.first().expect("path"));
    let verbose = args.iter().any(|a| a == "-v");
    if root.is_file() {
        let (width, height, bgra) = load(root);
        // A cut-out of a window: the window's own height as the second argument.
        let window_height = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(height);
        let t = std::time::Instant::now();
        let p = read(
            Picture {
                width,
                height,
                bgra: &bgra,
                window_height,
            },
            None,
            None,
        );
        println!("{:?} ms", t.elapsed().as_millis());
        if let Some(p) = p {
            println!("{:?}", p.lang);
            for r in p.rows {
                let found = r.found.map(|m| (m.reward.name.as_str(), m.quantity, m.fit));
                println!("{:?} edge {} {:?} -> {found:?}", r.area, r.edge, r.text);
            }
        }
        return;
    }
    let codes = ["en", "ru", "de", "fr", "es", "pt", "ko", "ja", "zh", "th"];
    for (code, lang) in codes.into_iter().zip(GameLang::ALL) {
        let (mut rows, mut good, mut wrong, mut panels, mut other, mut ms) = (0, 0, 0, 0, 0, 0);
        for (width, window) in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)] {
            let dir = root.join(code).join("panels").join(width.to_string());
            let Ok(files) = std::fs::read_dir(&dir) else { continue };
            let mut files: Vec<_> = files.flatten().map(|f| f.path()).collect();
            files.sort();
            for f in files {
                let name = f.file_name().unwrap().to_string_lossy().into_owned();
                let truth = root
                    .join(code)
                    .join("truth")
                    .join(width.to_string())
                    .join(format!("{name}.txt"));
                let Ok(truth) = std::fs::read_to_string(truth) else {
                    continue;
                };
                let (w, h, bgra) = load(&f);
                let t = std::time::Instant::now();
                let p = read(
                    Picture {
                        width: w,
                        height: h,
                        bgra: &bgra,
                        window_height: window,
                    },
                    None,
                    None,
                );
                ms += t.elapsed().as_millis();
                panels += 1;
                let got: Vec<(String, Option<u32>)> = p
                    .iter()
                    .flat_map(|p| &p.rows)
                    .filter_map(|r| r.found)
                    .map(|m| (m.reward.name_in(lang).to_owned(), m.quantity))
                    .collect();
                other += usize::from(p.as_ref().is_some_and(|p| p.lang != lang));
                let mut left = got.clone();
                let mut missed = Vec::new();
                for l in truth.lines().filter(|l| l.contains("qty=")) {
                    let q: u32 = l
                        .split("qty=")
                        .nth(1)
                        .unwrap()
                        .split(' ')
                        .next()
                        .unwrap()
                        .parse()
                        .unwrap();
                    let name = l.split(" name=\"").nth(1).unwrap().trim_end_matches('"');
                    rows += 1;
                    let same =
                        |g: &(String, Option<u32>)| (g.0 == name || name.ends_with(&g.0)) && g.1.is_none_or(|n| n == q);
                    match left.iter().position(same) {
                        Some(i) => {
                            left.remove(i);
                            good += 1;
                        }
                        None => missed.push((q, name.to_owned())),
                    }
                }
                wrong += left.len();
                if verbose && !(missed.is_empty() && left.is_empty()) {
                    println!("{code} {width} {name}: missed {missed:?}, extra {left:?}");
                    for r in p.iter().flat_map(|p| &p.rows).filter(|r| r.found.is_none()) {
                        println!("    unread {:?} {:?}", r.text, r.area);
                    }
                }
            }
        }
        println!("{code}: {good}/{rows} rows, {wrong} wrong, {panels} panels, {other} in another language, {ms} ms");
    }
}
