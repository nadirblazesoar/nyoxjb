// free signals: https://194-242-56-10.sslip.io/m/gh
//! What a step of a comparison gives build A, measured by the embedded Path of Building
//! engine instead of guessed: the target's item put into its slot, a passive taken (with
//! the path to it) or refunded, a support gem added to its skill or taken out.
//!
//! Each step is measured alone, on the build as it is now. Steps the engine has no
//! single question for (a resistance to cap, a gem level, a skill to add) keep the
//! comparison's own priority.

use std::sync::Arc;

use valtrix_build::compare::{Comparison, Priority, Step};
use valtrix_pobcalc::{NodeAction, Stats};

use crate::engine::{EngineService, Poll};

/// Passives measured per comparison: the engine keeps a limited number of answers.
const MAX_NODES: usize = 40;

/// Changes in percent of the build's own numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Gain {
    /// Damage of the main skill (of the step's skill for a support gem).
    pub dps: f64,
    /// Effective hit pool.
    pub ehp: f64,
}

impl Gain {
    fn of(base: &Stats, new: &Stats) -> Self {
        let pct = |new: f64, old: f64| {
            if old.abs() > 1e-6 && new.is_finite() {
                (new / old - 1.0) * 100.0
            } else {
                0.0
            }
        };
        Self {
            dps: pct(new.dps.max(new.full_dps), base.dps.max(base.full_dps)),
            ehp: pct(new.ehp, base.ehp),
        }
    }

    /// Damage and defence together: what the steps are ordered by.
    pub(super) fn score(&self) -> f64 {
        self.dps + self.ehp
    }

    /// The bigger of the two changes and whether it is the damage.
    pub(super) fn lead(&self) -> (f64, bool) {
        if self.dps.abs() >= self.ehp.abs() {
            (self.dps, true)
        } else {
            (self.ehp, false)
        }
    }

    /// A measured step's place among the others.
    pub(super) fn priority(&self) -> Priority {
        match self.score() {
            s if s >= 10.0 => Priority::High,
            s if s >= 3.0 => Priority::Medium,
            _ => Priority::Low,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum StepGain {
    /// Not a step the engine measures (or it failed): the comparison's priority stays.
    None,
    Waiting,
    Ready(Gain),
}

/// Path of Building's name of a compared gear slot.
fn pob_slot(slot: &str) -> Option<&'static str> {
    Some(match slot {
        "Weapon" => "Weapon 1",
        "Offhand" => "Weapon 2",
        "Weapon2" => "Weapon 1 Swap",
        "Offhand2" => "Weapon 2 Swap",
        "Helm" => "Helmet",
        "BodyArmour" => "Body Armour",
        "Gloves" => "Gloves",
        "Boots" => "Boots",
        "Belt" => "Belt",
        "Amulet" => "Amulet",
        "Ring" => "Ring 1",
        "Ring2" => "Ring 2",
        _ => return None,
    })
}

fn poll<T>(p: Poll<T>, gain: impl FnOnce(T) -> Option<Gain>) -> StepGain {
    match p {
        Poll::Waiting => StepGain::Waiting,
        Poll::Failed(_) => StepGain::None,
        Poll::Ready(t) => gain(t).map_or(StepGain::None, StepGain::Ready),
    }
}

/// The target's item of `slot` in build A's slot.
fn item(svc: &EngineService, xml: &Arc<str>, cmp: &Comparison, slot: &str) -> StepGain {
    let target = cmp.gear.iter().find(|g| g.slot == slot).and_then(|g| g.target.as_ref());
    let (Some(target), Some(pob)) = (target, pob_slot(slot)) else {
        return StepGain::None;
    };
    let text = valtrix_build::game_text::game_text(target);
    poll(svc.item(xml, &text), |a| {
        let s = a.slots.iter().find(|s| s.slot == pob)?;
        Some(Gain::of(&a.base, &s.stats))
    })
}

/// A support gem added to (or taken out of) the skill's group, on that skill's damage.
fn support(svc: &EngineService, xml: &Arc<str>, skill: &str, support: &str, add: bool) -> StepGain {
    let index = match svc.groups(xml) {
        Poll::Waiting => return StepGain::Waiting,
        Poll::Failed(_) => return StepGain::None,
        Poll::Ready(groups) => groups
            .iter()
            .find(|g| g.skill == skill || g.label == skill)
            .map(|g| g.index),
    };
    let Some(index) = index else {
        return StepGain::None;
    };
    poll(svc.supports(xml, index), |rank| {
        let list = if add { &rank.candidates } else { &rank.current };
        let g = list.iter().find(|g| g.name == support)?;
        // The group's own damage: the answer has no defences and no other skill.
        let base = rank.base.dps;
        (base > 0.0 && g.stats.dps.is_finite()).then(|| Gain {
            dps: (g.stats.dps / base - 1.0) * 100.0,
            ehp: 0.0,
        })
    })
}

/// What every step of `cmp` gives the build `xml` (build A), in the steps' order.
pub(super) fn all(svc: &EngineService, xml: &Arc<str>, cmp: &Comparison) -> Vec<StepGain> {
    let mut nodes = 0;
    cmp.steps
        .iter()
        .map(|st| match &st.step {
            Step::Unique { slot, .. } | Step::Gear { slot, .. } => item(svc, xml, cmp, slot),
            Step::Keystone { node, take } | Step::Notable { node, take, .. } => {
                nodes += 1;
                if nodes > MAX_NODES {
                    return StepGain::None;
                }
                let action = [NodeAction {
                    id: *node,
                    alloc: *take,
                }];
                poll(svc.tree_whatif(xml, &action), |w| Some(Gain::of(&w.base, &w.stats)))
            }
            Step::AddSupport {
                skill, support: gem, ..
            } => support(svc, xml, skill, gem, true),
            Step::RemoveSupport { skill, support: gem } => support(svc, xml, skill, gem, false),
            _ => StepGain::None,
        })
        .collect()
}

/// A step's priority: the measured one when there is one.
pub(super) fn priority(own: Priority, gain: StepGain) -> Priority {
    match gain {
        StepGain::Ready(g) => g.priority(),
        _ => own,
    }
}

/// The steps' order once every measured one is in: by priority, the steps without a
/// number first (they are things to fix, like a resistance), then by what a step gives.
/// `None` while the engine is still working: the list must not be shuffled while read.
pub(super) fn order(cmp: &Comparison, gains: &[StepGain]) -> Option<Vec<usize>> {
    if gains.contains(&StepGain::Waiting) || !gains.iter().any(|g| matches!(g, StepGain::Ready(_))) {
        return None;
    }
    let mut order: Vec<usize> = (0..cmp.steps.len()).collect();
    let score = |i: usize| match gains[i] {
        StepGain::Ready(g) => g.score(),
        _ => f64::INFINITY,
    };
    order.sort_by(|&a, &b| {
        let pa = priority(cmp.steps[a].priority, gains[a]);
        let pb = priority(cmp.steps[b].priority, gains[b]);
        pb.cmp(&pa).then(score(b).total_cmp(&score(a)))
    });
    Some(order)
}

/// "+18% DPS", "−4.2% EHP", "+11% DPS · +11% EHP" (the smaller part from 1%), "≈ 0".
pub(super) fn label(g: &Gain, ehp_word: &str) -> String {
    let (v, dps) = g.lead();
    if v.abs() < 0.5 {
        return "≈ 0".to_owned();
    }
    let part = |v: f64, dps: bool| format!("{} {}", percent(v), if dps { "DPS" } else { ehp_word });
    let other = if dps { g.ehp } else { g.dps };
    if other.abs() >= 1.0 {
        format!("{} · {}", part(g.dps, true), part(g.ehp, false))
    } else {
        part(v, dps)
    }
}

/// "+18%", "−4.2%" (one decimal below ten).
pub(super) fn percent(v: f64) -> String {
    let sign = if v < 0.0 { "−" } else { "+" };
    if v.abs() < 10.0 {
        format!("{sign}{:.1}%", v.abs())
    } else {
        format!("{sign}{:.0}%", v.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gain_is_named_by_its_bigger_part_and_ranked_by_both() {
        let g = Gain { dps: 18.2, ehp: -2.0 };
        assert_eq!(label(&g, "EHP"), "+18% DPS · −2.0% EHP");
        assert_eq!(label(&Gain { dps: 18.2, ehp: 0.4 }, "EHP"), "+18% DPS");
        assert_eq!(g.priority(), Priority::High);
        let g = Gain { dps: 0.0, ehp: -4.25 };
        assert_eq!(label(&g, "EHP"), "−4.2% EHP");
        assert_eq!(g.priority(), Priority::Low);
        assert_eq!(label(&Gain { dps: 0.2, ehp: 0.1 }, "EHP"), "≈ 0");
        assert_eq!(pob_slot("Ring2"), Some("Ring 2"));
    }
}
