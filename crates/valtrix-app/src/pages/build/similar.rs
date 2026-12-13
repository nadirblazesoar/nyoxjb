// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! "Find similar" popup of a build's item: what to search by (base, class, weapon group),
//! the item's numbers (DPS, defences) and its mods as editable minimums, then one button
//! that opens the official trade site with those filters.
//!
//! Only a link is built; nothing is requested by the app. The starting filters are the
//! price checker's choice for the item ([`super::trade`]).

use egui::{DragValue, Label, Modal, ScrollArea};
use valtrix_build::Item;
use valtrix_craft::ItemStats;
use valtrix_poe_data::trade_data::{self, Lang};
use valtrix_poe_data::{ItemData, ModKind, Rarity, parse_item};
use valtrix_pricecheck::filters::{FilterDefaults, SearchFilters, StatFilter};
use valtrix_pricecheck::trade_url::{self, Scope};

use super::strings::Bt;
use super::trade::{TradeCtx, launch};
use super::*;
use crate::card::format::{mod_text, value};
use crate::i18n::data_lang;
use crate::icons::Icons;

const WIDTH: f32 = 470.0;
const MIN_W: f32 = 62.0;

/// A number of the whole item the trade site can filter by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PropKind {
    Dps,
    Physical,
    Elemental,
    Chaos,
    Aps,
    Crit,
    Armour,
    Evasion,
    EnergyShield,
}

impl PropKind {
    /// Trade filter id (`equipment_filters`); the site has none for chaos DPS.
    fn id(self) -> Option<&'static str> {
        Some(match self {
            Self::Dps => "dps",
            Self::Physical => "pdps",
            Self::Elemental => "edps",
            Self::Chaos => return None,
            Self::Aps => "aps",
            Self::Crit => "crit",
            Self::Armour => "ar",
            Self::Evasion => "ev",
            Self::EnergyShield => "es",
        })
    }

    fn label(self, t: &Tr) -> &'static str {
        match self {
            Self::Dps => t.item_dps,
            Self::Physical => t.item_phys,
            Self::Elemental => t.item_elem,
            Self::Chaos => t.item_chaos,
            Self::Aps => t.item_aps,
            Self::Crit => t.item_crit,
            Self::Armour => t.item_armour,
            Self::Evasion => t.item_evasion,
            Self::EnergyShield => t.item_es,
        }
    }
}

#[derive(Debug, Clone)]
struct Prop {
    kind: PropKind,
    value: f64,
    min: f64,
    on: bool,
}

/// Whether a mod belongs to a list of the popup.
type OfGroup = fn(ModKind) -> bool;

/// What the search is limited to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    /// The exact base (uniques: the name too).
    Base,
    /// A trade category: the item's class, or a group it belongs to.
    Category(&'static str),
}

/// The open popup.
pub(super) struct Similar {
    item: Item,
    parsed: ItemData,
    filters: SearchFilters,
    props: Vec<Prop>,
    by: By,
    options: Vec<By>,
    /// Minimums as a share of the item's own values (the slider).
    share: f64,
    league: String,
    league_name: String,
    /// The weighted search for an upgrade (Path of Building builds, equipment slots).
    upgrade: Option<super::upgrade::Upgrade>,
}

impl Similar {
    /// `None` when the item's text cannot be read.
    pub(super) fn new(item: &Item, ctx: &TradeCtx) -> Option<Self> {
        let mut out = Self::build(item, &ctx.league, &ctx.league_name, &ctx.defaults)?;
        out.upgrade = ctx
            .xml
            .as_ref()
            .and_then(|xml| super::upgrade::Upgrade::new(item, xml, &ctx.league, ctx.defaults.max_age_days));
        Some(out)
    }

    fn build(item: &Item, league: &str, league_name: &str, defaults: &FilterDefaults) -> Option<Self> {
        let parsed = parse_item(&valtrix_build::game_text::game_text(item)).ok()?.item;
        let mut filters = SearchFilters::from_item(&parsed, defaults);
        // A similar item may be corrupted or not.
        filters.corrupted = None;
        filters.single_mod = None;
        let category = parsed.item_class.as_deref().and_then(trade_data::category_for_class);
        let unique = parsed.rarity == Some(Rarity::Unique);

        // The aim is this very item: every line the trade site can search is on, and so
        // is every number of the item. What is too much is unticked by hand.
        for s in &mut filters.stats {
            s.enabled = searchable(s, category);
        }
        let mut props = properties(item, &parsed, category);
        for p in &mut props {
            p.on = p.kind.id().is_some();
        }

        let mut options = Vec::new();
        if parsed.base_type.is_some() {
            options.push(By::Base);
        }
        if !unique && let Some(c) = category {
            options.push(By::Category(c));
            if let Some(g) = weapon_group(c) {
                options.push(By::Category(g));
                options.push(By::Category("weapon"));
            }
        }
        // The same base as in the build; the class and the wider groups are a click away.
        let by = match category {
            Some(c) if parsed.base_type.is_none() => By::Category(c),
            _ => By::Base,
        };
        let mut out = Self {
            item: item.clone(),
            parsed,
            filters,
            props,
            by,
            options,
            share: defaults.damage_defence_pct.clamp(0.5, 1.0),
            league: league.to_owned(),
            league_name: league_name.to_owned(),
            upgrade: None,
        };
        out.apply_share();
        Some(out)
    }

    fn apply_share(&mut self) {
        self.filters.apply_roll_multiplier(self.share);
        for p in &mut self.props {
            p.min = round_min(p.value * self.share);
        }
    }

    /// The trade search with the popup's filters.
    ///
    /// Always the English site: Path of Building items are in English, and only the
    /// English site takes English names.
    pub(super) fn url(&self) -> String {
        let mut f = self.filters.clone();
        f.use_base_type = self.by == By::Base;
        let scope = Scope {
            category: match self.by {
                By::Category(c) => Some(c),
                By::Base => None,
            },
            equipment: self
                .props
                .iter()
                .filter(|p| p.on)
                .filter_map(|p| Some((p.kind.id()?, p.min)))
                .collect(),
        };
        trade_url::build_scoped(&f, &self.parsed, Lang::En, &self.league, &scope).url
    }

    /// Opens the search in the browser.
    pub(super) fn open(&self) {
        tracing::info!("opening trade search for {:?}", self.item.title());
        if let Err(e) = launch(&self.url()) {
            tracing::warn!("opening trade search failed: {e}");
        }
    }

    /// Draws the popup; false once it is closed.
    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        t: &Tr,
        s: &Bt,
        lang: Language,
        icons: &Icons,
        svc: &crate::engine::EngineService,
    ) -> bool {
        let color = gear::rarity(self.item.rarity);
        let mut close = false;
        let modal = Modal::new(egui::Id::unique("find-similar"))
            .backdrop_color(Color32::from_black_alpha(150))
            .frame(
                Frame::new()
                    .fill(skin().bg1)
                    .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
                    .corner_radius(CornerRadius::same(R_LG))
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                ui.set_width(WIDTH.min(ui.ctx().content_rect().width() - 60.0));
                ui.spacing_mut().item_spacing.y = 6.0;
                close |= self.header(ui, t, s, icons, color);
                if self.options.len() > 1 {
                    caption(ui, s.sim_by);
                    self.scope_chips(ui, lang);
                    ui.add_space(4.0);
                }
                let max_h =
                    (ui.ctx().content_rect().height() - if self.upgrade.is_some() { 430.0 } else { 330.0 }).max(140.0);
                ScrollArea::vertical()
                    .max_height(max_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| self.rows(ui, t, s, lang));
                ui.add_space(4.0);
                self.footer(ui, s);
                if let Some(u) = &mut self.upgrade {
                    u.show(ui, s, svc);
                }
            });
        !(close || modal.should_close())
    }

    /// Picture, name and base; true when the cross was clicked.
    fn header(&self, ui: &mut Ui, t: &Tr, s: &Bt, icons: &Icons, color: Color32) -> bool {
        let mut close = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (r, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
            ui.painter().rect(
                r,
                CornerRadius::same(R_MD),
                lerp_color(skin().bg0, color, 0.06),
                Stroke::new(1.0, color.gamma_multiply(0.45)),
                StrokeKind::Inside,
            );
            if let Some(tex) = icons.first(ui.ctx(), &gear::item_keys(&self.item)) {
                let size = ui.ctx().tex_manager().read().meta(tex).map(|m| m.resolution);
                ui.painter().image(
                    tex,
                    doll::fit_rect(r.shrink(4.0), size),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            let w = ui.available_width() - 38.0;
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 1.0;
                caption(ui, s.sim_title);
                let name = crate::game_text::item_line(self.item.title());
                let name = truncated(ui, &name, semibold(16.0), color, w);
                ui.label(egui::WidgetText::Galley(name));
                if let Some(sub) = self.item.subtitle() {
                    ui.label(
                        RichText::new(crate::game_text::name(sub))
                            .size(12.0)
                            .color(color.gamma_multiply(0.8)),
                    );
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                close = icon_button(ui, Icon::Close, false)
                    .on_hover_text(t.close_tooltip)
                    .clicked();
            });
        });
        ui.add_space(4.0);
        close
    }

    fn scope_chips(&mut self, ui: &mut Ui, lang: Language) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for by in self.options.clone() {
                let text = match by {
                    By::Base => crate::game_text::name(self.parsed.base_type.as_deref().unwrap_or_default()).to_owned(),
                    By::Category(c) => trade_data::category_label(c, data_lang(lang)).unwrap_or(c).to_owned(),
                };
                if choice(ui, &text, self.by == by) {
                    self.by = by;
                }
            }
        });
    }

    fn rows(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, lang: Language) {
        ui.spacing_mut().item_spacing.y = 4.0;
        if !self.props.is_empty() {
            caption(ui, s.sim_props);
            for (i, p) in self.props.iter_mut().enumerate() {
                let text = format!("{}: {}", p.kind.label(t), value(p.value));
                ui.push_id(("prop", i), |ui| {
                    let mut min = Some(p.min);
                    row(
                        ui,
                        &mut p.on,
                        &text,
                        skin().text,
                        &mut min,
                        p.kind.id().is_some(),
                        s.sim_no_stat,
                    );
                    p.min = min.unwrap_or(p.min);
                });
            }
            ui.add_space(6.0);
        }
        let data = data_lang(lang);
        let category = self
            .parsed
            .item_class
            .as_deref()
            .and_then(trade_data::category_for_class);
        let groups: [(&str, OfGroup); 3] = [
            (t.group_implicit, |k| k == ModKind::Implicit),
            (t.group_other, |k| {
                !matches!(k, ModKind::Implicit | ModKind::Rune | ModKind::Enchant)
            }),
            (t.group_runes, |k| matches!(k, ModKind::Rune | ModKind::Enchant)),
        ];
        for (title, of) in groups {
            if !self.filters.stats.iter().any(|f| of(f.kind)) {
                continue;
            }
            caption(ui, title);
            for (i, f) in self.filters.stats.iter_mut().enumerate().filter(|(_, f)| of(f.kind)) {
                let color = if f.fractured {
                    MOD_FRACTURED
                } else if f.desecrated {
                    MOD_DESECRATED
                } else {
                    match f.kind {
                        ModKind::Implicit => MOD_IMPLICIT,
                        ModKind::Enchant | ModKind::Rune => MOD_ENCHANT,
                        ModKind::Crafted => MOD_CRAFTED,
                        _ => MOD_EXPLICIT,
                    }
                };
                let text = mod_text(&f.template, &f.text, data);
                let known = searchable(f, category);
                ui.push_id(("stat", i), |ui| {
                    row(ui, &mut f.enabled, &text, color, &mut f.min, known, s.sim_no_stat);
                });
            }
            ui.add_space(6.0);
        }
    }

    fn footer(&mut self, ui: &mut Ui, s: &Bt) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(s.sim_min).size(12.5).color(skin().text_dim));
            ui.spacing_mut().slider_width = 130.0;
            let slider = egui::Slider::new(&mut self.share, 0.5..=1.0)
                .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
                .custom_parser(|t| t.trim().trim_end_matches('%').parse::<f64>().ok().map(|v| v / 100.0))
                .step_by(0.05);
            if ui.add(slider).on_hover_text(s.sim_min_tip).changed() {
                self.apply_share();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_text_button(ui, Icon::External, s.sim_search, true).clicked() {
                    self.open();
                }
            });
        });
        ui.label(
            RichText::new(fmt1(s.trade_league_fmt, &self.league_name))
                .size(11.0)
                .color(skin().text_faint),
        );
    }
}

/// One filter: checkbox, text and the minimum. `known`: the trade site can search it.
fn row(ui: &mut Ui, on: &mut bool, text: &str, color: Color32, min: &mut Option<f64>, known: bool, no_stat: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.set_min_height(28.0);
        ui.add_enabled_ui(known, |ui| ui.checkbox(on, ""));
        let w = (ui.available_width() - MIN_W - 12.0).max(80.0);
        let shown = if *on { color } else { color.gamma_multiply(0.55) };
        let resp = ui
            .allocate_ui(vec2(w, 20.0), |ui| {
                ui.set_min_width(w);
                ui.add(
                    Label::new(RichText::new(text).size(12.5).color(shown))
                        .wrap()
                        .selectable(false)
                        .sense(if known { Sense::click() } else { Sense::hover() }),
                )
            })
            .inner;
        if !known {
            resp.on_hover_text(no_stat);
            return;
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *on = !*on;
        }
        if let Some(v) = min.as_mut() {
            let speed = (v.abs() * 0.01).max(0.05);
            let drag = DragValue::new(v)
                .speed(speed)
                .max_decimals(2)
                .prefix("≥ ")
                .custom_formatter(|n, _| value(n))
                .update_while_editing(false);
            if ui.add_sized(vec2(MIN_W, 20.0), drag).changed() {
                // Editing a minimum means it is wanted.
                *on = true;
            }
        }
    });
}

/// A selectable chip; true when it was picked.
fn choice(ui: &mut Ui, text: &str, selected: bool) -> bool {
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(12.0), skin().text);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 25.0), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let (fill, stroke, fg) = if selected {
        (accent().gamma_multiply(0.18), accent().gamma_multiply(0.6), accent_hi())
    } else {
        (
            lerp_color(skin().bg2, skin().bg4, h),
            skin().border_soft,
            lerp_color(skin().text_dim, skin().text, h),
        )
    };
    let p = ui.painter();
    p.rect(
        r,
        CornerRadius::same(R_SM),
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    p.text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The trade site knows this stat for the item's category.
fn searchable(s: &StatFilter, category: Option<&str>) -> bool {
    trade_data::trade_stat(&s.template, s.kind, trade_data::has_local_stats(category)).is_some()
}

/// The trade site's group a weapon category belongs to.
fn weapon_group(category: &str) -> Option<&'static str> {
    Some(match category.strip_prefix("weapon.")? {
        "claw" | "dagger" | "onesword" | "oneaxe" | "onemace" | "spear" | "flail" => "weapon.onemelee",
        "twosword" | "twoaxe" | "twomace" | "warstaff" | "talisman" => "weapon.twomelee",
        "bow" | "crossbow" => "weapon.ranged",
        "wand" | "sceptre" | "staff" => "weapon.caster",
        _ => return None,
    })
}

/// The item's numbers: DPS, attack speed and crit of a weapon (from its base, quality and
/// local mods, the way the game and Path of Building compute them), defences of armour
/// (as Path of Building wrote them). The DPS / the defences start enabled.
fn properties(item: &Item, parsed: &ItemData, category: Option<&str>) -> Vec<Prop> {
    let prop = |kind: PropKind, value: f64, on: bool| Prop {
        kind,
        value,
        min: value,
        on,
    };
    let line = |names: &[&str]| {
        item.properties.iter().find_map(|p| {
            let (k, v) = p.split_once(": ")?;
            names
                .contains(&k)
                .then(|| v.trim_matches(|c: char| !c.is_ascii_digit()).parse::<f64>().ok())?
        })
    };
    match category {
        Some(c) if c.starts_with("weapon.") => {
            let craft = valtrix_craft::data::data();
            let Some(base) = parsed
                .base_type
                .as_deref()
                .and_then(|n| craft.base_by_name(n))
                .map(|i| &craft.bases[i].props)
            else {
                return Vec::new();
            };
            let stats = ItemStats::new(
                base,
                line(&["Quality"]).unwrap_or(0.0),
                parsed.mods.iter().flat_map(|m| &m.lines).map(|l| l.text.as_str()),
            );
            if stats.aps <= 0.0 {
                return Vec::new();
            }
            let (physical, elemental, chaos) = (stats.physical_dps(), stats.elemental_dps(), stats.chaos_dps());
            let (aps, crit) = (stats.aps, stats.crit);
            let mut out = vec![prop(PropKind::Dps, physical + elemental + chaos, true)];
            for (kind, v) in [
                (PropKind::Physical, physical),
                (PropKind::Elemental, elemental),
                (PropKind::Chaos, chaos),
                (PropKind::Aps, aps),
                (PropKind::Crit, crit),
            ] {
                if v > 0.0 {
                    out.push(prop(kind, v, false));
                }
            }
            out
        }
        Some(c) if c.starts_with("armour.") => [
            (PropKind::Armour, line(&["Armour"])),
            (PropKind::Evasion, line(&["Evasion", "Evasion Rating"])),
            (PropKind::EnergyShield, line(&["Energy Shield"])),
        ]
        .into_iter()
        .filter_map(|(kind, v)| v.filter(|v| *v > 0.0).map(|v| prop(kind, v, true)))
        .collect(),
        _ => Vec::new(),
    }
}

/// Whole numbers from 10 up, two decimals below (attack speed).
fn round_min(v: f64) -> f64 {
    if v >= 10.0 {
        v.floor()
    } else {
        (v * 100.0).floor() / 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use valtrix_build::{ModKind as K, Rarity as R};

    fn item(slot: &str, rarity: R, name: &str, base: &str, mods: &[(K, &str)]) -> Item {
        Item {
            slot: slot.into(),
            name: name.into(),
            type_line: base.into(),
            base_type: if name.is_empty() { String::new() } else { base.into() },
            rarity,
            icon: None,
            item_level: Some(82),
            level_req: None,
            corrupted: false,
            mods: mods.iter().map(|(k, t)| (*k, (*t).to_owned())).collect(),
            properties: Vec::new(),
            socketed: Vec::new(),
        }
    }

    fn similar(item: &Item) -> Similar {
        Similar::build(item, "Standard", "Standard", &FilterDefaults::default()).unwrap()
    }

    /// The `q=` query of a trade link, decoded.
    fn query(url: &str) -> serde_json::Value {
        let q = url.split_once("?q=").unwrap().1;
        let mut bytes = Vec::new();
        let mut it = q.bytes();
        while let Some(b) = it.next() {
            if b == b'%' {
                let h = [it.next().unwrap(), it.next().unwrap()];
                bytes.push(u8::from_str_radix(std::str::from_utf8(&h).unwrap(), 16).unwrap());
            } else {
                bytes.push(b);
            }
        }
        serde_json::from_slice(&bytes).unwrap()
    }

    #[test]
    fn unique_by_name_and_base() {
        let it = item(
            "Helm",
            R::Unique,
            "Crown of Eyes",
            "Twig Circlet",
            &[(K::Explicit, "+40 to maximum Energy Shield")],
        );
        let url = similar(&it).url();
        assert!(url.starts_with("https://www.pathofexile.com/trade2/search/poe2/Standard?q="));
        let q = query(&url);
        assert_eq!(q["query"]["name"], "Crown of Eyes");
        assert_eq!(q["query"]["type"], "Twig Circlet");
        // Its rolls are searched too.
        assert_eq!(q["query"]["stats"][0]["filters"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn rare_by_its_base_and_every_mod() {
        let it = item(
            "Ring",
            R::Rare,
            "Rune Loop",
            "Sapphire Ring",
            &[
                (K::Implicit, "+25% to Cold Resistance"),
                (K::Explicit, "+92 to maximum Life"),
                (K::Explicit, "+12 to Strength"),
                (K::Explicit, "+40% to Fire Resistance"),
            ],
        );
        let mut s = similar(&it);
        // The item of the build itself: its base and all four lines.
        let q = query(&s.url());
        assert_eq!(q["query"]["type"], "Sapphire Ring");
        assert!(q["query"]["name"].is_null());
        assert!(q["query"]["filters"]["equipment_filters"].is_null());
        let stats = q["query"]["stats"][0]["filters"].as_array().unwrap();
        assert_eq!(stats.len(), 4, "{stats:?}");
        let mins: Vec<f64> = stats.iter().filter_map(|s| s["value"]["min"].as_f64()).collect();
        assert!(
            mins.len() == 4 && mins.iter().all(|m| *m > 0.0 && *m <= 92.0),
            "{mins:?}"
        );
        // Any ring is one click away.
        s.by = By::Category("accessory.ring");
        let q = query(&s.url());
        assert_eq!(
            q["query"]["filters"]["type_filters"]["filters"]["category"]["option"],
            "accessory.ring"
        );
        assert!(q["query"]["type"].is_null());
    }

    #[test]
    fn magic_flask_by_base_from_name() {
        let it = item(
            "Flask",
            R::Magic,
            "",
            "Ultimate Life Flask of the Opulent",
            &[(K::Explicit, "25% increased Rarity of Items found during Effect")],
        );
        let q = query(&similar(&it).url());
        assert_eq!(q["query"]["type"], "Ultimate Life Flask");
    }

    /// Numbers checked against a real dagger's card (762 DPS: 180 physical, 582
    /// elemental, 2.40 attacks per second, 22.65% crit).
    #[test]
    fn weapon_numbers_and_groups() {
        let mut it = item(
            "Weapon",
            R::Rare,
            "Blood Bite",
            "Honed Dagger",
            &[
                (K::Rune, "Adds 1 to 40 Lightning Damage"),
                (K::Explicit, "Adds 18 to 34 Physical Damage"),
                (K::Explicit, "Adds 78 to 129 Fire Damage"),
                (K::Explicit, "Adds 8 to 229 Lightning Damage"),
                (K::Explicit, "26% increased Attack Speed"),
                (K::Explicit, "51% increased Critical Hit Chance"),
            ],
        );
        it.properties.push("Quality: +20%".into());
        let mut s = similar(&it);
        let get = |k| s.props.iter().find(|p| p.kind == k).unwrap().value;
        assert_eq!(get(PropKind::Dps).round(), 762.0);
        assert_eq!(get(PropKind::Physical).round(), 180.0);
        assert_eq!(get(PropKind::Elemental).round(), 582.0);
        assert_eq!(get(PropKind::Aps), 2.4);
        assert_eq!(get(PropKind::Crit), 22.65);

        // Everything is searched: the base, the item's numbers and its lines.
        assert_eq!(s.by, By::Base);
        s.share = 0.8;
        s.apply_share();
        let q = query(&s.url());
        assert_eq!(q["query"]["type"], "Honed Dagger");
        let eq = &q["query"]["filters"]["equipment_filters"]["filters"];
        assert_eq!(eq["dps"]["min"], 609.0);
        for id in ["pdps", "edps", "aps", "crit"] {
            assert!(eq[id]["min"].as_f64().is_some_and(|v| v > 0.0), "{id}: {eq}");
        }
        assert!(!q["query"]["stats"][0]["filters"].as_array().unwrap().is_empty(), "{q}");

        // Wider groups.
        assert_eq!(
            s.options,
            [
                By::Base,
                By::Category("weapon.dagger"),
                By::Category("weapon.onemelee"),
                By::Category("weapon")
            ]
        );
        s.by = By::Category("weapon");
        let q = query(&s.url());
        assert_eq!(
            q["query"]["filters"]["type_filters"]["filters"]["category"]["option"],
            "weapon"
        );
    }

    #[test]
    fn armour_by_its_defence() {
        let mut it = item(
            "BodyArmour",
            R::Rare,
            "Sorrow Shell",
            "Vile Robe",
            &[
                (K::Explicit, "+96 to maximum Energy Shield"),
                (K::Explicit, "84% increased Energy Shield"),
                (K::Explicit, "+120 to maximum Life"),
            ],
        );
        it.properties.push("Energy Shield: 512".into());
        let q = query(&similar(&it).url());
        assert_eq!(
            q["query"]["filters"]["equipment_filters"]["filters"]["es"]["min"],
            460.0
        );
        assert_eq!(q["query"]["type"], "Vile Robe");
        assert_eq!(q["query"]["stats"][0]["filters"].as_array().unwrap().len(), 3);
    }
}
