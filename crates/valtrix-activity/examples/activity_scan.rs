//! Reads the detected (or given) `Client.txt` once and prints anonymous totals:
//! play time, sessions, maps, deaths, level-ups per day. No names are printed.
//!
//! `cargo run -p valtrix-activity --example activity_scan -- [path\to\Client.txt]`

use valtrix_activity::{Activity, AreaKind, LogTime};

fn main() {
    let path = std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .or_else(valtrix_clientlog::detect)
        .expect("no Client.txt found");
    let started = std::time::Instant::now();
    let mut a = Activity::default();
    let mut tail = valtrix_clientlog::Tailer::new(&path, valtrix_clientlog::TailState::default());
    let mut lines = 0usize;
    loop {
        let p = tail.poll(16 << 20, |l| {
            a.feed_line(l);
        });
        let p = p.expect("read failed");
        lines += p.lines;
        if p.at_end {
            break;
        }
    }
    println!("{lines} lines in {:.2?}", started.elapsed());
    let hm = |s: u32| format!("{}h{:02}m", s / 3600, s / 60 % 60);
    for (day, d) in a.days.iter().rev().take(14) {
        let t = LogTime(day * LogTime::DAY).to_string();
        println!(
            "{}  play {:>7}  map {:>7}  camp {:>7}  town {:>7}  other {:>7}  sess {:>2}  maps {:>3}  deaths {:>3}  lvl+ {:>2}",
            &t[..10],
            hm(d.active),
            hm(d.kinds[AreaKind::Map.index()]),
            hm(d.kinds[AreaKind::Campaign.index()]),
            hm(d.kinds[AreaKind::Town.index()]),
            hm(d.kinds[AreaKind::Other.index()]),
            d.sessions,
            d.maps,
            d.deaths,
            d.level_ups
        );
    }
    let named = a.visits.iter().filter(|v| !v.name.is_empty()).count();
    println!(
        "characters: {}, visits kept: {} ({} named), sessions kept: {}",
        a.characters.len(),
        a.visits.len(),
        named,
        a.sessions.len()
    );
}
