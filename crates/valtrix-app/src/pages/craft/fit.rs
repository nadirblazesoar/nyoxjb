// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! "What your build wants": every modifier that can roll on the item now, tried on the
//! saved Path of Building build by the embedded engine, at the best tier the item level
//! allows and in the middle of its roll.
//!
//! One question per modifier (the item with it against the item as it is), a few at a
//! time; the answers are kept here, since the engine keeps a limited number of them.

use std::sync::Arc;

use valtrix_craft::CraftItem;
use valtrix_craft::item::RolledMod;
use valtrix_craft::pool::Family;

use crate::engine::{EngineService, Poll};

/// Questions asked at once.
const AT_ONCE: usize = 6;

/// A modifier and what it gives the build, in %.
#[derive(Clone)]
pub(super) struct Row {
    pub family: &'static Family,
    /// The best tier the item level allows.
    pub cap: u32,
    /// Chance (0..1) per use of the natural currency.
    pub share: f64,
    pub dps: f64,
    pub ehp: f64,
}

impl Row {
    pub(super) fn score(&self) -> f64 {
        self.dps + self.ehp
    }
}

struct Candidate {
    family: &'static Family,
    cap: u32,
    share: f64,
    text: String,
}

pub(super) struct Fit {
    /// The item the answers are for.
    pub key: u64,
    base: String,
    todo: Vec<Candidate>,
    pub total: usize,
    pub rows: Vec<Row>,
    pub failed: Option<String>,
}

impl Fit {
    /// `families`: what can be added now, each with its best tier and its chance.
    pub(super) fn new(key: u64, item: &CraftItem, families: &[(&'static Family, u32, f64)]) -> Self {
        let todo: Vec<Candidate> = families
            .iter()
            .filter_map(|&(family, cap, share)| {
                let id = family.at_ilvl(item.ilvl).next()?;
                let mut with = item.clone();
                with.affixes.push(RolledMod::middle(id));
                Some(Candidate {
                    family,
                    cap,
                    share,
                    text: with.copy_text(),
                })
            })
            .collect();
        Self {
            key,
            base: item.copy_text(),
            total: todo.len(),
            todo,
            rows: Vec::new(),
            failed: None,
        }
    }

    pub(super) fn done(&self) -> bool {
        self.todo.is_empty() || self.failed.is_some()
    }

    pub(super) fn asked(&self) -> usize {
        self.total - self.todo.len()
    }

    /// Takes the answers that are in and asks the next questions. Call every frame
    /// until [`Self::done`].
    pub(super) fn step(&mut self, engine: &EngineService, xml: &Arc<str>) {
        if self.done() {
            return;
        }
        let base = match engine.item(xml, &self.base) {
            Poll::Waiting => return,
            Poll::Failed(e) => {
                self.failed = Some(e);
                return;
            }
            Poll::Ready(b) => b,
        };
        let mut i = 0;
        let mut asked = 0;
        while i < self.todo.len() && asked < AT_ONCE {
            asked += 1;
            match engine.item(xml, &self.todo[i].text) {
                Poll::Waiting => i += 1,
                Poll::Failed(_) => {
                    self.todo.remove(i);
                }
                Poll::Ready(with) => {
                    let c = self.todo.remove(i);
                    if let Some((dps, ehp)) = super::mod_on_build(&with, &base) {
                        self.rows.push(Row {
                            family: c.family,
                            cap: c.cap,
                            share: c.share,
                            dps,
                            ehp,
                        });
                    }
                }
            }
        }
        if self.todo.is_empty() {
            self.rows.sort_by(|a, b| b.score().total_cmp(&a.score()));
        }
    }
}
