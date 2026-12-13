// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Runs every engine query on a Path of Building XML file and prints the results.
//!
//! ```text
//! cargo run -p valtrix-pobcalc --example calc_build -- build.xml [item.txt]
//! ```

use std::time::Instant;

use valtrix_pobcalc::{ConfigValue, DAMAGE_TYPES, Engine, Stats};

fn pct(new: f64, old: f64) -> String {
    if old.abs() < 1e-9 {
        return "—".into();
    }
    format!("{:+.1}%", (new / old - 1.0) * 100.0)
}

fn delta(s: &Stats, b: &Stats) -> String {
    format!(
        "dps {} life {:+.0} es {:+.0} ehp {} fire {:+.0} cold {:+.0} light {:+.0} chaos {:+.0}",
        pct(s.dps, b.dps),
        s.life - b.life,
        s.es - b.es,
        pct(s.ehp, b.ehp),
        s.fire - b.fire,
        s.cold - b.cold,
        s.lightning - b.lightning,
        s.chaos - b.chaos
    )
}

fn main() {
    let mut args = std::env::args().skip(1);
    let xml = std::fs::read_to_string(args.next().expect("usage: calc_build <build.xml> [item.txt]")).expect("read");
    let item = args.next().map(|p| std::fs::read_to_string(p).expect("read item"));
    std::thread::Builder::new()
        .stack_size(valtrix_pobcalc::STACK_SIZE)
        .spawn(move || {
            let t = Instant::now();
            let mut engine = Engine::new().expect("start");
            println!("start {:.2}s", t.elapsed().as_secs_f64());
            let t = Instant::now();
            engine.load(&xml, &[]).expect("load");
            println!("load {:.2}s", t.elapsed().as_secs_f64());

            let t = Instant::now();
            let rows = engine.groups().expect("groups");
            println!("groups {:.2}s", t.elapsed().as_secs_f64());
            for r in &rows {
                let sum: f64 = r.hit.iter().sum();
                let parts: Vec<String> = DAMAGE_TYPES
                    .iter()
                    .zip(r.hit)
                    .filter(|(_, v)| *v > 0.0 && sum > 0.0)
                    .map(|(t, v)| format!("{t} {:.0}%", v / sum * 100.0))
                    .collect();
                println!(
                    "  {:2} set {} {:<22} hit {:>8.0} combined {:>8.0} minion {:>6.0} {} {}",
                    r.index,
                    r.weapon_set,
                    r.label,
                    r.hit_dps,
                    r.combined_dps,
                    r.minion_dps,
                    parts.join(", "),
                    r.error.clone().unwrap_or_default()
                );
            }

            let t = Instant::now();
            let d = engine.defence().expect("defence");
            println!("defence {:.2}s: {d:?}", t.elapsed().as_secs_f64());

            let t = Instant::now();
            let cfg = engine.config().expect("config");
            println!("config {:.2}s: {} options", t.elapsed().as_secs_f64(), cfg.len());
            for c in cfg.iter().take(12) {
                println!("  [{}] {} {} on={} value={}", c.section, c.var, c.label, c.on, c.value);
            }

            if let Some(item) = &item {
                let t = Instant::now();
                match engine.item(item) {
                    Ok(c) => {
                        println!("item {:.2}s", t.elapsed().as_secs_f64());
                        for s in &c.slots {
                            println!(
                                "  {} (replacing {:?}): {}",
                                s.slot,
                                s.replaced,
                                delta(&s.stats, &c.base)
                            );
                        }
                    }
                    Err(e) => println!("item failed: {e}"),
                }
            }

            let main = rows
                .iter()
                .max_by(|a, b| a.combined_dps.total_cmp(&b.combined_dps))
                .map_or(1, |r| r.index);
            let t = Instant::now();
            let s = engine.supports(main).expect("supports");
            println!(
                "supports for group {main} {:.2}s: {} socketed, {} candidates",
                t.elapsed().as_secs_f64(),
                s.supports,
                s.candidates.len()
            );
            for c in &s.current {
                println!("  without {}: {}", c.name, pct(c.stats.dps, s.base.dps));
            }
            let mut cands = s.candidates.clone();
            cands.sort_by(|a, b| b.stats.dps.total_cmp(&a.stats.dps));
            for c in cands.iter().take(8) {
                println!("  + {}: {}", c.name, pct(c.stats.dps, s.base.dps));
            }

            let t = Instant::now();
            let p = engine.nodes(6, 5).expect("nodes");
            println!(
                "nodes {:.2}s: {} nodes, {} paths",
                t.elapsed().as_secs_f64(),
                p.nodes.len(),
                p.paths.len()
            );
            let mut paths = p.paths.clone();
            paths.sort_by(|a, b| {
                let k = |n: &valtrix_pobcalc::NodeGain| (n.stats.dps / p.base.dps - 1.0) / n.dist as f64;
                k(b).total_cmp(&k(a))
            });
            for n in paths.iter().take(6) {
                println!(
                    "  {} ({} pts, {}): {}",
                    n.name,
                    n.dist,
                    n.kind,
                    delta(&n.stats, &p.base)
                );
            }

            let t = Instant::now();
            let sheet = engine.sheet().expect("sheet");
            println!("sheet {:.2}s: {} numbers", t.elapsed().as_secs_f64(), sheet.len());

            let t = Instant::now();
            let b = engine.breakdown().expect("breakdown");
            println!("breakdown {:.2}s: {} stats", t.elapsed().as_secs_f64(), b.len());
            for st in &b {
                let mut rows = st.rows.clone();
                rows.sort_by(|a, b| b.value.abs().total_cmp(&a.value.abs()));
                let top: Vec<String> = rows
                    .iter()
                    .take(4)
                    .map(|r| format!("{} {:+.0} {}:{}", r.kind, r.value, r.source, r.name))
                    .collect();
                println!("  {:<16} {} rows: {}", st.key, st.rows.len(), top.join(" | "));
            }

            let t = Instant::now();
            let a = engine.anoints().expect("anoints");
            println!(
                "anoints {:.2}s: {} notables, amulet {}, current {:?}",
                t.elapsed().as_secs_f64(),
                a.nodes.len(),
                a.amulet,
                a.current
            );
            let mut nodes = a.nodes.clone();
            nodes.sort_by(|x, y| y.stats.dps.total_cmp(&x.stats.dps));
            for n in nodes.iter().take(5) {
                println!("  {}: {}", n.name, delta(&n.stats, &a.base));
            }

            if let Some(first) = p.paths.first() {
                let t = Instant::now();
                let actions = [valtrix_pobcalc::NodeAction {
                    id: first.id,
                    alloc: true,
                }];
                let w = engine.tree_whatif(&actions).expect("tree what-if");
                println!(
                    "tree what-if {:.2}s: {} ({} pts) -> points {} -> {}, {} nodes: {}",
                    t.elapsed().as_secs_f64(),
                    first.name,
                    first.dist,
                    w.used_before,
                    w.used,
                    w.nodes.len(),
                    delta(&w.stats, &w.base)
                );
                let again = engine.defence().expect("defence after what-if");
                println!("  restored: {}", again.stats == d.stats);
            }

            for slot in ["Ring 1", "Body Armour", "Weapon 1", "Amulet"] {
                let t = Instant::now();
                match engine.weights(slot, "both") {
                    Ok(w) => {
                        println!(
                            "weights {slot} {:.2}s: {} mods, category {}, min {:.1}",
                            t.elapsed().as_secs_f64(),
                            w.weights.len(),
                            w.category,
                            w.min
                        );
                        for m in w.weights.iter().take(5) {
                            println!("  {:>8.3} ({:>6.1}) {} {}", m.weight, m.gain, m.id, m.text);
                        }
                    }
                    Err(e) => println!("weights {slot} failed: {e}"),
                }
            }
            if let Some(g) = &s.gem {
                println!(
                    "gem {} lvl {} q{}: +1 level {}, 20% quality {}",
                    g.name,
                    g.level,
                    g.quality,
                    g.level_up.map_or("—".into(), |x| pct(x.dps, s.base.dps)),
                    g.quality_max.map_or("—".into(), |x| pct(x.dps, s.base.dps))
                );
            }
            if let Some(r) = rows.iter().max_by(|a, b| a.combined_dps.total_cmp(&b.combined_dps)) {
                println!("info of {}: {:?}", r.label, r.info);
            }

            let t = Instant::now();
            engine
                .load(&xml, &[("enemyIsBoss".into(), ConfigValue::List("Pinnacle".into()))])
                .expect("load with config");
            let rows2 = engine.groups().expect("groups");
            println!("pinnacle boss {:.2}s", t.elapsed().as_secs_f64());
            for (a, b) in rows.iter().zip(&rows2) {
                println!("  {:<22} {:>8.0} -> {:>8.0}", a.label, a.combined_dps, b.combined_dps);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
