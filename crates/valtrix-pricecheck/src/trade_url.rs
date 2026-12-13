//! Link to the official trade site with the current filters pre-filled.
//!
//! Opening a link in the user's browser is not an automated request: the user sees
//! the official site and its real listings. The link uses `?q=<query json>`.

use serde_json::{Value, json};
use valtrix_poe_data::trade_data::{self, Lang};
use valtrix_poe_data::{ItemData, Rarity, l10n};

use crate::filters::{ListingStatus, SearchFilters};

#[derive(Debug, Clone, PartialEq)]
pub struct TradeLink {
    pub url: String,
    /// Enabled stat filters that made it into the query.
    pub mapped: usize,
    /// Enabled stat filters with no known trade stat id (left out).
    pub unmapped: usize,
}

/// Builds the search link. Every site knows item names and base types only in its own
/// language, so they are translated; a base without a known translation is searched by
/// its category instead.
pub fn build(filters: &SearchFilters, item: &ItemData, lang: Lang, league: &str) -> TradeLink {
    build_inner(filters, item, lang, league, None, &Scope::default())
}

/// What a search is limited to beyond [`SearchFilters`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scope {
    /// Trade category instead of the item class's own (`weapon.onemelee`, `weapon`).
    pub category: Option<&'static str>,
    /// Minimums of the item's numbers: `equipment_filters` ids (`dps`, `ar`, …).
    pub equipment: Vec<(&'static str, f64)>,
}

/// [`build`] with a wider category and the item's numbers.
pub fn build_scoped(filters: &SearchFilters, item: &ItemData, lang: Lang, league: &str, scope: &Scope) -> TradeLink {
    build_inner(filters, item, lang, league, None, scope)
}

/// Link for one listing: the trade site has no per-listing URL, so this is the same
/// search narrowed to the seller's account (and without the listing-age limit), which
/// shows that seller's matching offers — the clicked one among them.
pub fn build_for_seller(filters: &SearchFilters, item: &ItemData, lang: Lang, league: &str, seller: &str) -> TradeLink {
    build_inner(filters, item, lang, league, Some(seller), &Scope::default())
}

fn build_inner(
    filters: &SearchFilters,
    item: &ItemData,
    lang: Lang,
    league: &str,
    seller: Option<&str>,
    scope: &Scope,
) -> TradeLink {
    let category = filters.item_class.as_deref().and_then(trade_data::category_for_class);
    let local = trade_data::has_local_stats(category);

    let mut stats = Vec::new();
    let mut unmapped = 0;
    for s in filters.enabled_stats() {
        match stat_filter_json(&s.template, s.kind, local, s.min, s.max) {
            Some(v) => stats.push(v),
            None => unmapped += 1,
        }
    }

    stats.extend(filters.enabled_totals().map(total_json));
    let mapped = stats.len();
    if filters.only_single_mod() {
        stats.push(single_mod_json());
    }
    let localized = |en: &str| match lang {
        Lang::En => Some(en.to_owned()),
        _ => l10n::translated_name(en, lang).map(str::to_owned),
    };
    let base = filters
        .base_type
        .as_deref()
        .filter(|_| filters.use_base_type)
        .and_then(localized);

    let mut type_filters = serde_json::Map::new();
    if let Some(c) = scope.category.or(category).filter(|_| base.is_none()) {
        type_filters.insert("category".into(), json!({ "option": c }));
    }
    if let Some(r) = filters.rarity.trade_id() {
        type_filters.insert("rarity".into(), json!({ "option": r }));
    }
    if let (true, Some(ilvl)) = (filters.use_item_level, filters.item_level_min) {
        type_filters.insert("ilvl".into(), json!({ "min": ilvl }));
    }

    let mut groups = serde_json::Map::new();
    groups.insert("type_filters".into(), json!({ "filters": type_filters }));
    add_props(&mut groups, filters.enabled_props());
    for (id, min) in &scope.equipment {
        set_filter(&mut groups, "equipment_filters", id, json!({ "min": min }));
    }
    if let Some(c) = filters.corrupted {
        let option = json!({ "option": if c { "true" } else { "false" } });
        set_filter(&mut groups, "misc_filters", "corrupted", option);
    }
    let trade_filters = match seller {
        Some(account) => json!({ "filters": { "account": { "input": account } } }),
        None => json!({ "filters": { "indexed": { "option": indexed_option(filters.max_age_days) } } }),
    };
    groups.insert("trade_filters".into(), trade_filters);

    let status = match filters.status {
        ListingStatus::Online => "online",
        ListingStatus::InstantBuyout => "securable",
        ListingStatus::Any => "any",
    };
    let mut query = serde_json::Map::new();
    query.insert("status".into(), json!({ "option": status }));
    if let Some(b) = base {
        query.insert("type".into(), json!(b));
    }
    if item.rarity == Some(Rarity::Unique)
        && let Some(n) = item.name.as_deref().and_then(localized)
    {
        query.insert("name".into(), json!(n));
    }
    if !stats.is_empty() {
        query.insert("stats".into(), json!([{ "type": "and", "filters": stats }]));
    }
    query.insert("filters".into(), Value::Object(groups));

    let q = json!({ "query": query, "sort": { "price": "asc" } }).to_string();
    let url = format!(
        "https://{}/trade2/search/poe2/{}?q={}",
        lang.trade_host(),
        encode(valtrix_poe_data::trade_data::resolve_league(league)),
        encode(&q)
    );
    TradeLink { url, mapped, unmapped }
}

/// The `stats[].filters[]` entry of a total.
pub(crate) fn total_json(t: &crate::filters::TotalFilter) -> Value {
    json!({ "id": format!("pseudo.{}", t.id), "value": range_json(t.min, t.max), "disabled": false })
}

fn range_json(min: Option<f64>, max: Option<f64>) -> Value {
    let given = [("min", min), ("max", max)];
    let set = given.into_iter().filter_map(|(k, v)| Some((k.to_owned(), json!(v?))));
    Value::Object(set.collect())
}

/// The trade site's filter group a property filter belongs to.
fn prop_group(id: &str) -> &'static str {
    match id {
        "gem_level" | "gem_sockets" | "area_level" => "misc_filters",
        "quality" => "type_filters",
        _ => "equipment_filters",
    }
}

/// One filter of a group of the search's `filters` (the group is made when missing).
pub(crate) fn set_filter(groups: &mut serde_json::Map<String, Value>, group: &str, id: &str, value: Value) {
    let g = groups
        .entry(group.to_owned())
        .or_insert_with(|| json!({ "filters": {} }));
    g["filters"][id] = value;
}

/// The item's own numbers, each in its group (`equipment_filters`, `misc_filters`, …).
pub(crate) fn add_props<'a>(
    groups: &mut serde_json::Map<String, Value>,
    props: impl Iterator<Item = &'a crate::filters::PropFilter>,
) {
    for p in props {
        set_filter(groups, prop_group(&p.id), &p.id, range_json(p.min, p.max));
    }
}

/// The `stats[].filters[]` entry for "one modifier": prefixes and suffixes together.
pub(crate) fn single_mod_json() -> Value {
    json!({ "id": "pseudo.pseudo_number_of_affix_mods", "value": { "max": 1 }, "disabled": false })
}

/// One `stats[].filters[]` entry, or `None` when the stat has no known trade id.
pub(crate) fn stat_filter_json(
    template: &str,
    kind: valtrix_poe_data::ModKind,
    local: bool,
    min: Option<f64>,
    max: Option<f64>,
) -> Option<Value> {
    let ts = trade_data::trade_stat(template, kind, local)?;
    let (mut lo, mut hi) = (min, max);
    if ts.negated {
        (lo, hi) = (hi.map(|v| -v), lo.map(|v| -v));
    }
    let mut value = serde_json::Map::new();
    if let Some(v) = lo {
        value.insert("min".into(), json!(v));
    }
    if let Some(v) = hi {
        value.insert("max".into(), json!(v));
    }
    Some(json!({ "id": ts.id, "value": value, "disabled": false }))
}

/// Nearest trade "listed within" option not shorter than `days`.
pub(crate) fn indexed_option(days: u32) -> &'static str {
    match days {
        0..=1 => "1day",
        2..=3 => "3days",
        4..=7 => "1week",
        8..=14 => "2weeks",
        15..=31 => "1month",
        _ => "2months",
    }
}

/// The most modifiers a weighted search takes: the trade site limits how complex a
/// query may be (Path of Building counts 4 per weighted modifier, 200 in all).
pub const MAX_WEIGHTS: usize = 32;

/// A weighted-sum search (English site): non-unique items of trade category
/// `category` (`accessory.ring`) with the sum of `weights` (trade stat id, weight per
/// point) at least `min`, the best sum first. Only a link: nothing is requested.
pub fn build_weighted(league: &str, category: &str, min: f64, weights: &[(String, f64)], max_age_days: u32) -> String {
    let round = |v: f64| (v * 1000.0).round() / 1000.0;
    let filters: Vec<Value> = weights
        .iter()
        .filter(|(_, w)| w.is_finite() && *w > 0.0)
        .take(MAX_WEIGHTS)
        .map(|(id, w)| json!({ "id": id, "value": { "weight": round(*w) }, "disabled": false }))
        .collect();
    let q = json!({
        "query": {
            "status": { "option": "securable" },
            "stats": [{ "type": "weight", "value": { "min": round(min.max(0.0)) }, "filters": filters }],
            "filters": {
                "type_filters": { "filters": {
                    "category": { "option": category },
                    "rarity": { "option": "nonunique" },
                } },
                "trade_filters": { "filters": { "indexed": { "option": indexed_option(max_age_days) } } },
            },
        },
        "sort": { "statgroup.0": "desc" },
    })
    .to_string();
    format!(
        "https://{}/trade2/search/poe2/{}?q={}",
        Lang::En.trade_host(),
        encode(valtrix_poe_data::trade_data::resolve_league(league)),
        encode(&q)
    )
}

/// Percent-encoding for a URL path segment / query value.
pub(crate) fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The query inside the English [`build`] link.
#[cfg(test)]
pub(crate) fn build_json(filters: &SearchFilters, item: &ItemData) -> Value {
    let url = build(filters, item, Lang::En, "").url;
    serde_json::from_str(&tests::decode(url.split("?q=").nth(1).unwrap())).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filters::FilterDefaults;

    pub(super) fn decode(s: &str) -> String {
        let b = s.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
                i += 3;
            } else {
                out.push(b[i]);
                i += 1;
            }
        }
        String::from_utf8(out).unwrap()
    }

    fn fixture(name: &str) -> ItemData {
        let path = format!(
            "{}/../../tests/fixtures/items/ee2/{name}.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        valtrix_poe_data::parse_item(&std::fs::read_to_string(path).unwrap())
            .unwrap()
            .item
    }

    #[test]
    fn english_link_has_type_and_stat_ids() {
        let item = fixture("RareItem");
        let f = SearchFilters::from_item(&item, &FilterDefaults::default());
        let link = build(&f, &item, Lang::En, "Standard");
        assert!(
            link.url
                .starts_with("https://www.pathofexile.com/trade2/search/poe2/Standard?q=")
        );
        let q: Value = serde_json::from_str(&decode(link.url.split("?q=").nth(1).unwrap())).unwrap();
        assert_eq!(q["query"]["type"], json!(item.base_type.clone().unwrap()));
        assert_eq!(q["query"]["status"]["option"], "securable");
        assert!(link.mapped > 0);
        let ids = q["query"]["stats"][0]["filters"].as_array().unwrap();
        assert!(ids.iter().all(|s| s["id"].as_str().unwrap().contains(".stat_")));
    }

    #[test]
    fn a_skill_gem_is_searched_by_its_name_level_and_sockets() {
        let item = fixture("MetaSkillGem");
        let f = SearchFilters::from_item(&item, &FilterDefaults::default());
        assert!(f.plain);
        let q = build_json(&f, &item);
        assert_eq!(q["query"]["type"], "Mirage Archer");
        let filters = &q["query"]["filters"];
        assert_eq!(filters["misc_filters"]["filters"]["gem_level"]["min"], 14.0);
        assert_eq!(filters["misc_filters"]["filters"]["gem_sockets"]["min"], 4.0);
        assert!(filters["type_filters"]["filters"].get("rarity").is_none());
        assert!(filters.get("equipment_filters").is_none());
        // The roll settings lower rolls, not a gem's level.
        let mut lowered = f.clone();
        lowered.scale_bounds(&f, 0.8);
        assert_eq!(lowered.props, f.props);
    }

    #[test]
    fn seller_link_filters_by_account() {
        let item = fixture("RareItem");
        let f = SearchFilters::from_item(&item, &FilterDefaults::default());
        let link = build_for_seller(&f, &item, Lang::En, "Standard", "kar#1234");
        let q: Value = serde_json::from_str(&decode(link.url.split("?q=").nth(1).unwrap())).unwrap();
        let tf = &q["query"]["filters"]["trade_filters"]["filters"];
        assert_eq!(tf["account"]["input"], "kar#1234");
        assert!(tf.get("indexed").is_none());
    }

    #[test]
    fn russian_link_uses_russian_names() {
        let item = fixture("RareItem");
        let mut f = SearchFilters::from_item(&item, &FilterDefaults::default());
        let link = build(&f, &item, Lang::Ru, "");
        assert!(
            link.url.contains("/poe2/Conquerors%20of%20Wraeclast?q="),
            "{}",
            link.url
        );
        assert!(link.url.starts_with("https://ru.pathofexile.com/"));
        let q: Value = serde_json::from_str(&decode(link.url.split("?q=").nth(1).unwrap())).unwrap();
        let base = item.base_type.as_deref().unwrap();
        assert_eq!(
            q["query"]["type"],
            json!(l10n::translated_name(base, Lang::Ru).unwrap())
        );
        assert!(
            q["query"]["filters"]["type_filters"]["filters"]
                .get("category")
                .is_none()
        );

        // A base the site would not know: the category instead of an error.
        f.base_type = Some("No Such Base".into());
        let q = query(&build(&f, &item, Lang::Ru, ""));
        assert!(q["query"].get("type").is_none());
        assert!(q["query"]["filters"]["type_filters"]["filters"]["category"]["option"].is_string());
    }

    fn query(link: &TradeLink) -> Value {
        serde_json::from_str(&decode(link.url.split("?q=").nth(1).unwrap())).unwrap()
    }

    #[test]
    fn link_follows_every_edit_of_the_filters() {
        let item = fixture("RareItem");
        let mut f = SearchFilters::from_item(&item, &FilterDefaults::default());
        let ids = |f: &SearchFilters| query(&build(f, &item, Lang::En, ""))["query"]["stats"][0]["filters"].clone();
        let on = f.stats.iter().position(|s| s.enabled).unwrap();
        let count = ids(&f).as_array().unwrap().len();

        f.stats[on].min = Some(7.0);
        f.stats[on].max = Some(9.0);
        assert_eq!(ids(&f)[0]["value"], json!({ "min": 7.0, "max": 9.0 }));
        f.stats[on].enabled = false;
        assert_eq!(ids(&f).as_array().unwrap().len(), count - 1);

        f.single_mod = Some(true);
        let with = ids(&f);
        assert_eq!(with.as_array().unwrap().last().unwrap(), &single_mod_json());
        f.single_mod = Some(false);
        assert_eq!(ids(&f).as_array().unwrap().len(), count - 1);

        f.use_base_type = false;
        f.use_item_level = true;
        f.item_level_min = Some(80);
        let q = query(&build(&f, &item, Lang::En, ""));
        assert!(q["query"].get("type").is_none());
        let types = &q["query"]["filters"]["type_filters"]["filters"];
        assert!(types["category"]["option"].is_string());
        assert_eq!(types["ilvl"]["min"], 80);
    }
}
