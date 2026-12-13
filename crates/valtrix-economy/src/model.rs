// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! poe.ninja exchange overview → plain Rust data.
//!
//! Response shape (`/poe2/api/economy/exchange/current/overview?league=..&type=..`):
//! `core.rates` (exalted / chaos per divine), `lines` (prices in divines, 7-day
//! sparkline in % with `null` gaps, hourly volume in divines) and `items` (name, icon).

use std::collections::HashMap;

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq)]
pub struct EconItem {
    pub id: String,
    pub name: String,
    pub icon_url: Option<String>,
    /// Price in Divine Orbs.
    pub value_div: f64,
    /// Traded volume per hour, in Divine Orbs.
    pub volume_div: f64,
    /// Change over the last 7 days, in %.
    pub change_7d: Option<f64>,
    /// Daily % change relative to the first day (gaps where poe.ninja has no data).
    pub sparkline: Vec<Option<f64>>,
    /// The currency the item is traded for most and its price in it: what poe.ninja
    /// measured. Every other currency is this one converted at poe.ninja's rates, and
    /// the game's own market for that pair may stand elsewhere.
    pub pair: Option<(String, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Overview {
    /// Exalted Orbs per Divine Orb.
    pub ex_per_div: f64,
    /// Chaos Orbs per Divine Orb.
    pub chaos_per_div: f64,
    pub items: Vec<EconItem>,
}

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("unexpected poe.ninja response: {0}")]
    Json(#[from] serde_json::Error),
    #[error("poe.ninja response has no exchange rates")]
    NoRates,
}

#[derive(Deserialize)]
struct Raw {
    core: RawCore,
    #[serde(default)]
    lines: Vec<RawLine>,
    #[serde(default)]
    items: Vec<RawItem>,
}

#[derive(Deserialize)]
struct RawCore {
    #[serde(default)]
    items: Vec<RawItem>,
    #[serde(default)]
    rates: HashMap<String, f64>,
    #[serde(default)]
    primary: String,
}

#[derive(Deserialize)]
struct RawLine {
    id: String,
    #[serde(rename = "primaryValue", default)]
    primary_value: Option<f64>,
    #[serde(rename = "volumePrimaryValue", default)]
    volume: Option<f64>,
    #[serde(default)]
    sparkline: Option<RawSpark>,
    #[serde(rename = "maxVolumeCurrency", default)]
    pair_currency: Option<String>,
    /// Items per one unit of `pair_currency`.
    #[serde(rename = "maxVolumeRate", default)]
    pair_rate: Option<f64>,
}

#[derive(Deserialize)]
struct RawSpark {
    #[serde(rename = "totalChange", default)]
    total_change: Option<f64>,
    #[serde(default)]
    data: Vec<Option<f64>>,
}

#[derive(Deserialize, Clone)]
struct RawItem {
    id: String,
    name: String,
    #[serde(default)]
    image: Option<String>,
}

pub fn parse_overview(json: &str) -> Result<Overview, ParseError> {
    let raw: Raw = serde_json::from_str(json)?;
    if raw.core.primary != "divine" && !raw.core.primary.is_empty() {
        tracing::warn!("poe.ninja primary currency is {:?}, expected divine", raw.core.primary);
    }
    let ex_per_div = *raw.core.rates.get("exalted").ok_or(ParseError::NoRates)?;
    let chaos_per_div = raw.core.rates.get("chaos").copied().unwrap_or(f64::NAN);

    let mut meta: HashMap<&str, &RawItem> = raw.items.iter().map(|i| (i.id.as_str(), i)).collect();
    for i in &raw.core.items {
        meta.entry(i.id.as_str()).or_insert(i);
    }
    let items = raw
        .lines
        .iter()
        .filter_map(|l| {
            let m = meta.get(l.id.as_str())?;
            let value_div = l.primary_value.filter(|v| v.is_finite() && *v > 0.0)?;
            let spark = l.sparkline.as_ref();
            Some(EconItem {
                id: l.id.clone(),
                name: m.name.clone(),
                icon_url: m.image.clone(),
                value_div,
                volume_div: l.volume.unwrap_or(0.0),
                change_7d: spark.and_then(|s| s.total_change),
                sparkline: spark.map(|s| s.data.clone()).unwrap_or_default(),
                pair: l
                    .pair_currency
                    .clone()
                    .zip(l.pair_rate.filter(|r| r.is_finite() && *r > 0.0).map(|r| 1.0 / r)),
            })
        })
        .collect();
    Ok(Overview {
        ex_per_div,
        chaos_per_div,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn parses_currency_overview() {
        let o = parse_overview(&fixture("currency.json")).unwrap();
        assert!(o.ex_per_div > 1.0 && o.chaos_per_div > 1.0);
        assert!(o.items.len() > 20);
        let alch = o.items.iter().find(|i| i.id == "alch").unwrap();
        assert_eq!(alch.name, "Orb of Alchemy");
        // Traded for chaos most: its price there is the divine value at poe.ninja's rate.
        let (pair, each) = alch.pair.clone().unwrap();
        assert_eq!(pair, "chaos");
        assert!((each - alch.value_div * o.chaos_per_div).abs() < 0.001, "{each}");
        assert!(alch.icon_url.as_deref().unwrap().starts_with("https://"));
        assert!(alch.value_div > 0.0);
    }

    #[test]
    fn parses_omens_with_sparkline_gaps() {
        let o = parse_overview(&fixture("ritual.json")).unwrap();
        let omen = o.items.iter().find(|i| i.name.starts_with("Omen")).unwrap();
        assert!(!omen.sparkline.is_empty());
        assert!(o.items.iter().any(|i| i.sparkline.contains(&None)));
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_overview("{}").is_err());
        assert!(parse_overview(r#"{"core":{"rates":{}},"lines":[]}"#).is_err());
    }
}
