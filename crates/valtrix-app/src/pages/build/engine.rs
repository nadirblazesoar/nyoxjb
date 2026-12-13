// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Every skill's damage from the embedded Path of Building engine
//! ([`crate::engine::EngineService`]) merged into the shown [`Character`].
//!
//! Path of Building's export only has numbers for the selected main skill; the engine
//! runs Path of Building's own calculation for each skill group, with the build's
//! configuration (and the app's option changes), once per weapon set.

use std::collections::HashMap;
use std::sync::Arc;

use valtrix_build::damage::Element;
use valtrix_build::{Character, EngineCalc, SkillFacts};
use valtrix_pobcalc::GroupCalc;

use crate::engine::{EngineService, Poll};

/// What the engine has for a build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Status {
    /// Not a Path of Building build.
    None,
    Running,
    Done,
    Failed,
}

pub(super) struct DamageEngine {
    pub(super) svc: Arc<EngineService>,
    /// Merged characters: (groups answer, weapon set) → (address of the source character, result).
    merged: HashMap<(usize, u8), (usize, Arc<Character>)>,
}

impl DamageEngine {
    pub(super) fn new(svc: Arc<EngineService>) -> Self {
        Self {
            svc,
            merged: HashMap::new(),
        }
    }

    /// The character with the engine's numbers for `weapon_set` once they are there
    /// (else `None`: show `ch` as it is). Asks the engine the first time.
    pub(super) fn merged(&mut self, ch: &Character, weapon_set: u8) -> (Option<Arc<Character>>, Status) {
        let Some(xml) = ch.pob_xml.clone() else {
            return (None, Status::None);
        };
        match self.svc.groups(&xml) {
            Poll::Ready(groups) => {
                let addr = ch as *const Character as usize;
                let key = (Arc::as_ptr(&groups) as usize, weapon_set);
                if let Some((a, m)) = self.merged.get(&key)
                    && *a == addr
                {
                    return (Some(m.clone()), Status::Done);
                }
                if self.merged.len() > 16 {
                    self.merged.clear();
                }
                let m = Arc::new(merge(ch, &groups, weapon_set));
                self.merged.insert(key, (addr, m.clone()));
                (Some(m), Status::Done)
            }
            Poll::Failed(_) => (None, Status::Failed),
            Poll::Waiting => (None, Status::Running),
        }
    }
}

/// `new` against `old` in percent (`None` when `old` is about zero).
pub(super) fn pct_change(new: f64, old: f64) -> Option<f64> {
    (old.abs() > 1e-6).then(|| (new / old - 1.0) * 100.0)
}

/// `+14.2%` / `−3.0%` (one decimal under 10, none above).
pub(super) fn signed_pct(v: f64) -> String {
    let body = if v.abs() >= 10.0 {
        format!("{:+.0}%", v)
    } else {
        format!("{:+.1}%", v)
    };
    body.replace('-', "−")
}

/// Green for a gain, red for a loss, faint for (about) nothing.
pub(super) fn gain_color(v: f64) -> egui::Color32 {
    if v > 0.05 {
        crate::theme::OK
    } else if v < -0.05 {
        crate::theme::DANGER
    } else {
        crate::theme::skin().text_faint
    }
}

/// Path of Building's damage type order (`valtrix_pobcalc::DAMAGE_TYPES`).
const TYPES: [Element; 5] = [
    Element::Physical,
    Element::Lightning,
    Element::Cold,
    Element::Fire,
    Element::Chaos,
];

/// `ch` with each skill group's engine numbers for `weapon_set` (a group used only
/// with the other set keeps that set's numbers).
fn merge(ch: &Character, groups: &[GroupCalc], weapon_set: u8) -> Character {
    let mut out = ch.clone();
    for g in &mut out.skills {
        let rows = || groups.iter().filter(|c| c.index == g.pob_index && c.error.is_none());
        let Some(c) = rows().find(|c| c.weapon_set == weapon_set).or_else(|| rows().next()) else {
            continue;
        };
        let mut split: Vec<(Element, f64)> = TYPES
            .iter()
            .zip(c.hit)
            .filter(|(_, v)| v.is_finite() && *v > 0.0)
            .map(|(e, v)| (*e, v))
            .collect();
        split.sort_by(|a, b| b.1.total_cmp(&a.1));
        g.engine = Some(EngineCalc {
            hit: c.hit_dps,
            combined: c.combined_dps,
            dot: c.dot_dps,
            ignite: c.ignite_dps,
            bleed: c.bleed_dps,
            poison: c.poison_dps,
            minion: c.minion_dps,
            split,
            facts: SkillFacts {
                speed: c.info.speed,
                crit_chance: c.info.crit_chance,
                crit_multi: c.info.crit_multi,
                hit_chance: c.info.hit_chance,
                average: c.info.average,
                mana_cost: c.info.mana_cost,
                life_cost: c.info.life_cost,
                cooldown: c.info.cooldown,
                duration: c.info.duration,
                radius: c.info.radius,
                projectiles: c.info.projectiles,
                ignite: c.info.ignite,
                bleed: c.info.bleed,
                poison: c.info.poison,
                shock: c.info.shock,
                freeze: c.info.freeze,
                electrocute: c.info.electrocute,
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_by_position() {
        let xml = "<PathOfBuilding2><Build level=\"1\"/><Skills><Skill enabled=\"false\">\
                   <Gem nameSpec=\"Fireball\" skillId=\"FireballPlayer\"/></Skill><Skill>\
                   <Gem nameSpec=\"Spark\" skillId=\"SparkPlayer\"/></Skill></Skills></PathOfBuilding2>";
        let ch = valtrix_build::pob::parse_xml(xml).unwrap();
        // The disabled first group is not shown; Spark is the second <Skill>.
        assert_eq!(ch.skills.len(), 1);
        let groups = vec![
            GroupCalc {
                index: 1,
                weapon_set: 1,
                hit_dps: 10.0,
                ..Default::default()
            },
            GroupCalc {
                index: 2,
                weapon_set: 1,
                hit_dps: 100.0,
                combined_dps: 120.0,
                hit: [5.0, 90.0, 0.0, 0.0, 5.0],
                ..Default::default()
            },
        ];
        let m = merge(&ch, &groups, 1);
        let e = m.skills[0].engine.as_ref().unwrap();
        assert_eq!(e.dps(), Some(120.0));
        assert_eq!(e.split[0], (Element::Lightning, 90.0));
        assert_eq!(e.split.len(), 3);
        let shares = e.shares();
        assert!((shares[0].1 - 0.9).abs() < 1e-9);
    }
}
