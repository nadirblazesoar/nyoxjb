// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! "Upgrade for the build": a weighted trade search for a slot, like Path of Building's
//! "Find best item". The embedded engine puts every modifier the item category can roll
//! on an empty item of the same base and measures what it adds to the build; the
//! weights go into one link to the trade site's weighted-sum search.
//!
//! Only a link is built; nothing is requested by the app.

use std::sync::Arc;

use valtrix_build::Item;
use valtrix_pobcalc::TradeWeights;
use valtrix_pricecheck::trade_url;

use super::strings::Bt;
use super::trade::launch;
use super::*;
use crate::engine::{EngineService, Poll};

/// What the weights are measured by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Both,
    Damage,
    Defence,
}

impl Mode {
    fn key(self) -> &'static str {
        match self {
            Self::Both => "both",
            Self::Damage => "damage",
            Self::Defence => "defence",
        }
    }
}

pub(super) struct Upgrade {
    xml: Arc<str>,
    /// Path of Building's slot name.
    slot: &'static str,
    mode: Mode,
    /// The search opens as soon as the weights are there.
    pending: bool,
    error: Option<String>,
    league: String,
    max_age_days: u32,
}

/// The game's inventory id → Path of Building's slot (the slots a weighted search
/// covers; jewels, flasks and charms have none).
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
        "Ring3" => "Ring 3",
        _ => return None,
    })
}

/// The link for the engine's weights.
pub(super) fn weighted_url(w: &TradeWeights, league: &str, max_age_days: u32) -> Option<String> {
    let weights: Vec<(String, f64)> = w.weights.iter().map(|m| (m.id.clone(), m.weight)).collect();
    (!weights.is_empty() && !w.category.is_empty())
        .then(|| trade_url::build_weighted(league, &w.category, w.min, &weights, max_age_days))
}

impl Upgrade {
    /// `None` for an item in a slot without a weighted search.
    pub(super) fn new(item: &Item, xml: &Arc<str>, league: &str, max_age_days: u32) -> Option<Self> {
        Some(Self {
            xml: xml.clone(),
            slot: pob_slot(&item.slot)?,
            mode: Mode::Both,
            pending: false,
            error: None,
            league: league.to_owned(),
            max_age_days,
        })
    }

    pub(super) fn show(&mut self, ui: &mut Ui, s: &Bt, svc: &EngineService) {
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(2.0);
        caption(ui, s.upg_title);
        ui.label(RichText::new(s.upg_hint).size(12.0).color(skin().text_faint));
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let before = self.mode;
            segmented(
                ui,
                &mut self.mode,
                &[
                    (Mode::Both, s.upg_both),
                    (Mode::Damage, s.upg_damage),
                    (Mode::Defence, s.upg_defence),
                ],
            );
            if before != self.mode {
                self.error = None;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let resp = ui.add_enabled_ui(!self.pending, |ui| {
                    icon_text_button(ui, Icon::External, s.upg_search, false)
                });
                if resp.inner.clicked() {
                    self.pending = true;
                    self.error = None;
                }
                if self.pending {
                    ui.add(egui::Spinner::new().size(13.0).color(accent()));
                    ui.label(RichText::new(s.upg_running).size(12.0).color(skin().text_faint));
                }
            });
        });
        if self.pending {
            match svc.weights(&self.xml, self.slot, self.mode.key()) {
                Poll::Waiting => {}
                Poll::Failed(e) => {
                    self.pending = false;
                    self.error = Some(fmt1(s.engine_failed_fmt, e));
                }
                Poll::Ready(w) => {
                    self.pending = false;
                    match weighted_url(&w, &self.league, self.max_age_days) {
                        Some(url) => {
                            tracing::info!(
                                "opening weighted trade search for {} ({} modifiers)",
                                self.slot,
                                w.weights.len()
                            );
                            if let Err(e) = launch(&url) {
                                tracing::warn!("opening trade search failed: {e}");
                            }
                        }
                        None => self.error = Some(s.upg_nothing.to_owned()),
                    }
                }
            }
        }
        if let Some(e) = &self.error {
            ui.label(RichText::new(e).size(12.0).color(WARN));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use valtrix_pobcalc::ModWeight;

    #[test]
    fn weighted_link() {
        let mut w = TradeWeights {
            category: "accessory.ring".into(),
            min: 12.3456,
            weights: (0..40)
                .map(|i| ModWeight {
                    id: format!("explicit.stat_{i}"),
                    text: String::new(),
                    weight: 1.0 + f64::from(i),
                    gain: 1.0,
                })
                .collect(),
        };
        let url = weighted_url(&w, "Standard", 14).unwrap();
        assert!(url.starts_with("https://www.pathofexile.com/trade2/search/poe2/Standard?q="));
        let q = url.split_once("?q=").unwrap().1;
        let mut bytes = Vec::new();
        let mut it = q.bytes();
        while let Some(b) = it.next() {
            if b == b'%' {
                let hex = [it.next().unwrap(), it.next().unwrap()];
                bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).unwrap(), 16).unwrap());
            } else {
                bytes.push(b);
            }
        }
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let group = &v["query"]["stats"][0];
        assert_eq!(group["type"], "weight");
        assert_eq!(group["value"]["min"], 12.346);
        assert_eq!(group["filters"].as_array().unwrap().len(), trade_url::MAX_WEIGHTS);
        assert_eq!(group["filters"][0]["id"], "explicit.stat_0");
        assert_eq!(
            v["query"]["filters"]["type_filters"]["filters"]["category"]["option"],
            "accessory.ring"
        );
        assert_eq!(v["sort"]["statgroup.0"], "desc");
        assert_eq!(pob_slot("Ring2"), Some("Ring 2"));
        assert_eq!(pob_slot("Flask"), None);
        w.weights.clear();
        assert!(weighted_url(&w, "Standard", 14).is_none());
    }
}
