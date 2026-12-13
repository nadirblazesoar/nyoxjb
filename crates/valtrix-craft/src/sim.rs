//! Crafting session: the history of item states with undo / redo and a seeded RNG.
//!
//! The RNG is not rewound by undo: using the same currency again after an undo gives a
//! new result, like crafting again in game. A session is reproducible from its seed and
//! the exact sequence of actions (undos included).

use std::collections::BTreeMap;

use crate::craft::{Action, Blocked, Event, apply};
use crate::item::CraftItem;
use crate::rng::Rng;

/// One state in the history.
#[derive(Debug, Clone)]
pub struct Step {
    pub item: CraftItem,
    /// What produced this state (`None` for the start).
    pub action: Option<Action>,
    pub events: Vec<Event>,
    /// Omens consumed by the action (indices into the rules).
    pub omens: Vec<usize>,
    /// How many times the action was used (more than 1: repeated until a goal).
    pub times: u32,
}

#[derive(Debug, Clone)]
pub struct Simulator {
    steps: Vec<Step>,
    /// Index of the current state; states after it can be redone.
    cursor: usize,
    seed: u64,
    rng: Rng,
}

impl Simulator {
    pub fn new(item: CraftItem, seed: u64) -> Self {
        Self {
            steps: vec![Step {
                item,
                action: None,
                events: Vec::new(),
                omens: Vec::new(),
                times: 1,
            }],
            cursor: 0,
            seed,
            rng: Rng::new(seed),
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Starts the RNG again from `seed` (the history is kept).
    pub fn reseed(&mut self, seed: u64) {
        self.seed = seed;
        self.rng = Rng::new(seed);
    }

    pub fn current(&self) -> &CraftItem {
        &self.steps[self.cursor].item
    }

    /// Uses `action` with these active omens. On success the redo tail is dropped and
    /// the consumed omens are returned.
    pub fn apply(&mut self, action: Action, omens: &[usize]) -> Result<Vec<usize>, Blocked> {
        let out = apply(&self.steps[self.cursor].item, action, omens, &mut self.rng)?;
        self.push(out.item, action, out.events, out.omens_used.clone(), 1);
        Ok(out.omens_used)
    }

    /// Adds a step after the current one; what could be redone is dropped.
    pub(crate) fn push(&mut self, item: CraftItem, action: Action, events: Vec<Event>, omens: Vec<usize>, times: u32) {
        self.steps.truncate(self.cursor + 1);
        self.steps.push(Step {
            item,
            action: Some(action),
            events,
            omens,
            times,
        });
        self.cursor += 1;
    }

    pub(crate) fn rng_mut(&mut self) -> &mut Rng {
        &mut self.rng
    }

    /// Sets the quality in the whole history: it is a condition of the craft, not a
    /// step, so steps stay comparable.
    pub fn set_quality(&mut self, quality: u32) {
        for s in &mut self.steps {
            s.item.quality = quality;
        }
    }

    /// Replaces the current item without a currency (e.g. a new item level); the
    /// history restarts from it.
    pub fn restart(&mut self, item: CraftItem) {
        *self = Self::new(item, self.seed);
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.steps.len()
    }

    pub fn undo(&mut self) -> bool {
        let ok = self.can_undo();
        if ok {
            self.cursor -= 1;
        }
        ok
    }

    pub fn redo(&mut self) -> bool {
        let ok = self.can_redo();
        if ok {
            self.cursor += 1;
        }
        ok
    }

    /// Jumps to step `i` of the history (later steps stay redoable).
    pub fn goto(&mut self, i: usize) {
        if i < self.steps.len() {
            self.cursor = i;
        }
    }

    /// Back to the starting item (kept in history; redo returns).
    pub fn reset(&mut self) {
        self.cursor = 0;
    }

    /// All steps (the first is the start); `cursor()` marks the current one.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Items used up to the current state, by name (currency, essences and omens).
    pub fn spent(&self) -> BTreeMap<&'static str, u32> {
        let mut out = BTreeMap::new();
        for s in &self.steps[1..=self.cursor] {
            if let Some(a) = s.action {
                *out.entry(a.name()).or_insert(0) += s.times;
            }
            for &o in &s.omens {
                if let Some(def) = crate::rules::rules().omens.get(o) {
                    *out.entry(def.name.as_str()).or_insert(0) += s.times;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::data;

    fn sim(seed: u64) -> Simulator {
        let b = data().base_by_name("Ruby Ring").unwrap();
        Simulator::new(CraftItem::new(b, 80, &mut Rng::new(seed)), seed)
    }

    fn a(id: &str) -> Action {
        Action::currency_id(id).unwrap()
    }

    #[test]
    fn undo_redo_and_branch() {
        let mut s = sim(1);
        let start = s.current().clone();
        s.apply(a("transmute"), &[]).unwrap();
        s.apply(a("aug"), &[]).unwrap();
        let two = s.current().clone();
        assert!(s.undo());
        assert!(s.can_redo());
        assert!(s.redo());
        assert_eq!(s.current(), &two);
        s.undo();
        s.undo();
        assert_eq!(s.current(), &start);
        assert!(!s.undo());
        // A new action drops the redo tail.
        s.apply(a("alch"), &[]).unwrap();
        assert!(!s.can_redo());
        assert_eq!(s.steps().len(), 2);
        assert_eq!(s.spent().get("Orb of Alchemy"), Some(&1));
        assert_eq!(s.spent().get("Orb of Transmutation"), None);
    }

    #[test]
    fn failed_action_changes_nothing() {
        let mut s = sim(2);
        assert!(s.apply(a("exalt"), &[]).is_err());
        assert_eq!(s.steps().len(), 1);
        assert!(!s.can_undo());
    }

    #[test]
    fn same_seed_same_session() {
        let run = |seed| {
            let mut s = sim(seed);
            for id in ["transmute", "aug", "regal", "exalt", "exalt", "chaos"] {
                let _ = s.apply(a(id), &[]);
            }
            s.undo();
            let _ = s.apply(a("exalt"), &[]);
            s.current().clone()
        };
        assert_eq!(run(77), run(77));
        assert_ne!(run(77), run(78));
    }

    #[test]
    fn reset_and_spent_counts() {
        let mut s = sim(3);
        s.apply(a("transmute"), &[]).unwrap();
        s.apply(a("regal"), &[]).unwrap();
        s.apply(a("exalt"), &[]).unwrap();
        s.apply(a("exalt"), &[]).unwrap();
        assert_eq!(s.spent().get("Exalted Orb"), Some(&2));
        s.reset();
        assert!(s.spent().is_empty());
        assert!(s.can_redo());
    }
}
