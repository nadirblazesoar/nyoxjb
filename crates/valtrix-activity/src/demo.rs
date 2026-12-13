//! Synthetic activity for screenshots and previews. Clearly made up: the character
//! is `DemoExile`, and the lines are generated (in the real log format) and fed
//! through the same parser as a real `Client.txt`.

use valtrix_clientlog::LogTime;

use crate::stats::Activity;

/// Area ids and display names used by the demo (game area names, no player data).
const MAPS: &[(&str, &str)] = &[
    ("MapSavanna", "Savannah"),
    ("MapSunTemple", "Sun Temple"),
    ("MapAugury", "Augury"),
    ("MapBastille", "Bastille"),
    ("MapSteamingSprings", "Steaming Springs"),
    ("MapWaywardIsle", "Wayward Isle"),
];
const OTHER: &[(&str, &str)] = &[
    ("Abyss_Depths1", "Abyssal Depths"),
    ("Sanctum_1_Foyer_1", "Trial of the Sekhemas"),
];
const CAMPAIGN: &[(&str, &str)] = &[("G3_6_2", "Jiquani's Sanctum"), ("P2_5", "The Galai Gates")];
const HIDEOUT: (&str, &str) = ("HideoutShoreline", "Shoreline Hideout");
const TOWN: (&str, &str) = ("G_Endgame_Town", "The Ziggurat Refuge");

/// Small deterministic generator (xorshift).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
}

/// Fourteen days of play ending at `now` (today has a session in progress).
pub fn demo(now: LogTime) -> Activity {
    let mut a = Activity::default();
    let mut rng = Rng(0x5EED_D45B_0A2D);
    let mut level = 71u32;
    let mut seed = 1000u64;
    let today = now.day();
    let mut emit = |a: &mut Activity, t: i64, msg: &str| {
        a.feed(LogTime(t), msg);
    };
    // Hours played per day, oldest first (a weekend bump, one day off).
    let hours = [1.2, 2.5, 0.0, 3.1, 4.6, 2.2, 1.4, 2.8, 1.9, 0.6, 3.4, 5.1, 2.7, 1.8];
    for (i, h) in hours.iter().enumerate() {
        let day = today - (hours.len() - 1 - i) as i64;
        if *h == 0.0 {
            continue;
        }
        let is_today = day == today;
        let mut t = day * LogTime::DAY + if is_today { 0 } else { 19 * 3600 + rng.range(0, 3600) };
        let mut end = t + (*h * 3600.0) as i64;
        if is_today {
            // Today's session runs up to "now".
            t = now.0 - (*h * 3600.0) as i64;
            end = now.0;
        }
        emit(&mut a, t, "***** LOG FILE OPENING *****");
        let mut n = 0;
        while t < end {
            // Hideout, sometimes the town, then a map / other content.
            let (id, name) = if n % 5 == 4 { TOWN } else { HIDEOUT };
            area(
                &mut a,
                &mut t,
                &mut rng,
                (id, name, 1),
                &mut seed,
                (60, 240, end),
                &mut emit,
            );
            let roll = rng.range(0, 9);
            let (id, name, lvl) = if roll < 7 {
                let m = MAPS[rng.range(0, MAPS.len() as i64 - 1) as usize];
                (m.0, m.1, 79 + rng.range(0, 3) as u32)
            } else if roll < 9 {
                let m = OTHER[rng.range(0, OTHER.len() as i64 - 1) as usize];
                (m.0, m.1, 80)
            } else {
                let m = CAMPAIGN[rng.range(0, CAMPAIGN.len() as i64 - 1) as usize];
                (m.0, m.1, 65)
            };
            area(
                &mut a,
                &mut t,
                &mut rng,
                (id, name, lvl),
                &mut seed,
                (240, 520, end),
                &mut emit,
            );
            if t + 40 > end {
                break;
            }
            if rng.range(0, 6) == 0 {
                emit(&mut a, t + 3, ": DemoExile has been slain.");
            }
            if rng.range(0, 3) == 0 && level < 95 {
                level += 1;
                emit(
                    &mut a,
                    t + 6,
                    &format!(": DemoExile (Stormweaver) is now level {level}"),
                );
            }
            t += 10;
            n += 1;
        }
    }
    a
}

/// Enters `(id, name, level)` and writes a line every 40 s while staying there for
/// `min..=max` seconds (never past `limit`).
fn area(
    a: &mut Activity,
    t: &mut i64,
    rng: &mut Rng,
    (id, name, level): (&str, &str, u32),
    seed: &mut u64,
    (min, max, limit): (i64, i64, i64),
    emit: &mut impl FnMut(&mut Activity, i64, &str),
) {
    *seed += 7919;
    let s = if level == 1 { 1 } else { *seed };
    emit(a, *t, &format!("Generating level {level} area \"{id}\" with seed {s}"));
    emit(a, *t + 1, "[SCENE] Set Source [(null)]");
    emit(a, *t + 1, &format!("[SCENE] Set Source [{name}]"));
    let end = (*t + rng.range(min, max)).min(limit);
    while *t + 40 <= end {
        *t += 40;
        emit(a, *t, "[WINDOW] Gained focus");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_has_filled_charts() {
        let now = LogTime::parse("2026/12/17 21:30:00").unwrap();
        let a = demo(now);
        let today = now.day();
        let week = a.range(today - 6, today);
        assert!(week.active > 10 * 3600, "{week:?}");
        assert!(week.maps > 20);
        assert!(a.day(today).active > 3600);
        assert_eq!(a.day(today - 11).active, 0, "a day off");
        let c = a.main_character().unwrap();
        assert_eq!(c.name, "DemoExile");
        assert!(c.levels.len() > 10);
        assert!(a.current().is_some());
        assert!(a.last_time.unwrap() <= now);
    }
}
