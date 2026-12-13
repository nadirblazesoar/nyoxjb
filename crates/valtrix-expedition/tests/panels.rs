//! Real panels of the 1920x1080 client (RuneHelper test data, MIT, see
//! `data/LICENSE-RuneHelper`): the language and the rewards are read.

use valtrix_expedition::{GameLang, Picture, look, read};

fn rewards(name: &str) -> (GameLang, Vec<(String, Option<u32>)>) {
    let path = format!("{}/tests/panels/{name}.png", env!("CARGO_MANIFEST_DIR"));
    let img = image::open(path).expect("picture").to_rgba8();
    let (w, h) = img.dimensions();
    let bgra: Vec<u8> = img.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    let pic = Picture {
        width: w as usize,
        height: h as usize,
        bgra: &bgra,
        window_height: 1080,
    };
    let panel = read(pic, None, None).expect("panel");
    let rows = panel.rows.iter().filter_map(|r| r.found);
    (panel.lang, rows.map(|m| (m.reward.name.clone(), m.quantity)).collect())
}

#[test]
fn a_russian_panel() {
    let (lang, rows) = rewards("ru");
    assert_eq!(lang, GameLang::Ru);
    for want in [("Divine Orb", 2), ("Chaos Orb", 3), ("Greater Chaos Orb", 3)] {
        assert!(
            rows.contains(&(want.0.to_owned(), Some(want.1))),
            "{want:?} in {rows:?}"
        );
    }
}

/// A single reward (its runes above the name), on a strip of the whole window.
#[test]
fn a_panel_with_one_reward() {
    let (lang, rows) = rewards("en-one-row");
    assert_eq!(lang, GameLang::En);
    assert_eq!(rows, [("Transcendent Alloy".to_owned(), Some(1))]);
}

#[test]
fn a_panel_of_uniques() {
    let (lang, rows) = rewards("en-uniques");
    assert_eq!(lang, GameLang::En);
    let names: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "Unique Sword",
            "Unique Two Hand Mace",
            "Unique Talisman",
            "Unique Spear",
            "Unique Quarterstaff",
            "Unique One Hand Mace"
        ]
    );
}

#[test]
fn a_japanese_panel() {
    let (lang, rows) = rewards("ja");
    assert_eq!(lang, GameLang::Ja);
    assert!(rows.len() >= 6, "{rows:?}");
}

/// The panel `up` pixels scrolled, on a dark 1920x1080 window at 40, 150.
fn window(up: u32) -> Vec<u8> {
    let path = format!("{}/tests/panels/ru.png", env!("CARGO_MANIFEST_DIR"));
    let img = image::open(path).expect("picture").to_rgba8();
    let mut bgra = [20, 25, 30, 255].repeat(1920 * 1080);
    for (x, y, p) in img.enumerate_pixels().filter(|(_, y, _)| *y >= up) {
        let i = (((y - up + 150) * 1920 + x + 40) * 4) as usize;
        bgra[i..i + 3].copy_from_slice(&[p[2], p[1], p[0]]);
    }
    bgra
}

#[test]
fn the_panel_is_noticed_and_so_is_scrolling() {
    let of = |bgra: &[u8]| {
        let pic = Picture {
            width: 1920,
            height: 1080,
            bgra,
            window_height: 1080,
        };
        look(pic, [0.0, 0.0])
    };
    let start = std::time::Instant::now();
    let seen = of(&window(0)).expect("panel");
    println!("{} rows, {:?}", seen.rows.len(), start.elapsed());
    assert!(seen.rows.len() >= 8, "{seen:?}");
    assert!(seen.same(&of(&window(0)).unwrap()));
    let scrolled = of(&window(81)).expect("panel");
    assert!(
        !seen.same(&scrolled) && !seen.mostly(&scrolled),
        "{seen:?} {scrolled:?}"
    );
    assert_eq!(of(&[20, 25, 30, 255].repeat(1920 * 1080)), None);

    // A part of the window gives the same places.
    let full = window(0);
    let part: Vec<u8> = (100..800)
        .flat_map(|y| full[(y * 1920 + 20) * 4..(y * 1920 + 620) * 4].to_vec())
        .collect();
    let pic = Picture {
        width: 600,
        height: 700,
        bgra: &part,
        window_height: 1080,
    };
    assert!(look(pic, [20.0, 100.0]).unwrap().same(&seen));
}
