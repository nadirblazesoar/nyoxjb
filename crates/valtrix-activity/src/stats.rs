// free signals: https://194-242-56-10.sslip.io/m/gh
//! Turns a stream of log lines into play statistics: time in game per day and per
//! kind of area, sessions, maps run, level-ups and deaths per character, the last
//! areas visited and where the player is now.
//!
//! **Play time** is the sum of the gaps between consecutive log lines, counting only
//! gaps of at most [`IDLE_GAP`] and never while AFK mode is on. The game writes many
//! lines a minute while it runs (on a real log 99.9 % of the gaps are under two
//! minutes), so long silences are the client sitting idle or closed. A gap longer than
//! [`SESSION_GAP`], or a new `LOG FILE OPENING`, starts a new session.

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};
use valtrix_clientlog::{LogTime, parse_line};

use crate::events::{AreaKind, Event, classify, parse_event};

/// Longest gap between two lines still counted as play time.
pub const IDLE_GAP: i64 = 5 * 60;
/// A longer silence ends the session.
pub const SESSION_GAP: i64 = 15 * 60;
/// Areas kept for the "recent areas" list.
const MAX_VISITS: usize = 60;
const MAX_SESSIONS: usize = 120;
const MAX_LEVEL_SAMPLES: usize = 400;
const MAX_CHARACTERS: usize = 32;
/// Names of other players remembered (party members, people met in towns).
const MAX_OTHERS: usize = 256;

/// Totals of one calendar day (local time, as the log writes it).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DayStats {
    /// Play time, seconds.
    pub active: u32,
    /// Play time by [`AreaKind`] (index = `AreaKind::index`); time before the first
    /// area of a session (login, character select) is in `active` only.
    pub kinds: [u32; 4],
    pub sessions: u16,
    /// Map instances entered (re-entering the same instance counts once).
    pub maps: u16,
    pub deaths: u16,
    pub level_ups: u16,
}

impl DayStats {
    pub fn add(&mut self, o: &DayStats) {
        self.active += o.active;
        for (a, b) in self.kinds.iter_mut().zip(o.kinds) {
            *a += b;
        }
        self.sessions += o.sessions;
        self.maps += o.maps;
        self.deaths += o.deaths;
        self.level_ups += o.level_ups;
    }
}

/// One stay in an area instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visit {
    /// Internal id (`MapSavanna`).
    pub id: String,
    /// Display name from `[SCENE] Set Source`; empty until it is logged.
    pub name: String,
    /// Area level.
    pub level: u32,
    pub kind: AreaKind,
    pub seed: u64,
    pub entered: LogTime,
    /// Play time spent there, seconds.
    pub active: u32,
    pub deaths: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub start: LogTime,
    pub end: LogTime,
    /// Play time inside the session, seconds.
    pub active: u32,
    /// Map instances entered in the session.
    #[serde(default)]
    pub maps: u16,
    /// Play time in maps, seconds.
    #[serde(default)]
    pub map_active: u32,
    #[serde(default)]
    pub deaths: u16,
    #[serde(default)]
    pub level_ups: u16,
}

/// One map (by its internal id) on one day: how often it was run, how long it took
/// and how often the player died there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MapStat {
    /// Display name, once the log has written it.
    pub name: String,
    /// Instances entered (re-entering the same instance counts once).
    pub runs: u16,
    /// Play time there, seconds.
    pub active: u32,
    pub deaths: u16,
}

impl MapStat {
    pub fn add(&mut self, o: &MapStat) {
        if self.name.is_empty() {
            self.name.clone_from(&o.name);
        }
        self.runs += o.runs;
        self.active += o.active;
        self.deaths += o.deaths;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Character {
    pub name: String,
    /// Ascendancy or class as the log writes it.
    pub class: String,
    pub level: u32,
    /// Last level-up or death.
    pub last_seen: LogTime,
    /// `(time, new level)` for every level-up, oldest first.
    pub levels: Vec<(LogTime, u32)>,
    pub deaths: u32,
    /// Day → deaths counted in that day's totals (taken back if the name turns out to be
    /// another player's).
    #[serde(default)]
    pub death_days: BTreeMap<i64, u16>,
    /// Day → level-ups counted in that day's totals.
    #[serde(default)]
    pub level_days: BTreeMap<i64, u16>,
}

/// Everything the dashboard knows from the log.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Activity {
    /// Day number (`LogTime::day`) → totals.
    pub days: BTreeMap<i64, DayStats>,
    /// Oldest first; while `in_area` the last one is the current area.
    pub visits: VecDeque<Visit>,
    /// Oldest first; the last one may still be running.
    pub sessions: VecDeque<Session>,
    pub characters: Vec<Character>,
    pub first_time: Option<LogTime>,
    pub last_time: Option<LogTime>,
    pub afk: bool,
    /// The last visit is still going on (no new session since).
    pub in_area: bool,
    /// An area was generated and its `[SCENE]` name has not been seen yet.
    pending_scene: bool,
    /// Lines before this time (the current league's start) are skipped.
    pub since: Option<LogTime>,
    /// Other players seen in the user's areas (`… has joined the area.`): the log writes
    /// their level-ups and deaths too, and they are not the user's.
    pub others: VecDeque<String>,
    /// Day number → map id → that map on that day.
    pub map_days: BTreeMap<i64, BTreeMap<String, MapStat>>,
}

impl Activity {
    /// Feeds one raw log line. Returns `true` when it was an event (not just time).
    pub fn feed_line(&mut self, line: &str) -> bool {
        match parse_line(line) {
            Some(l) => self.feed(l.time, l.message),
            None => false,
        }
    }

    /// Feeds one parsed line. Returns `true` when it was an event.
    pub fn feed(&mut self, time: LogTime, message: &str) -> bool {
        if self.since.is_some_and(|s| time < s) {
            return false;
        }
        let event = parse_event(message);
        let opened = matches!(event, Some(Event::LogOpened));
        self.tick(time, opened);
        let Some(event) = event else {
            return false;
        };
        let day = time.day();
        match event {
            Event::LogOpened => {}
            Event::AreaGenerated { level, id, seed } => {
                let kind = classify(id);
                if kind == AreaKind::Map {
                    // Coming back to the same map instance (same id and seed) is one map.
                    let again = seed != 0
                        && self
                            .visits
                            .iter()
                            .rev()
                            .take(12)
                            .any(|v| v.id == id && v.seed == seed && time.0 - v.entered.0 < 6 * 3600);
                    if !again {
                        self.days.entry(day).or_default().maps += 1;
                        if let Some(s) = self.sessions.back_mut() {
                            s.maps += 1;
                        }
                        self.map_days
                            .entry(day)
                            .or_default()
                            .entry(id.to_owned())
                            .or_default()
                            .runs += 1;
                    }
                }
                self.visits.push_back(Visit {
                    id: id.to_owned(),
                    name: String::new(),
                    level,
                    kind,
                    seed,
                    entered: time,
                    active: 0,
                    deaths: 0,
                });
                while self.visits.len() > MAX_VISITS {
                    self.visits.pop_front();
                }
                self.in_area = true;
                self.pending_scene = true;
            }
            Event::Scene(name) => {
                if !self.pending_scene {
                    return false;
                }
                self.pending_scene = false;
                if let Some(v) = self.visits.back_mut() {
                    name.clone_into(&mut v.name);
                    if v.kind == AreaKind::Map {
                        let stat = self.map_days.entry(day).or_default().entry(v.id.clone()).or_default();
                        name.clone_into(&mut stat.name);
                    }
                }
            }
            Event::OtherPlayer { name } => {
                if !self.others.iter().any(|o| o == name) {
                    self.others.push_back(name.to_owned());
                    while self.others.len() > MAX_OTHERS {
                        self.others.pop_front();
                    }
                }
                // Counted as the user's before the first such line: take it back.
                if let Some(i) = self.characters.iter().position(|c| c.name == name) {
                    let c = self.characters.remove(i);
                    for (day, n) in c.death_days {
                        if let Some(d) = self.days.get_mut(&day) {
                            d.deaths = d.deaths.saturating_sub(n);
                        }
                    }
                    for (day, n) in c.level_days {
                        if let Some(d) = self.days.get_mut(&day) {
                            d.level_ups = d.level_ups.saturating_sub(n);
                        }
                    }
                }
            }
            Event::LevelUp { name, class, level } => {
                if self.others.iter().any(|o| o == name) {
                    return false;
                }
                let gained = match self.characters.iter_mut().find(|c| c.name == name) {
                    Some(c) => {
                        let gained = level > c.level;
                        c.level = level;
                        class.clone_into(&mut c.class);
                        c.last_seen = time;
                        c.levels.push((time, level));
                        if c.levels.len() > MAX_LEVEL_SAMPLES {
                            c.levels.remove(0);
                        }
                        gained
                    }
                    None => {
                        self.characters.push(Character {
                            name: name.to_owned(),
                            class: class.to_owned(),
                            level,
                            last_seen: time,
                            levels: vec![(time, level)],
                            deaths: 0,
                            death_days: BTreeMap::new(),
                            level_days: BTreeMap::new(),
                        });
                        if self.characters.len() > MAX_CHARACTERS {
                            // Drop the character seen longest ago.
                            if let Some(i) = (0..self.characters.len()).min_by_key(|&i| self.characters[i].last_seen) {
                                self.characters.remove(i);
                            }
                        }
                        true
                    }
                };
                if gained {
                    self.days.entry(day).or_default().level_ups += 1;
                    if let Some(s) = self.sessions.back_mut() {
                        s.level_ups += 1;
                    }
                    if let Some(c) = self.characters.iter_mut().find(|c| c.name == name) {
                        *c.level_days.entry(day).or_default() += 1;
                    }
                }
            }
            Event::Slain { name } => {
                // Other players' deaths are logged too: count only the player's own
                // characters (the ones whose level-ups the log shows, and who never
                // "joined the area"). Before the first level-up nothing is known, so a
                // death of a name that is not another player's counts.
                if self.others.iter().any(|o| o == name) {
                    return false;
                }
                let known = self.characters.is_empty();
                let own = self.characters.iter_mut().find(|c| c.name == name);
                if own.is_none() && !known {
                    return false;
                }
                if let Some(c) = own {
                    c.deaths += 1;
                    c.last_seen = time;
                    *c.death_days.entry(day).or_default() += 1;
                }
                self.days.entry(day).or_default().deaths += 1;
                if let Some(s) = self.sessions.back_mut() {
                    s.deaths += 1;
                }
                if self.in_area
                    && let Some(v) = self.visits.back_mut()
                {
                    v.deaths += 1;
                    if v.kind == AreaKind::Map {
                        let stat = self.map_days.entry(day).or_default().entry(v.id.clone()).or_default();
                        stat.deaths += 1;
                    }
                }
            }
            Event::Afk(on) => self.afk = on,
        }
        true
    }

    /// Play-time accounting for a line at `time`.
    fn tick(&mut self, time: LogTime, opened: bool) {
        self.first_time.get_or_insert(time);
        let gap = self.last_time.map(|last| time.0 - last.0);
        if gap.is_some_and(|g| g < 0) {
            // Clock went back (DST, manual change): keep the newest time only.
            self.last_time = Some(time.max(self.last_time.unwrap_or(time)));
            return;
        }
        let new_session = opened || gap.is_none_or(|g| g > SESSION_GAP);
        if new_session {
            self.in_area = false;
            self.pending_scene = false;
            self.afk = false;
            self.days.entry(time.day()).or_default().sessions += 1;
            self.sessions.push_back(Session {
                start: time,
                end: time,
                active: 0,
                maps: 0,
                map_active: 0,
                deaths: 0,
                level_ups: 0,
            });
            while self.sessions.len() > MAX_SESSIONS {
                self.sessions.pop_front();
            }
        } else if let Some(g) = gap
            && g > 0
            && g <= IDLE_GAP
            && !self.afk
        {
            let g = g as u32;
            let day = self.days.entry(time.day()).or_default();
            day.active += g;
            let mut in_map = false;
            if self.in_area
                && let Some(v) = self.visits.back_mut()
            {
                day.kinds[v.kind.index()] += g;
                v.active += g;
                if v.kind == AreaKind::Map {
                    in_map = true;
                    let stats = self.map_days.entry(time.day()).or_default();
                    match stats.get_mut(&v.id) {
                        Some(m) => m.active += g,
                        None => {
                            stats.insert(
                                v.id.clone(),
                                MapStat {
                                    name: v.name.clone(),
                                    active: g,
                                    ..MapStat::default()
                                },
                            );
                        }
                    }
                }
            }
            if let Some(s) = self.sessions.back_mut() {
                s.active += g;
                if in_map {
                    s.map_active += g;
                }
            }
        }
        if let Some(s) = self.sessions.back_mut() {
            s.end = time;
        }
        self.last_time = Some(time);
    }

    /// The area the player is in (or was in when the log last wrote).
    pub fn current(&self) -> Option<&Visit> {
        self.visits.back().filter(|_| self.in_area)
    }

    /// Totals of one day (zero when nothing was logged).
    pub fn day(&self, day: i64) -> DayStats {
        self.days.get(&day).copied().unwrap_or_default()
    }

    /// Totals of the days `from..=to`.
    pub fn range(&self, from: i64, to: i64) -> DayStats {
        let mut sum = DayStats::default();
        for d in self.days.range(from..=to).map(|(_, d)| d) {
            sum.add(d);
        }
        sum
    }

    /// The character seen most recently.
    pub fn main_character(&self) -> Option<&Character> {
        self.characters.iter().max_by_key(|c| c.last_seen)
    }

    /// Drops day totals older than `keep_days` before `today`.
    pub fn prune(&mut self, today: i64, keep_days: i64) {
        self.days.retain(|d, _| *d > today - keep_days);
        self.map_days.retain(|d, _| *d > today - keep_days);
    }

    /// Every map run on the days `from..=to`, the one that took the most time first.
    pub fn maps(&self, from: i64, to: i64) -> Vec<MapStat> {
        let mut sum: BTreeMap<&str, MapStat> = BTreeMap::new();
        for stats in self.map_days.range(from..=to).map(|(_, m)| m) {
            for (id, m) in stats {
                sum.entry(id).or_default().add(m);
            }
        }
        let mut out: Vec<MapStat> = sum
            .into_iter()
            .map(|(id, mut m)| {
                if m.name.is_empty() {
                    m.name = id.to_owned();
                }
                m
            })
            .filter(|m| m.runs > 0)
            .collect();
        out.sort_by(|a, b| b.active.cmp(&a.active).then_with(|| a.name.cmp(&b.name)));
        out
    }

    /// Nothing was read yet.
    pub fn is_empty(&self) -> bool {
        self.last_time.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_lines_before_the_league_start() {
        let mut a = Activity {
            since: LogTime::parse("2026/12/11 21:00:00"),
            ..Activity::default()
        };
        a.feed_line("2026/12/10 20:00:00 1 2 [INFO Client 1] : DemoExile (Monk) is now level 90");
        a.feed_line("2026/12/10 20:01:00 1 2 [INFO Client 1] : DemoExile has been slain.");
        assert!(a.characters.is_empty() && a.days.is_empty());
        a.feed_line("2026/12/12 20:00:00 1 2 [INFO Client 1] : DemoExile (Monk) is now level 2");
        a.feed_line("2026/12/12 20:01:00 1 2 [INFO Client 1] : DemoExile has been slain.");
        assert_eq!(a.characters.len(), 1);
        assert_eq!((a.characters[0].level, a.characters[0].deaths), (2, 1));
    }

    /// Synthetic lines in the real format; names are made up.
    fn line(t: &str, msg: &str) -> String {
        format!("{t} 1000 abcd1234 [INFO Client 4242] {msg}")
    }

    fn feed(a: &mut Activity, lines: &[(&str, &str)]) {
        for (t, m) in lines {
            if m.starts_with("*****") {
                a.feed_line(&format!("{t} {m}"));
            } else {
                a.feed_line(&line(t, m));
            }
        }
    }

    fn day(s: &str) -> i64 {
        LogTime::parse(&format!("{s} 00:00:00")).unwrap().day()
    }

    #[test]
    fn counts_maps_by_name_and_per_session() {
        let mut a = Activity::default();
        feed(
            &mut a,
            &[
                ("2026/12/10 20:00:00", "***** LOG FILE OPENING *****"),
                ("2026/12/10 20:00:10", ": DemoExile (Monk) is now level 80"),
                (
                    "2026/12/10 20:01:00",
                    "Generating level 80 area \"MapSavanna\" with seed 11",
                ),
                ("2026/12/10 20:01:01", "[SCENE] Set Source [Savannah]"),
                ("2026/12/10 20:03:01", ": DemoExile has been slain."),
                (
                    "2026/12/10 20:05:01",
                    "Generating level 1 area \"HideoutShoreline\" with seed 1",
                ),
                ("2026/12/10 20:05:02", "[SCENE] Set Source [Shoreline Hideout]"),
                (
                    "2026/12/10 20:06:02",
                    "Generating level 80 area \"MapSavanna\" with seed 12",
                ),
                ("2026/12/10 20:06:03", "[SCENE] Set Source [Savannah]"),
                ("2026/12/10 20:08:03", "[WINDOW] Gained focus"),
            ],
        );
        let day = LogTime::parse("2026/12/10 20:00:00").unwrap().day();
        let maps = a.maps(day, day);
        assert_eq!(maps.len(), 1);
        assert_eq!(
            (maps[0].name.as_str(), maps[0].runs, maps[0].deaths),
            ("Savannah", 2, 1)
        );
        // From entering to leaving: 4 min 1 s in the first run, 2 min 1 s in the second.
        assert_eq!(maps[0].active, 362);
        let s = a.sessions.back().unwrap();
        assert_eq!((s.maps, s.map_active, s.deaths, s.level_ups), (2, 362, 1, 1));
        assert!(a.maps(day + 1, day + 7).is_empty());
        a.prune(day + 500, 400);
        assert!(a.map_days.is_empty());
    }

    #[test]
    fn counts_play_time_areas_and_sessions() {
        let mut a = Activity::default();
        feed(
            &mut a,
            &[
                ("2026/12/10 20:00:00", "***** LOG FILE OPENING *****"),
                (
                    "2026/12/10 20:00:30",
                    "Generating level 1 area \"HideoutShoreline\" with seed 1",
                ),
                ("2026/12/10 20:00:31", "[SCENE] Set Source [(null)]"),
                ("2026/12/10 20:00:31", "[SCENE] Set Source [Shoreline Hideout]"),
                ("2026/12/10 20:02:31", "[WINDOW] Gained focus"),
                (
                    "2026/12/10 20:03:00",
                    "Generating level 79 area \"MapSavanna\" with seed 77",
                ),
                ("2026/12/10 20:03:01", "[SCENE] Set Source [Savannah]"),
                ("2026/12/10 20:06:01", "noise"),
                ("2026/12/10 20:08:00", ": DemoExile (Stormweaver) is now level 80"),
                // Back to the hideout and into the same map instance: still one map.
                (
                    "2026/12/10 20:09:00",
                    "Generating level 1 area \"HideoutShoreline\" with seed 1",
                ),
                (
                    "2026/12/10 20:10:00",
                    "Generating level 79 area \"MapSavanna\" with seed 77",
                ),
                ("2026/12/10 20:11:00", ": DemoExile has been slain."),
                ("2026/12/10 20:11:30", ": PartyFriend has been slain."),
                // 20 minutes of silence: the client sat idle, new session.
                ("2026/12/10 20:31:30", "noise"),
                ("2026/12/10 20:32:00", ": AFK mode is now ON. Autoreply \"x\""),
                ("2026/12/10 20:36:00", "noise"),
                ("2026/12/10 20:37:00", ": AFK mode is now OFF."),
                ("2026/12/10 20:38:00", "noise"),
            ],
        );
        let d = a.day(day("2026/12/10"));
        // 20:00:00 → 20:11:30 (690 s, all gaps ≤ 5 min) + 20:31:30 → 20:32:00 (30 s)
        // + 20:37 → 20:38 (60 s); the AFK stretch is not counted.
        assert_eq!(d.active, 690 + 30 + 60);
        assert_eq!(d.sessions, 2);
        assert_eq!(d.maps, 1);
        assert_eq!(d.deaths, 1, "party member's death not counted");
        assert_eq!(d.level_ups, 1);
        // Hideout 20:00:30 → 20:03:00 and 20:09 → 20:10; map 20:03 → 20:09 and 20:10 → 20:11:30.
        assert_eq!(d.kinds[AreaKind::Town.index()], 150 + 60);
        assert_eq!(d.kinds[AreaKind::Map.index()], 360 + 90);
        assert_eq!(a.visits.len(), 4);
        assert_eq!(a.visits[0].name, "Shoreline Hideout");
        assert_eq!(a.visits[1].name, "Savannah");
        assert_eq!(a.visits[3].deaths, 1);
        // The new session ended the stay in the map.
        assert!(a.current().is_none());
        assert_eq!(a.sessions.len(), 2);
        assert_eq!(a.sessions[0].active, 690);
        let c = a.main_character().unwrap();
        assert_eq!(
            (c.name.as_str(), c.class.as_str(), c.level, c.deaths),
            ("DemoExile", "Stormweaver", 80, 1)
        );
    }

    /// The log writes party members' level-ups and deaths as it writes the user's.
    #[test]
    fn other_players_are_not_the_users_characters() {
        let mut a = Activity::default();
        feed(
            &mut a,
            &[
                ("2026/12/12 20:00:00", "***** LOG FILE OPENING *****"),
                ("2026/12/12 20:01:00", ": DemoExile (Monk) is now level 10"),
                // Seen before the first "joined" line: counted, then taken back.
                ("2026/12/12 20:02:00", ": PartyFriend (Knight) is now level 30"),
                ("2026/12/12 20:02:30", ": PartyFriend has been slain."),
                ("2026/12/12 20:03:00", ": PartyFriend has joined the area."),
                ("2026/12/12 20:04:00", ": PartyFriend (Knight) is now level 31"),
                ("2026/12/12 20:04:30", ": PartyFriend has been slain."),
                ("2026/12/12 20:05:00", ": DemoExile has been slain."),
                ("2026/12/12 20:06:00", ": PartyFriend has left the area."),
            ],
        );
        assert_eq!(a.characters.len(), 1);
        let c = a.main_character().unwrap();
        assert_eq!((c.name.as_str(), c.level, c.deaths), ("DemoExile", 10, 1));
        let d = a.day(day("2026/12/12"));
        assert_eq!((d.level_ups, d.deaths), (1, 1));
        assert_eq!(a.others, ["PartyFriend"]);
    }

    #[test]
    fn current_area_and_scene_before_generation() {
        let mut a = Activity::default();
        feed(
            &mut a,
            &[
                ("2026/12/11 10:00:00", "***** LOG FILE OPENING *****"),
                // The world-map panel's scene comes before the area and must not name it.
                ("2026/12/11 10:00:10", "[SCENE] Set Source [Act 6]"),
                (
                    "2026/12/11 10:00:11",
                    "Generating level 64 area \"G6_town\" with seed 1",
                ),
                ("2026/12/11 10:00:11", "[SCENE] Set Source [(null)]"),
                ("2026/12/11 10:00:12", "[SCENE] Set Source [All That Remains]"),
                ("2026/12/11 10:00:20", "[SCENE] Set Source [Something Else]"),
            ],
        );
        let cur = a.current().unwrap();
        assert_eq!(
            (cur.id.as_str(), cur.name.as_str(), cur.level),
            ("G6_town", "All That Remains", 64)
        );
        assert_eq!(cur.kind, AreaKind::Town);
    }

    #[test]
    fn days_are_split_and_summed() {
        let mut a = Activity::default();
        feed(
            &mut a,
            &[
                ("2026/12/10 23:58:00", "***** LOG FILE OPENING *****"),
                ("2026/12/10 23:59:00", "noise"),
                ("2026/12/11 00:01:00", "noise"),
            ],
        );
        assert_eq!(a.day(day("2026/12/10")).active, 60);
        assert_eq!(a.day(day("2026/12/11")).active, 120);
        assert_eq!(a.range(day("2026/12/10"), day("2026/12/11")).active, 180);
        a.prune(day("2026/12/11"), 1);
        assert_eq!(a.days.len(), 1);
    }

    #[test]
    fn survives_a_json_round_trip() {
        let mut a = Activity::default();
        feed(
            &mut a,
            &[
                ("2026/12/10 20:00:00", "***** LOG FILE OPENING *****"),
                (
                    "2026/12/10 20:00:30",
                    "Generating level 79 area \"MapSavanna\" with seed 77",
                ),
            ],
        );
        let json = serde_json::to_string(&a).unwrap();
        let back: Activity = serde_json::from_str(&json).unwrap();
        assert_eq!(back, a);
    }
}
