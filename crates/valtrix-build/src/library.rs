// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! The user's build library: builds saved from a Path of Building code, a pobb.in /
//! pastebin link (stored as the downloaded code, so it opens offline) or any other
//! text the importer understands, each with a name, an optional note and the date it
//! was added. Kept as JSON in the app data folder.
//!
//! Every entry also keeps a short summary (class, level, main skill) so the library
//! can be listed without decoding every build, and a fingerprint of the build to
//! recognise the one the user marked as their own.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::compare::main_skill_name;
use crate::model::Character;

const VERSION: u32 = 1;
/// More than any real library; protects the file from runaway growth.
const MAX_BUILDS: usize = 500;

/// One saved build.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedBuild {
    /// Unique within the library.
    pub id: u64,
    pub name: String,
    pub note: String,
    /// The build as the importer reads it (a PoB code, PoB XML, tree link …).
    pub text: String,
    /// Where it is refreshed from: a build-site link (`pobb.in/abc`) or a poe.ninja
    /// character page (`https://poe.ninja/…`, opened in the browser only).
    pub link: Option<String>,
    /// Unix seconds.
    pub added: u64,
    pub class: String,
    pub level: u32,
    pub main_skill: String,
    /// [`fingerprint`] of the build when it was added.
    pub fingerprint: String,
    /// Comparison steps the user ticked off (see `compare::NextStep::id`).
    pub done: Vec<String>,
    /// Unix seconds of the last refresh from its link (0 = never).
    pub refreshed: u64,
}

impl SavedBuild {
    pub fn added_at(&self) -> SystemTime {
        UNIX_EPOCH + std::time::Duration::from_secs(self.added)
    }

    pub fn is_done(&self, step: &str) -> bool {
        self.done.iter().any(|d| d == step)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct LibraryFile {
    version: u32,
    builds: Vec<SavedBuild>,
}

/// The library and where it is saved (`None` = memory only).
#[derive(Debug, Clone, Default)]
pub struct Library {
    pub builds: Vec<SavedBuild>,
    path: Option<PathBuf>,
}

/// `Infernalist · Fireball · 91` — the name a build gets when the user gives none.
pub fn default_name(ch: &Character) -> String {
    let mut parts = Vec::new();
    if !ch.class.is_empty() {
        parts.push(ch.class.clone());
    }
    if let Some(skill) = main_skill_name(ch) {
        parts.push(skill.to_owned());
    }
    if ch.level > 0 {
        parts.push(ch.level.to_string());
    }
    if parts.is_empty() {
        "Build".to_owned()
    } else {
        parts.join(" · ")
    }
}

/// A short, stable hash of what makes a build (class, level, items, gems, passives):
/// the same build imported twice has the same fingerprint.
pub fn fingerprint(ch: &Character) -> String {
    // FNV-1a: stable across Rust versions (stored on disk).
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut add = |s: &str| {
        for b in s.bytes().chain(std::iter::once(0)) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    add(&ch.class);
    add(&ch.level.to_string());
    for i in &ch.equipment {
        add(&i.slot);
        add(i.title());
        for (_, m) in &i.mods {
            add(m);
        }
    }
    for g in &ch.skills {
        for gem in &g.gems {
            add(&gem.name);
            add(&gem.level.unwrap_or(0).to_string());
        }
    }
    if let Some(t) = &ch.tree {
        let mut nodes = t.nodes.clone();
        nodes.sort_unstable();
        for n in nodes {
            add(&n.to_string());
        }
    }
    format!("{h:016x}")
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Library {
    /// Reads the library from `path` (missing or unreadable file = empty library).
    pub fn load(path: PathBuf) -> Self {
        let builds = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| match serde_json::from_str::<LibraryFile>(&text) {
                Ok(f) => Some(f.builds),
                Err(e) => {
                    tracing::warn!("build library unreadable ({e}); starting empty");
                    // Keep the broken file for the user instead of overwriting it.
                    let _ = std::fs::copy(&path, path.with_extension("json.bak"));
                    None
                }
            })
            .unwrap_or_default();
        Self {
            builds,
            path: Some(path),
        }
    }

    /// A library that is never written to disk (developer screenshots, tests).
    pub fn in_memory(builds: Vec<SavedBuild>) -> Self {
        Self { builds, path: None }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn get(&self, id: u64) -> Option<&SavedBuild> {
        self.builds.iter().find(|b| b.id == id)
    }

    fn get_mut(&mut self, id: u64) -> Option<&mut SavedBuild> {
        self.builds.iter_mut().find(|b| b.id == id)
    }

    /// Adds a parsed build; returns its id. `name` empty = [`default_name`].
    pub fn add(&mut self, ch: &Character, text: &str, link: Option<String>, name: &str, note: &str) -> u64 {
        let id = self
            .builds
            .iter()
            .map(|b| b.id)
            .max()
            .map_or(1, |m| m + 1)
            .max(now_secs().saturating_mul(1000));
        let name = name.trim();
        self.builds.push(SavedBuild {
            id,
            name: if name.is_empty() {
                default_name(ch)
            } else {
                name.to_owned()
            },
            note: note.trim().to_owned(),
            text: text.trim().to_owned(),
            link,
            added: now_secs(),
            class: ch.class.clone(),
            level: ch.level,
            main_skill: main_skill_name(ch).unwrap_or_default().to_owned(),
            fingerprint: fingerprint(ch),
            done: Vec::new(),
            refreshed: 0,
        });
        if self.builds.len() > MAX_BUILDS {
            // The oldest one: the order of the list is the user's.
            let oldest = self.builds.iter().enumerate().min_by_key(|(_, b)| b.added);
            if let Some(i) = oldest.map(|(i, _)| i) {
                self.builds.remove(i);
            }
        }
        self.save();
        id
    }

    /// Renames a build and sets its note (an empty name keeps the old one).
    pub fn edit(&mut self, id: u64, name: &str, note: &str) {
        if let Some(b) = self.get_mut(id) {
            let name = name.trim();
            if !name.is_empty() {
                b.name = name.to_owned();
            }
            b.note = note.trim().to_owned();
            self.save();
        }
    }

    /// Sets where a build is refreshed from (a build-site link or a poe.ninja page).
    pub fn set_link(&mut self, id: u64, link: Option<String>) {
        if let Some(b) = self.get_mut(id).filter(|b| b.link != link) {
            b.link = link;
            self.save();
        }
    }

    /// Replaces a saved build with a newer version of it (read again from its link):
    /// the text and the summary change; name, note and ticked steps stay.
    pub fn refresh(&mut self, id: u64, ch: &Character, text: &str, link: Option<String>) {
        if let Some(b) = self.get_mut(id) {
            b.text = text.trim().to_owned();
            if link.is_some() {
                b.link = link;
            }
            b.class = ch.class.clone();
            b.level = ch.level;
            b.main_skill = main_skill_name(ch).unwrap_or_default().to_owned();
            b.fingerprint = fingerprint(ch);
            b.refreshed = now_secs();
            self.save();
        }
    }

    /// Removes a build; returns it with its position (for undo).
    pub fn remove(&mut self, id: u64) -> Option<(usize, SavedBuild)> {
        let i = self.builds.iter().position(|b| b.id == id)?;
        let b = self.builds.remove(i);
        self.save();
        Some((i, b))
    }

    /// Puts a removed build back where it was.
    pub fn restore(&mut self, index: usize, build: SavedBuild) {
        if self.get(build.id).is_none() {
            self.builds.insert(index.min(self.builds.len()), build);
            self.save();
        }
    }

    /// Moves a build to position `to`. Not written to disk until [`Self::save_order`]:
    /// cards move many times while one is dragged.
    pub fn move_to(&mut self, id: u64, to: usize) {
        if let Some(i) = self.builds.iter().position(|b| b.id == id) {
            let b = self.builds.remove(i);
            self.builds.insert(to.min(self.builds.len()), b);
        }
    }

    pub fn save_order(&self) {
        self.save();
    }

    /// Ticks a comparison step off (or back on).
    pub fn set_done(&mut self, id: u64, step: &str, done: bool) {
        if let Some(b) = self.get_mut(id) {
            b.done.retain(|d| d != step);
            if done {
                b.done.push(step.to_owned());
            }
            self.save();
        }
    }

    /// The saved build with this fingerprint (the user's own build, when saved here).
    pub fn find_fingerprint(&self, fp: &str) -> Option<&SavedBuild> {
        self.builds.iter().find(|b| !fp.is_empty() && b.fingerprint == fp)
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let file = LibraryFile {
            version: VERSION,
            builds: self.builds.clone(),
        };
        let result = serde_json::to_string_pretty(&file)
            .map_err(std::io::Error::other)
            .and_then(|json| {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                // Write a temporary file, then replace: a crash never leaves half a file.
                let tmp = path.with_extension("json.tmp");
                std::fs::write(&tmp, json)?;
                std::fs::rename(&tmp, path)
            });
        if let Err(e) = result {
            tracing::warn!("saving the build library failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(class: &str, level: u32) -> Character {
        let xml = format!(
            r#"<PathOfBuilding2><Build level="{level}" className="Witch" ascendClassName="{class}"/>
            <Skills><Skill mainActiveSkill="1"><Gem nameSpec="Fireball" skillId="FireballPlayer"/></Skill></Skills>
            </PathOfBuilding2>"#
        );
        crate::pob::parse_xml(&xml).unwrap()
    }

    #[test]
    fn names_and_fingerprints() {
        let a = ch("Infernalist", 91);
        assert_eq!(default_name(&a), "Infernalist · Fireball · 91");
        assert_eq!(fingerprint(&a), fingerprint(&ch("Infernalist", 91)));
        assert_ne!(fingerprint(&a), fingerprint(&ch("Infernalist", 92)));
        assert_eq!(fingerprint(&a).len(), 16);
    }

    #[test]
    fn add_edit_remove_restore_persist() {
        let dir = std::env::temp_dir().join(format!("valtrix-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("build-library.json");
        let mut lib = Library::load(path.clone());
        assert!(lib.builds.is_empty());
        let a = lib.add(&ch("Infernalist", 91), " eNcode ", Some("pobb.in/x".into()), "", "");
        let b = lib.add(&ch("Blood Mage", 80), "eNother", None, "  Leveling  ", " note ");
        assert_ne!(a, b);
        assert_eq!(lib.get(a).unwrap().name, "Infernalist · Fireball · 91");
        assert_eq!(lib.get(a).unwrap().text, "eNcode");
        assert_eq!(lib.get(b).unwrap().name, "Leveling");
        assert_eq!(lib.get(b).unwrap().note, "note");
        assert_eq!(lib.get(b).unwrap().main_skill, "Fireball");

        lib.edit(a, "Endgame", "from a guide");
        lib.edit(a, "  ", "");
        assert_eq!(lib.get(a).unwrap().name, "Endgame");
        lib.set_done(a, "sup:fireball:x", true);
        assert!(lib.get(a).unwrap().is_done("sup:fireball:x"));

        // Written to disk and read back.
        let again = Library::load(path.clone());
        assert_eq!(again.builds, lib.builds);

        let (i, removed) = lib.remove(a).unwrap();
        assert_eq!((i, lib.builds.len()), (0, 1));
        lib.restore(i, removed);
        assert_eq!(lib.builds[0].id, a);
        assert_eq!(Library::load(path.clone()).builds.len(), 2);

        let fp = fingerprint(&ch("Blood Mage", 80));
        assert_eq!(lib.find_fingerprint(&fp).map(|b| b.id), Some(b));
        assert!(lib.find_fingerprint("").is_none());

        // A broken file starts an empty library and is kept as a backup.
        std::fs::write(&path, "{ not json").unwrap();
        assert!(Library::load(path.clone()).builds.is_empty());
        assert!(path.with_extension("json.bak").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn builds_keep_the_order_they_are_dragged_to() {
        let dir = std::env::temp_dir().join(format!("valtrix-library-order-{}", std::process::id()));
        let path = dir.join("build-library.json");
        let mut lib = Library::load(path.clone());
        let ids: Vec<u64> = (1..4).map(|l| lib.add(&ch("Lich", l), "eNx", None, "", "")).collect();
        let order = |l: &Library| l.builds.iter().map(|b| b.id).collect::<Vec<_>>();
        lib.move_to(ids[0], 2);
        assert_eq!(order(&lib), [ids[1], ids[2], ids[0]]);
        lib.move_to(ids[0], 0);
        assert_eq!(order(&lib), ids);
        lib.move_to(ids[2], 99);
        lib.move_to(ids[1], 0);
        lib.save_order();
        assert_eq!(order(&Library::load(path)), [ids[1], ids[0], ids[2]]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn memory_library_is_not_written() {
        let mut lib = Library::in_memory(Vec::new());
        lib.add(&ch("Lich", 70), "eNx", None, "", "");
        assert!(lib.path().is_none());
        assert_eq!(lib.builds.len(), 1);
    }

    #[test]
    fn refresh_keeps_name_note_and_steps() {
        let a = crate::parse_text(include_str!("../../../tests/fixtures/build/pob-target.xml")).unwrap();
        let mut lib = Library::in_memory(Vec::new());
        let id = lib.add(&a, "old", Some("pobb.in/x".into()), "Mine", "note");
        lib.set_done(id, "step", true);
        lib.refresh(id, &a, "new", None);
        let b = lib.get(id).unwrap();
        assert_eq!(
            (b.text.as_str(), b.name.as_str(), b.note.as_str()),
            ("new", "Mine", "note")
        );
        assert_eq!(b.link.as_deref(), Some("pobb.in/x"));
        assert!(b.is_done("step") && b.refreshed > 0);
    }
}
