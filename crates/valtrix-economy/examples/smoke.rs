//! Live check: fetch one category and one icon from poe.ninja.
//! `cargo run -p valtrix-economy --example smoke -- "<league>" <cache dir>`
use std::sync::Arc;
use std::time::{Duration, Instant};

use valtrix_economy::{Category, EconomyService};

fn main() {
    let mut args = std::env::args().skip(1);
    let league = args.next().unwrap_or_else(|| "Standard".into());
    let dir = args
        .next()
        .unwrap_or_else(|| std::env::temp_dir().join("valtrix-economy-smoke").display().to_string());
    let ua = "Valtrix/0.1.0 (contact: https://github.com/dvxzr/poe2-valtrix)".to_owned();
    let svc = EconomyService::new(dir.into(), ua, Arc::new(|| {}));
    svc.ensure(&league, Category::Currency);
    let start = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let st = svc.state(&league, Category::Currency);
        if let Some(e) = &st.error {
            panic!("failed: {e}");
        }
        if let (Some(d), false) = (&st.data, st.loading) {
            println!(
                "{} items, 1 div = {:.1} ex = {:.1} chaos",
                d.items.len(),
                d.ex_per_div,
                d.chaos_per_div
            );
            let mut top: Vec<_> = d.items.iter().collect();
            top.sort_by(|a, b| b.value_div.total_cmp(&a.value_div));
            for i in top.iter().take(5) {
                println!("  {:<28} {:>10.3} div  7d {:?}", i.name, i.value_div, i.change_7d);
            }
            let url = top[0].icon_url.clone().unwrap();
            let t = Instant::now();
            loop {
                if let Some(img) = svc.take_icon(&url) {
                    println!("icon {}x{} in {:?}", img.size[0], img.size[1], t.elapsed());
                    break;
                }
                assert!(t.elapsed() < Duration::from_secs(20), "icon timeout");
                std::thread::sleep(Duration::from_millis(100));
            }
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(25), "timeout");
    }
}
