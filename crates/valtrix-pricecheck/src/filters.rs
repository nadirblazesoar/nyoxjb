//! Editable search filters derived from (but never modifying) the original item.

use serde::{Deserialize, Serialize};
use valtrix_poe_data::{Affix, ItemData, ModKind, Rarity};

/// Default percentages used to pre-fill stat minimums from the item's own rolls.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FilterDefaults {
    /// Min = roll × this, for damage / defence stats.
    pub damage_defence_pct: f64,
    /// Min = roll × this, for life, resistances, speed, crit.
    pub core_stat_pct: f64,
    /// Stats with an importance weight below this start disabled.
    pub enable_weight_threshold: f32,
    /// Ignore listings indexed more than this many days ago.
    pub max_age_days: u32,
    /// What a search starts with.
    #[serde(default)]
    pub ticks: DefaultTicks,
}

impl Default for FilterDefaults {
    fn default() -> Self {
        Self {
            damage_defence_pct: 0.90,
            core_stat_pct: 0.95,
            enable_weight_threshold: 0.5,
            max_age_days: 14,
            ticks: DefaultTicks::default(),
        }
    }
}

/// Which filters of an item are on when it is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DefaultTicks {
    /// The item's valuable modifiers, one by one: a narrow search among items like it.
    #[default]
    KeyMods,
    /// What Exiled Exchange 2 starts with ([`ee2_ticks`]). Gear: no single modifier, but
    /// total life, total elemental and chaos resistance, movement speed, and the item's
    /// damage or defence. A wide search: any item as good in sum.
    Totals,
    /// Every modifier of the item.
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListingStatus {
    /// Instant buyout (merchant tabs) — trade2 `securable`.
    InstantBuyout,
    /// Seller online — trade2 `online`.
    Online,
    /// Any listing — trade2 `any`.
    Any,
}

/// One stat line of the item turned into a filter row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatFilter {
    /// Template with `#` placeholders; the key used to compare with listings.
    pub template: String,
    /// Display text with the item's own values.
    pub text: String,
    pub kind: ModKind,
    pub affix: Option<Affix>,
    pub tier: Option<u32>,
    pub fractured: bool,
    pub desecrated: bool,
    pub enabled: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// The item's own value for this stat (comparable magnitude).
    pub item_value: Option<f64>,
    /// Roll range of the item's tier, if known (advanced format).
    pub item_range: Option<(f64, f64)>,
    /// Heuristic importance 0..1 (see [`stat_weight`]). Not a market fact.
    pub weight: f32,
    /// Added manually by the user (not present on the item).
    pub user_added: bool,
}

/// One of the item's own numbers (DPS, armour, …) as a filter row; off until switched on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropFilter {
    /// Trade filter id (`equipment_filters`): `dps`, `ar`, …
    pub id: String,
    pub enabled: bool,
    pub value: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// A number printed as a property: "Level: 14 (Max)" → 14.
fn prop_number(item: &ItemData, name: &str) -> Option<f64> {
    let value = item.properties.iter().find(|p| p.name == name)?.value.as_deref()?;
    let digits: String = value
        .trim_start_matches('+')
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok().filter(|n| *n > 0.0)
}

/// Property filters that are whole numbers of the item itself, searched as they are
/// (never lowered by the roll settings): a gem's level, sockets and quality, and the
/// area level of a trial key.
pub fn is_exact_prop(id: &str) -> bool {
    matches!(id, "gem_level" | "gem_sockets" | "quality" | "area_level")
}

fn exact_prop_filters(item: &ItemData) -> Vec<PropFilter> {
    let row = |id: &str, value: f64, enabled: bool| PropFilter {
        id: id.to_owned(),
        enabled,
        value,
        min: Some(value),
        max: None,
    };
    let mut out = Vec::new();
    if item.rarity == Some(Rarity::Gem) {
        if let Some(level) = prop_number(item, "Level") {
            out.push(row("gem_level", level, true));
        }
        // Every skill gem has two sockets: more of them is what is paid for.
        if let Some(n) = item.sockets.filter(|n| *n > 0) {
            out.push(row("gem_sockets", f64::from(n), n > 2));
        }
        if let Some(q) = item.quality.filter(|q| *q > 0) {
            out.push(row("quality", f64::from(q), q >= 20));
        }
    } else if !matches!(
        item.rarity,
        Some(Rarity::Normal | Rarity::Magic | Rarity::Rare | Rarity::Unique)
    ) && let Some(level) = prop_number(item, "Area Level")
    {
        out.push(row("area_level", level, true));
    }
    out
}

/// An item whose price its modifiers do not set: a gem, a currency item, a waystone
/// (its tier is in its base). Every listing found is the same thing.
fn is_plain(item: &ItemData) -> bool {
    !matches!(
        item.rarity,
        Some(Rarity::Normal | Rarity::Magic | Rarity::Rare | Rarity::Unique)
    ) || item.item_class.as_deref().is_some_and(|c| c.starts_with("Waystone"))
}

/// The item's numbers the trade site can filter by, in the order the game prints them.
fn prop_filters(item: &ItemData, defaults: &FilterDefaults) -> Vec<PropFilter> {
    let mut rows: Vec<(&str, Option<f64>)> = Vec::new();
    if let Some(w) = item.weapon_stats() {
        // A single damage type is the total already.
        let mixed = w.physical_dps > 0.0 && w.elemental_dps > 0.0;
        rows.extend([
            ("dps", Some(w.total_dps())),
            ("pdps", mixed.then_some(w.physical_dps)),
            ("edps", mixed.then_some(w.elemental_dps)),
            ("crit", w.crit),
            ("aps", w.aps),
        ]);
    }
    let d = item.defence_stats();
    rows.extend([
        ("block", d.block),
        ("ar", d.armour),
        ("ev", d.evasion),
        ("es", d.energy_shield),
        ("spirit", d.spirit),
    ]);
    let mut out: Vec<PropFilter> = rows
        .into_iter()
        .filter_map(|(id, v)| Some((id, v.filter(|v| *v > 0.0)?)))
        .map(|(id, value)| PropFilter {
            id: id.to_owned(),
            enabled: false,
            value,
            min: Some(scaled_prop(value, defaults.damage_defence_pct)),
            max: None,
        })
        .collect();
    out.extend(exact_prop_filters(item));
    out
}

/// Several modifiers of one kind added up, the trade site's "total" stats: two lines of
/// life, or fire and cold resistance together. Off until switched on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TotalFilter {
    /// Trade stat id without its category (`pseudo_total_life`).
    pub id: String,
    /// English text with the item's own sum.
    pub text: String,
    pub enabled: bool,
    pub value: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// The modifiers it adds up (indices into [`SearchFilters::stats`]).
    pub parts: Vec<usize>,
    /// Those of them that were searched by when the total took over.
    pub replaced: Vec<usize>,
}

/// How often the modifier `template` counts into each total: fire, cold, lightning,
/// chaos, life, mana, energy shield, strength, dexterity, intelligence.
fn total_shares(template: &str) -> Option<[bool; 10]> {
    let mut on = [false; 10];
    if let Some(what) = template.strip_prefix("+#% to ") {
        let what = what.strip_suffix(" Resistances").or(what.strip_suffix(" Resistance"))?;
        match what {
            "all Elemental" => on[..3].fill(true),
            "all" => on[..4].fill(true),
            _ => {
                for part in what.split(" and ") {
                    on[["Fire", "Cold", "Lightning", "Chaos"].iter().position(|e| *e == part)?] = true;
                }
            }
        }
        return Some(on);
    }
    match template.strip_prefix("+# to ")? {
        "maximum Life" => on[4] = true,
        "maximum Mana" => on[5] = true,
        "maximum Energy Shield" => on[6] = true,
        "all Attributes" => on[7..].fill(true),
        what => {
            for part in what.split(" and ") {
                on[7 + ["Strength", "Dexterity", "Intelligence"]
                    .iter()
                    .position(|a| *a == part)?] = true;
            }
        }
    }
    Some(on)
}

/// The totals worth a row: those that add up at least two modifiers. Runes are left out
/// (they can be swapped), and so is the life that strength gives: a total that is too
/// high would hide matching listings, one that is too low only shows more of them.
fn total_filters(stats: &[StatFilter], defaults: &FilterDefaults, wide: bool) -> Vec<TotalFilter> {
    const TOTALS: [(&str, &str, std::ops::Range<usize>); 11] = [
        ("pseudo_total_life", "+# total maximum Life", 4..5),
        ("pseudo_total_mana", "+# total maximum Mana", 5..6),
        ("pseudo_total_energy_shield", "+# total maximum Energy Shield", 6..7),
        ("pseudo_total_fire_resistance", "+#% total to Fire Resistance", 0..1),
        ("pseudo_total_cold_resistance", "+#% total to Cold Resistance", 1..2),
        (
            "pseudo_total_lightning_resistance",
            "+#% total to Lightning Resistance",
            2..3,
        ),
        (
            "pseudo_total_elemental_resistance",
            "+#% total Elemental Resistance",
            0..3,
        ),
        ("pseudo_total_chaos_resistance", "+#% total to Chaos Resistance", 3..4),
        ("pseudo_total_strength", "+# total to Strength", 7..8),
        ("pseudo_total_dexterity", "+# total to Dexterity", 8..9),
        ("pseudo_total_intelligence", "+# total to Intelligence", 9..10),
    ];
    let shares: Vec<(usize, f64, [bool; 10])> = stats
        .iter()
        .enumerate()
        .filter(|(_, s)| !matches!(s.kind, ModKind::Rune | ModKind::Enchant))
        .filter_map(|(i, s)| Some((i, s.item_value?, total_shares(&s.template)?)))
        .collect();
    let total = |(id, text, range): &(&str, &str, std::ops::Range<usize>)| {
        let mut value = 0.0;
        let mut parts = Vec::new();
        for (i, v, on) in &shares {
            let times = on[range.clone()].iter().filter(|x| **x).count();
            if times > 0 {
                value += v * times as f64;
                parts.push(*i);
            }
        }
        // A wide search stands on the totals: there one modifier is a total as well.
        let enough = if wide && WIDE_TOTALS.contains(id) { 1 } else { 2 };
        (parts.len() >= enough && value > 0.0).then(|| TotalFilter {
            id: (*id).to_owned(),
            text: text.replacen('#', &format!("{value:.0}"), 1),
            enabled: false,
            value,
            min: Some(scaled_min(value, defaults.core_stat_pct)),
            max: None,
            parts,
            replaced: Vec::new(),
        })
    };
    TOTALS.iter().filter_map(total).collect()
}

/// The totals a wide search ([`DefaultTicks::Totals`]) starts with.
const WIDE_TOTALS: [&str; 3] = [
    "pseudo_total_life",
    "pseudo_total_elemental_resistance",
    "pseudo_total_chaos_resistance",
];

/// Minimum of a property filter. Attack speed and crit are small numbers: two decimals.
fn scaled_prop(value: f64, factor: f64) -> f64 {
    if value < 20.0 {
        (value * factor * 100.0).floor() / 100.0
    } else {
        (value * factor).floor()
    }
}

/// Which rarities a search covers (the trade site's "Item Rarity" filter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RarityFilter {
    /// No filter at all.
    #[default]
    Any,
    NonUnique,
    Normal,
    Magic,
    Rare,
    Unique,
}

impl RarityFilter {
    /// A base is compared with bases and a magic item with magic ones: a magic ring says
    /// nothing about the price of a clean one. A rare is compared with every non-unique:
    /// its mods, not its colour, set the price.
    pub fn for_item(rarity: Option<&Rarity>) -> Self {
        match rarity {
            Some(Rarity::Normal) => Self::Normal,
            Some(Rarity::Magic) => Self::Magic,
            Some(Rarity::Rare) => Self::NonUnique,
            Some(Rarity::Unique) => Self::Unique,
            _ => Self::Any,
        }
    }

    /// Option id of the trade site; `None`: the filter is left out.
    pub fn trade_id(self) -> Option<&'static str> {
        match self {
            Self::Any => None,
            Self::NonUnique => Some("nonunique"),
            Self::Normal => Some("normal"),
            Self::Magic => Some("magic"),
            Self::Rare => Some("rare"),
            Self::Unique => Some("unique"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchFilters {
    pub base_type: Option<String>,
    pub item_class: Option<String>,
    /// Search by exact base (true) or by item class (false).
    pub use_base_type: bool,
    pub rarity: RarityFilter,
    pub item_level_min: Option<u32>,
    pub use_item_level: bool,
    /// `Some(true)` = only corrupted, `Some(false)` = only uncorrupted, `None` = any.
    pub corrupted: Option<bool>,
    pub status: ListingStatus,
    pub max_age_days: u32,
    pub stats: Vec<StatFilter>,
    /// Name of a unique item (uniques are searched by name).
    #[serde(default)]
    pub unique_name: Option<String>,
    /// The item has exactly one modifier: `Some(true)` finds only items with one too.
    /// `None`: the item has none or several, so there is nothing to limit.
    #[serde(default)]
    pub single_mod: Option<bool>,
    /// The item's own numbers (DPS, armour, …).
    #[serde(default)]
    pub props: Vec<PropFilter>,
    /// Modifiers of one kind added up (total life, total resistance, …).
    #[serde(default)]
    pub totals: Vec<TotalFilter>,
    /// The modifiers do not set the price (a gem, a currency item, a waystone): a listing
    /// is compared by the modifiers switched on only.
    #[serde(default)]
    pub plain: bool,
}

impl SearchFilters {
    pub fn from_item(item: &ItemData, defaults: &FilterDefaults) -> Self {
        let mut stats = Vec::new();
        for m in &item.mods {
            // Runes / enchants can be swapped or re-applied; excluded by default but
            // still listed so the user can enable them.
            let default_off = matches!(m.kind, ModKind::Rune | ModKind::Enchant);
            for line in &m.lines {
                let value = line.primary_value();
                let weight = stat_weight(&line.template, m.kind);
                let pct = if is_core_stat(&line.template) {
                    defaults.core_stat_pct
                } else {
                    defaults.damage_defence_pct
                };
                let rolls = m.kind == ModKind::Unique && line.primary_range().is_none();
                // "Same tier or better": the tier's lowest roll, when the advanced copy
                // format tells it. Unique / implicit / rune ranges are not tiers.
                let tier_floor = line
                    .primary_range()
                    .filter(|_| matches!(m.kind, ModKind::Explicit | ModKind::Crafted))
                    .filter(|_| item.rarity != Some(Rarity::Unique))
                    .map(|(lo, _)| round_filter(lo))
                    .filter(|lo| *lo > 0.0);
                let enabled = !default_off
                    && value.is_some()
                    && !rolls
                    && !line.unscalable
                    && match item.rarity {
                        Some(Rarity::Magic) => m.kind != ModKind::Implicit,
                        Some(Rarity::Unique) => line.primary_range().is_some(),
                        _ => weight >= defaults.enable_weight_threshold || m.fractured,
                    };
                stats.push(StatFilter {
                    template: line.template.clone(),
                    text: line.text.clone(),
                    kind: m.kind,
                    affix: m.affix,
                    tier: m.tier,
                    fractured: m.fractured,
                    desecrated: m.desecrated,
                    enabled,
                    min: tier_floor.or(value.map(|v| scaled_min(v, pct))),
                    max: None,
                    item_value: value,
                    item_range: line.primary_range(),
                    weight,
                    user_added: false,
                });
            }
        }
        // Key modifiers or all of them is a choice about magic and rare items; the
        // Exiled Exchange 2 rules cover every rarity.
        let ticks = match item.rarity {
            _ if defaults.ticks == DefaultTicks::Totals => DefaultTicks::Totals,
            Some(Rarity::Magic | Rarity::Rare) => defaults.ticks,
            _ => DefaultTicks::KeyMods,
        };
        let wide = ticks == DefaultTicks::Totals
            && matches!(item.rarity, Some(Rarity::Magic | Rarity::Rare))
            && !searched_exactly(item);
        let mut totals = total_filters(&stats, defaults, wide);
        let mut props = prop_filters(item, defaults);
        match ticks {
            DefaultTicks::KeyMods => {}
            DefaultTicks::All => {
                for s in &mut stats {
                    s.enabled = s.item_value.is_some() && !matches!(s.kind, ModKind::Rune | ModKind::Enchant);
                }
            }
            DefaultTicks::Totals => ee2_ticks(item, &mut stats, &mut totals, &mut props),
        }
        let plain = is_plain(item);
        if plain {
            // Its modifiers do not set the price: none is searched by until switched on.
            for s in &mut stats {
                s.enabled = false;
            }
        }
        Self {
            base_type: item.base_type.clone(),
            item_class: item.item_class.clone(),
            use_base_type: true,
            rarity: RarityFilter::for_item(item.rarity.as_ref()),
            item_level_min: item.item_level,
            // A clean base is bought for crafting: its level decides which mods it can get.
            // Waystones and tablets have tiers and uses instead.
            use_item_level: item.rarity == Some(Rarity::Normal)
                && item.item_level.is_some()
                && !item
                    .item_class
                    .as_deref()
                    .is_some_and(|c| c.starts_with("Waystone") || c.starts_with("Tablet")),
            corrupted: if item.flags.corrupted { Some(true) } else { None },
            status: ListingStatus::InstantBuyout,
            max_age_days: defaults.max_age_days,
            stats,
            unique_name: item.name.clone().filter(|_| item.rarity == Some(Rarity::Unique)),
            single_mod: has_single_mod(item).then_some(true),
            props,
            totals,
            plain,
        }
    }

    /// Whether only items with one modifier are searched.
    pub fn only_single_mod(&self) -> bool {
        self.single_mod == Some(true)
    }

    pub fn enabled_stats(&self) -> impl Iterator<Item = &StatFilter> {
        self.stats.iter().filter(|s| s.enabled)
    }

    /// The enabled property filters as the trade site's `equipment_filters`.
    pub fn enabled_props(&self) -> impl Iterator<Item = &PropFilter> {
        self.props
            .iter()
            .filter(|p| p.enabled && (p.min.is_some() || p.max.is_some()))
    }

    /// The enabled totals.
    pub fn enabled_totals(&self) -> impl Iterator<Item = &TotalFilter> {
        self.totals
            .iter()
            .filter(|t| t.enabled && (t.min.is_some() || t.max.is_some()))
    }

    /// Switches a total. While it is on, the modifiers it adds up are not searched by
    /// one by one: that would be stricter than the sum.
    pub fn switch_total(&mut self, index: usize, on: bool) {
        let Some(t) = self.totals.get_mut(index).filter(|t| t.enabled != on) else {
            return;
        };
        t.enabled = on;
        if on {
            t.replaced = t.parts.iter().copied().filter(|i| self.stats[*i].enabled).collect();
            for i in &t.replaced {
                self.stats[*i].enabled = false;
            }
            return;
        }
        let back = std::mem::take(&mut t.replaced);
        // Another total may still stand for the same modifier.
        for i in back {
            match self.totals.iter_mut().find(|t| t.enabled && t.parts.contains(&i)) {
                Some(other) => other.replaced.push(i),
                None => self.stats[i].enabled = true,
            }
        }
    }

    /// Takes the minimums of `original` lowered to `factor`, and its maximums.
    pub fn scale_bounds(&mut self, original: &Self, factor: f64) {
        for (s, o) in self.stats.iter_mut().zip(&original.stats) {
            s.min = o.min.map(|m| if factor < 1.0 { scaled_min(m, factor) } else { m });
            s.max = o.max;
        }
        for (t, o) in self.totals.iter_mut().zip(&original.totals) {
            t.min = o.min.map(|m| if factor < 1.0 { scaled_min(m, factor) } else { m });
            t.max = o.max;
        }
        for (p, o) in self.props.iter_mut().zip(&original.props) {
            let lower = factor < 1.0 && !is_exact_prop(&p.id);
            p.min = o.min.map(|m| if lower { scaled_prop(m, factor) } else { m });
            p.max = o.max;
        }
    }

    /// Applies a global roll-range multiplier to every stat minimum (EE2/ePOE style slider).
    pub fn apply_roll_multiplier(&mut self, multiplier: f64) {
        for s in &mut self.stats {
            if let Some(v) = s.item_value {
                s.min = Some(scaled_min(v, multiplier));
            }
        }
    }
}

/// Items Exiled Exchange 2 searches by their own modifiers and never by totals: they
/// are not gear.
fn searched_exactly(item: &ItemData) -> bool {
    let class = item.item_class.as_deref().unwrap_or_default();
    ["Flask", "Charm", "Relic", "Tablet", "Waystone"]
        .iter()
        .any(|c| class.contains(c))
}

fn is_movement_speed(template: &str) -> bool {
    template.trim_start_matches('+') == "#% increased Movement Speed"
}

/// The filters Exiled Exchange 2 starts a search with (its `initUiModFilters` and
/// `createExactStatFilters`).
///
/// Magic and rare gear: no single modifier but movement speed (unless it is the base's
/// own); total life, total elemental and chaos resistance; every defence; a weapon's
/// damage. A unique: its rolls when there are few rows to tick, else only what the
/// totals would cover. Charms, tablets and relics by every modifier, a flask by its
/// best tiers, a waystone by none; a normal base by its implicit.
fn ee2_ticks(item: &ItemData, stats: &mut [StatFilter], totals: &mut [TotalFilter], props: &mut [PropFilter]) {
    let class = item.item_class.as_deref().unwrap_or_default();
    let numbered = |s: &StatFilter| s.item_value.is_some() && !matches!(s.kind, ModKind::Rune | ModKind::Enchant);
    // Life and the resistances: what the totals that start on add up.
    let in_total = |s: &StatFilter| total_shares(&s.template).is_some_and(|on| on[..5].contains(&true));
    match item.rarity {
        Some(Rarity::Magic | Rarity::Rare) if searched_exactly(item) => {
            for s in stats.iter_mut() {
                s.enabled = numbered(s)
                    && if class.contains("Waystone") {
                        false
                    } else if class.contains("Flask") {
                        match s.kind {
                            ModKind::Implicit => true,
                            ModKind::Explicit => s.tier.is_some_and(|t| t <= 2),
                            _ => false,
                        }
                    } else {
                        !(class.contains("Tablet") && s.kind == ModKind::Implicit)
                    };
            }
            return;
        }
        Some(Rarity::Magic | Rarity::Rare) => {
            for s in stats.iter_mut() {
                s.enabled = numbered(s) && is_movement_speed(&s.template) && s.kind != ModKind::Implicit;
            }
            for t in totals.iter_mut() {
                t.enabled = WIDE_TOTALS.contains(&t.id.as_str());
            }
        }
        Some(Rarity::Unique) => {
            // Few rows: every roll matters. Many: only life, resistances and movement
            // speed, and those only where no rune could have added to them.
            let rows = stats.iter().filter(|s| s.enabled).count() + props.len();
            if rows > 3 {
                let sockets = item.sockets.is_some();
                for s in stats.iter_mut() {
                    s.enabled &= !sockets && (in_total(s) || is_movement_speed(&s.template));
                }
            }
        }
        Some(Rarity::Normal) => {
            for s in stats.iter_mut() {
                s.enabled = numbered(s) && s.kind == ModKind::Implicit;
            }
            return;
        }
        _ => return,
    }
    // Physical damage is what these weapons are bought for.
    const MARTIAL: [&str; 12] = [
        "One Hand Axes",
        "Two Hand Axes",
        "One Hand Swords",
        "Two Hand Swords",
        "One Hand Maces",
        "Two Hand Maces",
        "Quarterstaves",
        "Bows",
        "Crossbows",
        "Spears",
        "Flails",
        "Traps",
    ];
    let martial = MARTIAL.contains(&class);
    let (dps, physical, elemental) = item
        .weapon_stats()
        .map(|w| (w.total_dps(), w.physical_dps, w.elemental_dps))
        .unwrap_or_default();
    for p in props.iter_mut() {
        p.enabled = match p.id.as_str() {
            "dps" => elemental > 0.0 || martial,
            "edps" => elemental >= 0.15 * dps,
            "pdps" => martial && physical >= 0.67 * dps,
            "ar" | "ev" | "es" | "spirit" => true,
            _ => false,
        };
    }
}

/// Whether a magic or rare item has exactly one prefix or suffix. A second modifier
/// changes the price, so such an item is compared only with its like.
fn has_single_mod(item: &ItemData) -> bool {
    matches!(item.rarity, Some(Rarity::Magic | Rarity::Rare))
        && item
            .mods
            .iter()
            .filter(|m| matches!(m.kind, ModKind::Explicit | ModKind::Crafted))
            .count()
            == 1
}

/// Typical value ratio between neighbouring tiers of a mod (PoE2 high tiers step by
/// roughly 10–20%). Used where only values, not tier tables, are known.
pub const TIER_STEP: f64 = 1.12;

impl StatFilter {
    /// The filter minimum lowered by `tiers` tiers (approximately: one tier ≈
    /// [`TIER_STEP`]). Starts from the user's minimum, so manual edits carry over.
    pub fn min_tiers_down(&self, tiers: f64) -> Option<f64> {
        let m = self.min?;
        Some(if m.fract() == 0.0 && m.abs() < 10.0 {
            // "+3 to Level" one tier down is "+2", not "≥ 2.6".
            (m - tiers.round()).max(1.0).min(m)
        } else {
            round_filter(m / TIER_STEP.powf(tiers))
        })
    }
}

/// How much a stat drives the item's price: its importance weight scaled by how high
/// its tier is (tier 1 is the best). 0 for stats that cannot drive a rare's value.
pub fn stat_importance(s: &StatFilter) -> f64 {
    if !s.enabled
        || s.item_value.is_none_or(|v| v <= 0.0)
        || matches!(s.kind, ModKind::Rune | ModKind::Enchant | ModKind::Implicit)
    {
        return 0.0;
    }
    let tier_factor = match s.tier {
        Some(t) => (1.0 - 0.1 * f64::from(t.saturating_sub(1))).max(0.5),
        None => 0.85,
    };
    f64::from(s.weight) * tier_factor
}

/// Key mods: the (at most three) stats that drive the item's value — high-weight
/// stats at high tiers (+skill levels, physical damage, movement speed, life ...).
/// The valuation keeps them strict and relaxes the rest. Returns one flag per stat.
pub fn key_stats(filters: &SearchFilters) -> Vec<bool> {
    const MIN_WEIGHT: f32 = 0.6;
    const SHARE_OF_TOP: f64 = 0.65;
    const MAX_KEYS: usize = 3;
    let imp: Vec<f64> = filters
        .stats
        .iter()
        .map(|s| {
            if s.weight >= MIN_WEIGHT {
                stat_importance(s)
            } else {
                0.0
            }
        })
        .collect();
    let mut order: Vec<usize> = (0..imp.len()).filter(|i| imp[*i] > 0.0).collect();
    order.sort_by(|a, b| imp[*b].total_cmp(&imp[*a]));
    let mut keys = vec![false; imp.len()];
    if let Some(&top) = order.first() {
        for &i in order.iter().take(MAX_KEYS) {
            // Identical templates (a hybrid repeated) count once.
            let dup = (0..keys.len()).any(|j| keys[j] && filters.stats[j].template == filters.stats[i].template);
            if imp[i] >= SHARE_OF_TOP * imp[top] && !dup {
                keys[i] = true;
            }
        }
    }
    keys
}

/// Minimum for a stat filter: `value × factor`, rounded so it stays meaningful.
/// Small whole-number stats (skill levels, projectile counts, charges) round to the
/// nearest integer — "+3 to Level" must not become "≥ 2.8".
fn scaled_min(value: f64, factor: f64) -> f64 {
    let v = value * factor;
    if value.fract() == 0.0 && value.abs() < 10.0 {
        v.round()
    } else {
        round_filter(v)
    }
}

fn round_filter(v: f64) -> f64 {
    if v.abs() >= 10.0 {
        v.floor()
    } else {
        (v * 10.0).floor() / 10.0
    }
}

fn is_core_stat(template: &str) -> bool {
    const CORE: [&str; 6] = [
        "maximum Life",
        "Resistance",
        "Speed",
        "Critical",
        "Spirit",
        "to Level of all",
    ];
    CORE.iter().any(|k| template.contains(k))
}

/// Heuristic importance of a stat for item value, 0..1.
///
/// This is an editable starting point, not a market fact: the valuation uses it only
/// to decide which constraints to relax first and to weight similarity.
pub fn stat_weight(template: &str, kind: ModKind) -> f32 {
    const TABLE: &[(&str, f32)] = &[
        // Checked first: these contain generic phrases ("increased Attack Speed") but
        // are worth far less than the plain stat.
        ("Companions have", 0.35),
        ("Bonded:", 0.1),
        ("to Level of all", 1.0),
        ("increased Movement Speed", 1.0),
        ("increased Physical Damage", 0.9),
        ("Gain #% of Damage as Extra", 0.85),
        ("to maximum Life", 0.9),
        ("increased Attack Speed", 0.85),
        ("increased Cast Speed", 0.85),
        ("Physical Damage", 0.8),
        ("increased Spell Damage", 0.8),
        ("to Spirit", 0.8),
        ("to maximum Energy Shield", 0.8),
        ("increased Energy Shield", 0.7),
        ("Critical Damage Bonus", 0.75),
        ("Critical Hit Chance", 0.75),
        ("to all Elemental Resistances", 0.75),
        ("to Chaos Resistance", 0.7),
        ("Elemental Damage with Attacks", 0.7),
        ("Lightning Damage", 0.7),
        ("Fire Damage", 0.7),
        ("Cold Damage", 0.7),
        ("Chaos Damage", 0.7),
        ("Resistance", 0.6),
        ("Rarity of Items", 0.6),
        ("increased Armour", 0.55),
        ("increased Evasion", 0.55),
        ("to Armour", 0.5),
        ("to Evasion Rating", 0.5),
        ("Leech", 0.5),
        ("to maximum Mana", 0.45),
        ("to all Attributes", 0.45),
        ("to Strength", 0.4),
        ("to Dexterity", 0.4),
        ("to Intelligence", 0.4),
        ("Mana Regeneration", 0.35),
        ("Accuracy", 0.35),
        ("Charm", 0.3),
        ("Stun Threshold", 0.25),
        ("Attribute Requirements", 0.1),
        ("Light Radius", 0.05),
    ];
    let base = TABLE
        .iter()
        .find(|(k, _)| template.contains(k))
        .map(|(_, w)| *w)
        .unwrap_or(0.4);
    match kind {
        ModKind::Implicit => base * 0.6,
        ModKind::Rune | ModKind::Enchant => base * 0.3,
        _ => base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use valtrix_poe_data::parse_item;

    fn item(name: &str) -> ItemData {
        let path = format!(
            "{}/../../tests/fixtures/items/ee2/{name}.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        parse_item(&std::fs::read_to_string(path).unwrap()).unwrap().item
    }

    #[test]
    fn filters_do_not_touch_item() {
        let it = item("RareItem");
        let before = it.clone();
        let mut f = SearchFilters::from_item(&it, &FilterDefaults::default());
        f.stats[0].min = Some(1.0);
        f.stats[0].enabled = false;
        assert_eq!(it, before);
    }

    #[test]
    fn the_items_numbers_are_filters_that_start_off() {
        let it = item("RareItem");
        let mut f = SearchFilters::from_item(&it, &FilterDefaults::default());
        let ids: Vec<&str> = f.props.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["dps", "pdps", "edps", "crit", "aps"]);
        assert_eq!(f.enabled_props().count(), 0);
        f.props[0].enabled = true;
        assert_eq!(f.enabled_props().count(), 1);
    }

    /// Two lines of life, a resistance in the base, a double one and a rune.
    const RING: &str = "Item Class: Rings
Rarity: Rare
Rune Loop
Ruby Ring
--------
Item Level: 79
--------
+25% to Fire Resistance (implicit)
--------
+60 to maximum Life
+47 to maximum Life
+12% to Cold and Lightning Resistances
+10% to Chaos Resistance
+9 to Strength
";

    #[test]
    fn the_starting_filters_follow_the_setting() {
        let ring = parse_item(RING).unwrap().item;
        let with = |ticks| {
            SearchFilters::from_item(
                &ring,
                &FilterDefaults {
                    ticks,
                    ..Default::default()
                },
            )
        };
        // Totals: no single modifier, the sums instead (one chaos line is a total too).
        let wide = with(DefaultTicks::Totals);
        assert_eq!(
            wide.enabled_stats().count(),
            0,
            "{:?}",
            wide.enabled_stats().collect::<Vec<_>>()
        );
        let totals: Vec<&str> = wide.enabled_totals().map(|t| t.id.as_str()).collect();
        assert!(totals.contains(&"pseudo_total_life") && totals.contains(&"pseudo_total_elemental_resistance"));
        assert!(
            wide.totals
                .iter()
                .filter(|t| !t.enabled)
                .all(|t| !WIDE_TOTALS.contains(&t.id.as_str()))
        );
        // Every modifier with a number, runes aside; no totals.
        let all = with(DefaultTicks::All);
        assert_eq!(all.enabled_totals().count(), 0);
        assert!(
            all.stats
                .iter()
                .all(|s| s.enabled == (s.item_value.is_some() && !matches!(s.kind, ModKind::Rune | ModKind::Enchant)))
        );
        assert!(all.enabled_stats().count() > with(DefaultTicks::KeyMods).enabled_stats().count());
        // A weapon starts from its damage.
        let bow = ee2("HighDamageRareItem");
        assert!(bow.props.iter().any(|p| p.id == "dps" && p.enabled), "{:?}", bow.props);
    }

    fn ee2(name: &str) -> SearchFilters {
        SearchFilters::from_item(
            &item(name),
            &FilterDefaults {
                ticks: DefaultTicks::Totals,
                ..Default::default()
            },
        )
    }

    #[test]
    fn ticks_as_in_exiled_exchange() {
        // Hybrid armour is searched by each of its defences.
        let garb = parse_item(
            "Item Class: Body Armours
Rarity: Rare
Sorrow Keep
Assassin Garb
--------
Evasion Rating: 1469
Energy Shield: 459
--------
Item Level: 82
--------
+81 to Evasion Rating
+45% to Fire Resistance
+32% to Cold Resistance
",
        )
        .unwrap()
        .item;
        let f = SearchFilters::from_item(
            &garb,
            &FilterDefaults {
                ticks: DefaultTicks::Totals,
                ..Default::default()
            },
        );
        let on: Vec<&str> = f.enabled_props().map(|p| p.id.as_str()).collect();
        assert_eq!(on, ["ev", "es"]);
        assert_eq!(f.enabled_stats().count(), 0);
        let totals: Vec<&str> = f.enabled_totals().map(|t| t.id.as_str()).collect();
        assert_eq!(totals, ["pseudo_total_elemental_resistance"]);

        // Not gear: a charm by every modifier, a waystone by none.
        let charm = ee2("CharmQuality");
        assert!(charm.enabled_stats().count() > 0 && charm.enabled_totals().count() == 0);
        assert!(charm.stats.iter().all(|s| s.enabled == s.item_value.is_some()));
        let map = ee2("RareMap");
        assert_eq!(map.enabled_stats().count() + map.enabled_totals().count(), 0);

        // A unique with many rows is searched by name, never by more than the key
        // modifiers would give.
        let unique = ee2("UniqueItem");
        let key = SearchFilters::from_item(&item("UniqueItem"), &FilterDefaults::default());
        assert!(unique.enabled_stats().count() <= key.enabled_stats().count());
        assert!(
            unique
                .stats
                .iter()
                .zip(&key.stats)
                .all(|(a, b)| !a.enabled || b.enabled)
        );
    }

    #[test]
    fn totals_add_up_lines_of_one_kind() {
        let item = parse_item(RING).unwrap().item;
        let mut f = SearchFilters::from_item(&item, &FilterDefaults::default());
        let seen: Vec<&str> = f.totals.iter().map(|t| t.text.as_str()).collect();
        // One source (chaos, strength, each single element) needs no total.
        assert_eq!(seen, ["+107 total maximum Life", "+49% total Elemental Resistance"]);
        let life: Vec<usize> = f.totals[0].parts.clone();
        assert!(life.iter().all(|i| f.stats[*i].enabled));
        let before = f.clone();
        f.switch_total(0, true);
        assert!(life.iter().all(|i| !f.stats[*i].enabled));
        assert_eq!(f.enabled_totals().count(), 1);
        f.switch_total(0, false);
        assert_eq!(f, before);
    }

    #[test]
    fn runes_do_not_count_into_totals() {
        let item = parse_item(
            &RING
                .replace("+47 to maximum Life\n", "")
                .replace("--------\n+25%", "--------\n+47 to maximum Life (rune)\n--------\n+25%"),
        )
        .unwrap()
        .item;
        let f = SearchFilters::from_item(&item, &FilterDefaults::default());
        assert!(f.stats.iter().any(|s| s.kind == ModKind::Rune));
        assert!(f.totals.iter().all(|t| t.id != "pseudo_total_life"), "{:?}", f.totals);
    }

    #[test]
    fn broad_search_starts_from_the_original_bounds() {
        let original = SearchFilters::from_item(&item("RareItem"), &FilterDefaults::default());
        let mut f = original.clone();
        f.scale_bounds(&original, 0.8);
        f.scale_bounds(&original, 0.9);
        let i = f.stats.iter().position(|s| s.min.is_some_and(|m| m >= 20.0)).unwrap();
        assert_eq!(f.stats[i].min, original.stats[i].min.map(|m| (m * 0.9).floor()));
        f.scale_bounds(&original, 1.0);
        assert_eq!(f, original);
    }

    #[test]
    fn low_value_stats_start_disabled() {
        let f = SearchFilters::from_item(&item("RareItem"), &FilterDefaults::default());
        let light = f.stats.iter().find(|s| s.template.contains("Light Radius")).unwrap();
        assert!(!light.enabled);
        let light_dmg = f
            .stats
            .iter()
            .find(|s| s.template.contains("Lightning Damage"))
            .unwrap();
        assert!(light_dmg.enabled);
    }

    #[test]
    fn only_a_normal_base_is_searched_by_item_level() {
        let mut it = item("RareItem");
        let on = |it: &ItemData| SearchFilters::from_item(it, &FilterDefaults::default()).use_item_level;
        assert!(it.item_level.is_some() && !on(&it));
        it.rarity = Some(Rarity::Normal);
        assert!(on(&it));
        it.item_class = Some("Waystones".to_owned());
        assert!(!on(&it));
        it.item_class = None;
        it.item_level = None;
        assert!(!on(&it));
    }

    #[test]
    fn an_item_with_one_modifier_is_searched_among_its_like() {
        let mut it = item("RareItem");
        let single = |it: &ItemData| SearchFilters::from_item(it, &FilterDefaults::default()).single_mod;
        assert_eq!(single(&it), None);
        let first = it.mods.iter().position(|m| m.kind == ModKind::Explicit).unwrap();
        let keep = it.mods[first].clone();
        it.mods.retain(|m| m.kind != ModKind::Explicit);
        assert_eq!(single(&it), None);
        it.mods.push(keep);
        assert_eq!(single(&it), Some(true));
        it.rarity = Some(Rarity::Unique);
        assert_eq!(single(&it), None);
    }

    #[test]
    fn small_integer_stats_stay_integers() {
        assert_eq!(scaled_min(3.0, 0.9), 3.0);
        assert_eq!(scaled_min(2.0, 0.9), 2.0);
        assert_eq!(scaled_min(3.0, 0.5), 2.0);
        assert_eq!(scaled_min(28.0, 0.9), 25.0);
        assert_eq!(scaled_min(4.5, 0.9), 4.0);
    }

    #[test]
    fn known_tier_sets_the_minimum_to_the_tier_floor() {
        // Advanced format: "Adds 5(1-5) to 82(62-89) Lightning Damage" (Tier: 4).
        let f = SearchFilters::from_item(&item("RareItem"), &FilterDefaults::default());
        let light = f
            .stats
            .iter()
            .find(|s| s.template.contains("Lightning Damage"))
            .unwrap();
        assert_eq!(light.min, Some(31.0));
        assert_eq!(light.min_tiers_down(1.0), Some((31.0f64 / TIER_STEP).floor()));
        // Small integer stats move by whole tiers.
        let lvl = StatFilter {
            min: Some(3.0),
            ..light.clone()
        };
        assert_eq!(lvl.min_tiers_down(1.0), Some(2.0));
    }

    #[test]
    fn key_stats_are_the_valuable_high_tier_ones() {
        let f = SearchFilters::from_item(&item("HighDamageRareItem"), &FilterDefaults::default());
        let keys = key_stats(&f);
        let names: Vec<&str> = f
            .stats
            .iter()
            .zip(&keys)
            .filter(|(_, k)| **k)
            .map(|(s, _)| s.template.as_str())
            .collect();
        assert!(!names.is_empty() && names.len() <= 3, "{names:?}");
        assert!(names.iter().any(|t| t.contains("Physical Damage")), "{names:?}");
        assert!(names.iter().all(|t| !t.contains("Light Radius")));
    }

    #[test]
    fn runes_disabled_by_default() {
        let f = SearchFilters::from_item(&item("BowThreeAugments"), &FilterDefaults::default());
        assert!(f.stats.iter().filter(|s| s.kind == ModKind::Rune).all(|s| !s.enabled));
        assert_eq!(f.corrupted, Some(true));
    }
}
