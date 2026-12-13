//! Official trade site (`/api/trade2`) as a market source.
//!
//! Account-safety rules:
//! * no login: requests are anonymous. The cookies the site itself sets for a visitor
//!   who is not logged in are sent back from memory and gone when the app closes (see
//!   the `cookies` module); nothing comes from the user's browser;
//! * an honest User-Agent with a contact link;
//! * every request goes through [`RateLimiter`], which follows GGG's announced limits
//!   with headroom and never retries a 429 on its own;
//! * a refused request (protection challenge, 403) is reported, never worked around;
//! * identical searches within a few minutes are answered from memory.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use valtrix_poe_data::modline::parse_mod_line;
use valtrix_poe_data::trade_data;

use crate::cookies::CookieJar;
use crate::currency::{Currency, Price, Rates};
use crate::filters::ListingStatus;
use crate::market::{Listing, ListingStat, MarketError, MarketSource, MoreListings, SearchQuery, SearchResponse};
use crate::ratelimit::{Endpoint, RateLimiter};
use crate::trade_url::{add_props, encode, indexed_option, set_filter, single_mod_json, stat_filter_json, total_json};

const API: &str = "https://www.pathofexile.com/api/trade2";
const SITE: &str = "https://www.pathofexile.com/trade2/search/poe2";
/// The fetch endpoint takes at most this many ids per request.
const FETCH_CHUNK: usize = 10;
/// Gap between two trade requests (random in this range), even when the rules allow more.
const MIN_GAP: Duration = Duration::from_millis(350);
const MAX_GAP: Duration = Duration::from_millis(700);
/// The connection is kept this long, so checks in a row do not open a new one each.
const KEEP_CONNECTION: Duration = Duration::from_secs(60);
/// Wait before each wider ladder step. The first step's listings are on screen by
/// then, so the estimate can take a little longer and the request rate stays low.
const STEP_PAUSE: Duration = Duration::from_millis(1500);
/// Same search again within this time → no new requests.
const CACHE_TTL: Duration = Duration::from_secs(300);
/// Longer waits are reported to the user instead of silently blocking a check.
const MAX_LIMIT_WAIT: Duration = Duration::from_secs(20);
/// How long a check waits for currency rates on first use.
const RATES_WAIT: Duration = Duration::from_secs(15);

/// Supplies exchange rates for a league (e.g. from poe.ninja); `None` while loading.
pub type RatesProvider = Arc<dyn Fn(&str) -> Option<Rates> + Send + Sync>;

pub struct TradeMarket {
    agent: ureq::Agent,
    /// The site's cookies for this run of the app. In memory only.
    cookies: CookieJar,
    api: String,
    limiter: RateLimiter,
    league: Mutex<String>,
    rates: RatesProvider,
    cache: Mutex<HashMap<String, (Instant, SearchResponse)>>,
    max_wait: Duration,
    /// A search's listings are fetched right after it, as the trade site itself does.
    fetch_at_once: bool,
    /// Held for a whole request: one request in flight at a time, so every request sees
    /// the rate-limit state from the previous response.
    in_flight: Mutex<()>,
}

impl TradeMarket {
    pub fn new(user_agent: &str, rates: RatesProvider) -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .user_agent(user_agent)
            .max_idle_age(KEEP_CONNECTION)
            .http_status_as_error(false)
            // The API does not redirect; a cookie must never follow one to another address.
            .max_redirects(0)
            .build()
            .into();
        let mut market = Self {
            agent,
            cookies: CookieJar::default(),
            api: API.to_owned(),
            limiter: RateLimiter::new(),
            league: Mutex::new(trade_data::latest_league().id.to_owned()),
            rates,
            cache: Mutex::new(HashMap::new()),
            max_wait: MAX_LIMIT_WAIT,
            fetch_at_once: false,
            in_flight: Mutex::new(()),
        }
        // A small random gap between checks on top of GGG's rules: no bursts.
        .with_random_spacing(MIN_GAP, MAX_GAP);
        market.fetch_at_once = true;
        market
    }

    /// Tests and dev tools: a local stand-in for the trade API (`http://127.0.0.1:port/api/trade2`).
    pub fn with_api_base(mut self, base: &str) -> Self {
        self.api = base.trim_end_matches('/').to_owned();
        self
    }

    /// Batch tools: space requests further apart than GGG's rules require.
    pub fn with_pacing(self, search: Duration, fetch: Duration) -> Self {
        self.limiter.set_min_interval(Endpoint::Search, search);
        self.limiter.set_min_interval(Endpoint::Fetch, fetch);
        self
    }

    /// Batch tools: a random gap in `min..=max` before every request (search or fetch).
    pub fn with_random_spacing(mut self, min: Duration, max: Duration) -> Self {
        self.limiter.set_random_spacing(min, max);
        self.fetch_at_once = false;
        self
    }

    /// Batch tools may wait out long rate-limit windows instead of failing.
    pub fn with_max_wait(mut self, max_wait: Duration) -> Self {
        self.max_wait = max_wait;
        self
    }

    /// Raw search: `(query id, total, listing ids)` for a full search body.
    pub fn search_ids(&self, body: &Value, cancel: &AtomicBool) -> Result<(String, usize, Vec<String>), MarketError> {
        let url = format!("{}/search/poe2/{}", self.api, encode(&self.league()));
        let text = self.request(Endpoint::Search, &url, Some(&body.to_string()), cancel)?;
        let found: Value = serde_json::from_str(&text).map_err(|e| MarketError::BadResponse(e.to_string()))?;
        let ids = found["result"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default();
        Ok((
            found["id"].as_str().unwrap_or_default().to_owned(),
            found["total"].as_u64().unwrap_or(0) as usize,
            ids,
        ))
    }

    /// Raw fetch of up to 10 listings (JSON objects as the API returns them).
    pub fn fetch_raw(&self, ids: &[String], query_id: &str, cancel: &AtomicBool) -> Result<Vec<Value>, MarketError> {
        let url = format!("{}/fetch/{}?query={}", self.api, ids.join(","), encode(query_id));
        let text = self.request(Endpoint::Fetch, &url, None, cancel)?;
        let v: Value = serde_json::from_str(&text).map_err(|e| MarketError::BadResponse(e.to_string()))?;
        Ok(v["result"].as_array().cloned().unwrap_or_default())
    }

    /// How full the search and fetch limits are right now.
    pub fn limits(&self) -> [crate::ratelimit::LimitState; 2] {
        let now = Instant::now();
        [
            self.limiter.snapshot(Endpoint::Search, now),
            self.limiter.snapshot(Endpoint::Fetch, now),
        ]
    }

    /// Configured league id ("" = latest challenge league).
    pub fn set_league(&self, configured: &str) {
        let id = trade_data::resolve_league(configured).to_owned();
        *self.league.lock().unwrap_or_else(|e| e.into_inner()) = id;
    }

    fn league(&self) -> String {
        self.league.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Fetches the first ten of `more`; returns them and the ids still left.
    fn fetch_chunk(
        &self,
        q: &SearchQuery,
        more: &MoreListings,
        cancel: &AtomicBool,
    ) -> Result<(Vec<Listing>, Option<MoreListings>), MarketError> {
        let n = more.ids.len().min(FETCH_CHUNK);
        let url = format!(
            "{}/fetch/{}?query={}",
            self.api,
            more.ids[..n].join(","),
            encode(&more.query_id)
        );
        let text = self.request(Endpoint::Fetch, &url, None, cancel)?;
        let listings = parse_fetch(&text, &StatMap::new(q), unix_now())?;
        let rest = (more.ids.len() > n).then(|| MoreListings {
            query_id: more.query_id.clone(),
            ids: more.ids[n..].to_vec(),
        });
        Ok((listings, rest))
    }

    /// One HTTP exchange through the limiter. `body`: JSON for POST, `None` for GET.
    fn request(
        &self,
        endpoint: Endpoint,
        url: &str,
        body: Option<&str>,
        cancel: &AtomicBool,
    ) -> Result<String, MarketError> {
        let _one_at_a_time = self.in_flight.lock().unwrap_or_else(|e| e.into_inner());
        let asked = Instant::now();
        self.limiter.acquire(endpoint, cancel, self.max_wait)?;
        let sent_at = Instant::now();
        let cookies = self.cookies.header();
        let sent = match body {
            Some(b) => {
                let mut req = self
                    .agent
                    .post(url)
                    .header("Content-Type", "application/json")
                    .header("Accept", "application/json");
                if let Some(c) = &cookies {
                    req = req.header("Cookie", c);
                }
                req.send(b)
            }
            None => {
                let mut req = self.agent.get(url).header("Accept", "application/json");
                if let Some(c) = &cookies {
                    req = req.header("Cookie", c);
                }
                req.call()
            }
        };
        let mut resp = sent.map_err(|e| MarketError::Network(e.to_string()))?;
        let headers = resp.headers().clone();
        // Names only in the log: a cookie's value goes back to the site and nowhere else.
        for set in headers.get_all("set-cookie").iter().filter_map(|v| v.to_str().ok()) {
            if let Some(name) = self.cookies.absorb(set) {
                tracing::info!("the trade site set the cookie {name}: kept in memory until the app closes");
            }
        }
        let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).map(str::to_owned);
        let status = resp.status().as_u16();
        tracing::debug!(
            ?endpoint,
            status,
            rules = header("x-rate-limit-ip").unwrap_or_default(),
            state = header("x-rate-limit-ip-state").unwrap_or_default(),
            "trade response"
        );
        self.limiter.update(endpoint, header);
        let text = resp
            .body_mut()
            .with_config()
            .limit(8 << 20)
            .read_to_string()
            .map_err(|e| MarketError::Network(e.to_string()))?;
        // Where a check's time goes: the limiter's wait and the site's answer.
        tracing::info!(
            "trade API {endpoint:?}: HTTP {status} in {} ms, after {} ms of waiting",
            sent_at.elapsed().as_millis(),
            (sent_at - asked).as_millis()
        );
        if !(200..=299).contains(&status) && is_maintenance_page(&text) {
            tracing::warn!("trade site is down for maintenance (HTTP {status})");
            return Err(MarketError::Maintenance);
        }
        match status {
            200..=299 => Ok(text),
            429 => {
                let retry = header("retry-after").and_then(|v| v.trim().parse::<u64>().ok());
                let secs = self.limiter.penalise(endpoint, retry);
                // Every rate-limit header the answer had, to see which rule was hit.
                let limits: Vec<String> = headers
                    .iter()
                    .filter(|(k, _)| k.as_str().starts_with("x-rate-limit"))
                    .map(|(k, v)| format!("{k}: {}", v.to_str().unwrap_or("?")))
                    .collect();
                tracing::warn!(
                    "trade API rate limited ({endpoint:?}): retry-after {retry:?}, waiting {secs}s; headers: {}",
                    if limits.is_empty() {
                        "none".to_owned()
                    } else {
                        limits.join("; ")
                    }
                );
                if limits.is_empty() {
                    // Not one of the announced rules: the block for clients the site
                    // does not take for a visitor. It should not come with the session
                    // cookie sent back; if it does, stay well below where it struck.
                    let (max, window) = self.limiter.caution();
                    tracing::warn!(
                        "trade API: a block outside the announced limits; at most {max} requests per {}s until restart",
                        window.as_secs()
                    );
                }
                Err(MarketError::RateLimited { retry_after_secs: secs })
            }
            400 | 404 => Err(MarketError::BadResponse(
                api_error(&text).unwrap_or_else(|| format!("HTTP {status}")),
            )),
            401 | 403 | 503 if !text.trim_start().starts_with('{') => {
                tracing::warn!("trade API refused the request: HTTP {status}");
                Err(MarketError::Blocked(format!("HTTP {status}")))
            }
            500..=599 => {
                tracing::warn!(
                    "trade site server error: HTTP {status} {}",
                    api_error(&text).unwrap_or_default()
                );
                Err(MarketError::ServerError(status))
            }
            _ => Err(MarketError::Network(
                api_error(&text).unwrap_or_else(|| format!("HTTP {status}")),
            )),
        }
    }
}

/// GGG's "Down For Maintenance" page (HTML, not an API error).
fn is_maintenance_page(text: &str) -> bool {
    let head = text.trim_start();
    !head.starts_with('{') && head.to_ascii_lowercase().contains("maintenance")
}

impl MarketSource for TradeMarket {
    fn name(&self) -> &str {
        "Trade"
    }

    fn is_demo(&self) -> bool {
        false
    }

    fn step_pause(&self) -> Duration {
        STEP_PAUSE
    }

    fn spare_search(&self) -> bool {
        self.limiter.spare(Endpoint::Search, std::time::Instant::now())
    }

    fn spare_fetch(&self) -> bool {
        self.limiter.spare(Endpoint::Fetch, std::time::Instant::now())
    }

    fn fetch_more(
        &self,
        q: &SearchQuery,
        more: &MoreListings,
        cancel: &AtomicBool,
    ) -> Result<(Vec<Listing>, Option<MoreListings>), MarketError> {
        self.fetch_chunk(q, more, cancel)
    }

    fn rates(&self) -> Result<Rates, MarketError> {
        let league = self.league();
        let started = Instant::now();
        loop {
            if let Some(r) = (self.rates)(&league) {
                return Ok(r);
            }
            if started.elapsed() > RATES_WAIT {
                return Err(MarketError::NoRates);
            }
            // Short: on the first check after start this wait is a part of its time.
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn search(&self, q: &SearchQuery, cancel: &AtomicBool) -> Result<SearchResponse, MarketError> {
        let league = self.league();
        let body = api_query(q).to_string();
        let key = format!("{league}\n{}\n{body}", q.limit);
        if let Some((at, cached)) = self.cache.lock().unwrap_or_else(|e| e.into_inner()).get(&key)
            && at.elapsed() < CACHE_TTL
        {
            return Ok(cached.clone());
        }

        let url = format!("{}/search/poe2/{}", self.api, encode(&league));
        let text = self.request(Endpoint::Search, &url, Some(&body), cancel)?;
        let found: Value = serde_json::from_str(&text).map_err(|e| MarketError::BadResponse(e.to_string()))?;
        let id = found["id"].as_str().unwrap_or_default().to_owned();
        let total = found["total"].as_u64().unwrap_or(0) as usize;
        let ids: Vec<&str> = found["result"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).take(q.limit).collect())
            .unwrap_or_default();

        // The first ten now; the rest only when asked for (one fetch per check, as the
        // trade site itself does).
        let more = MoreListings {
            query_id: id.clone(),
            ids: ids.iter().map(|s| (*s).to_owned()).collect(),
        };
        let (listings, more) = if more.ids.is_empty() {
            (Vec::new(), None)
        } else {
            if self.fetch_at_once {
                self.limiter.skip_gap();
            }
            self.fetch_chunk(q, &more, cancel)?
        };
        let resp = SearchResponse {
            total,
            listings,
            web_url: (!id.is_empty()).then(|| format!("{SITE}/{}/{id}", encode(&league))),
            more,
        };
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.retain(|_, (at, _)| at.elapsed() < CACHE_TTL);
        cache.insert(key, (Instant::now(), resp.clone()));
        Ok(resp)
    }
}

/// `{"error":{"code":2,"message":"Unknown stat provided"}}` → the message.
fn api_error(text: &str) -> Option<String> {
    let v: Value = serde_json::from_str(text).ok()?;
    v["error"]["message"].as_str().map(str::to_owned)
}

/// Search body for one ladder step.
pub(crate) fn api_query(q: &SearchQuery) -> Value {
    let category = q.item_class.as_deref().and_then(trade_data::category_for_class);
    let local = trade_data::has_local_stats(category);
    let to_json = |list: &[crate::market::StatQuery]| -> Vec<Value> {
        list.iter()
            .filter_map(|s| stat_filter_json(&s.template, s.kind, local, s.min, s.max))
            .collect()
    };
    let mut required = to_json(&q.stats);
    required.extend(q.totals.iter().map(total_json));
    if q.single_mod {
        required.push(single_mod_json());
    }
    let mut stat_groups = vec![json!({ "type": "and", "filters": required })];
    for g in &q.groups {
        let filters = to_json(&g.stats);
        // Stats without a trade id are left out; never ask for more than remain.
        let min = g.min_count.min(filters.len());
        if min > 0 {
            stat_groups.push(json!({ "type": "count", "value": { "min": min }, "filters": filters }));
        }
    }

    let mut type_filters = serde_json::Map::new();
    if q.base_type.is_none()
        && let Some(c) = category
    {
        type_filters.insert("category".into(), json!({ "option": c }));
    }
    if let Some(r) = q.rarity.trade_id() {
        type_filters.insert("rarity".into(), json!({ "option": r }));
    }
    if let Some(ilvl) = q.item_level_min {
        type_filters.insert("ilvl".into(), json!({ "min": ilvl }));
    }
    let mut groups = serde_json::Map::new();
    groups.insert("type_filters".into(), json!({ "filters": type_filters }));
    add_props(&mut groups, q.props.iter());
    if let Some(c) = q.corrupted {
        let option = json!({ "option": if c { "true" } else { "false" } });
        set_filter(&mut groups, "misc_filters", "corrupted", option);
    }
    groups.insert(
        "trade_filters".into(),
        json!({ "filters": { "indexed": { "option": indexed_option(q.max_age_days) } } }),
    );

    let status = match q.status {
        ListingStatus::Online => "online",
        ListingStatus::InstantBuyout => "securable",
        ListingStatus::Any => "any",
    };
    let mut query = serde_json::Map::new();
    query.insert("status".into(), json!({ "option": status }));
    if let Some(b) = &q.base_type {
        query.insert("type".into(), json!(b));
    }
    if let Some(n) = &q.name {
        query.insert("name".into(), json!(n));
    }
    query.insert("stats".into(), Value::Array(stat_groups));
    query.insert("filters".into(), Value::Object(groups));
    json!({ "query": query, "sort": { "price": "asc" } })
}

/// Maps listing mods (trade stat ids) back onto the checked item's templates.
struct StatMap {
    /// `explicit.stat_123` → item template.
    by_id: HashMap<String, String>,
    /// `stat_123` → item template, when the category differs (implicit vs explicit…).
    by_number: HashMap<String, String>,
    templates: Vec<String>,
}

impl StatMap {
    fn new(q: &SearchQuery) -> Self {
        let category = q.item_class.as_deref().and_then(trade_data::category_for_class);
        let local = trade_data::has_local_stats(category);
        let mut by_id = HashMap::new();
        let mut by_number = HashMap::new();
        for (template, kind) in &q.item_stats {
            if let Some(ts) = trade_data::trade_stat(template, *kind, local) {
                if let Some((_, number)) = ts.id.split_once('.') {
                    by_number.entry(number.to_owned()).or_insert_with(|| template.clone());
                }
                by_id.entry(ts.id).or_insert_with(|| template.clone());
            }
        }
        Self {
            by_id,
            by_number,
            templates: q.item_stats.iter().map(|(t, _)| t.clone()).collect(),
        }
    }

    /// Item template for a listing mod: by trade id, else by identical text.
    fn resolve(&self, hash: Option<&str>, parsed_template: &str) -> Option<&str> {
        if let Some(h) = hash {
            let id = h.strip_prefix("stat.").unwrap_or(h);
            if let Some(t) = self.by_id.get(id) {
                return Some(t);
            }
            if let Some((_, number)) = id.split_once('.')
                && let Some(t) = self.by_number.get(number)
            {
                return Some(t);
            }
        }
        self.templates
            .iter()
            .find(|t| t.as_str() == parsed_template)
            .map(String::as_str)
    }
}

fn parse_fetch(text: &str, map: &StatMap, now_unix: i64) -> Result<Vec<Listing>, MarketError> {
    let v: Value = serde_json::from_str(text).map_err(|e| MarketError::BadResponse(e.to_string()))?;
    let Some(results) = v["result"].as_array() else {
        return Err(MarketError::BadResponse("fetch: no result array".into()));
    };
    // Entries can be null when a listing disappeared between search and fetch.
    Ok(results.iter().filter_map(|r| parse_listing(r, map, now_unix)).collect())
}

fn parse_listing(r: &Value, map: &StatMap, now_unix: i64) -> Option<Listing> {
    let listing = &r["listing"];
    let item = &r["item"];
    let price = &listing["price"];
    let currency = Currency::from_trade_id(price["currency"].as_str()?)?;
    let amount = price["amount"].as_f64().filter(|a| *a > 0.0)?;
    let indexed_hours_ago = listing["indexed"]
        .as_str()
        .and_then(parse_iso_utc)
        .map_or(0.0, |t| ((now_unix - t).max(0) as f32) / 3600.0);

    let mut stats: Vec<ListingStat> = Vec::new();
    if let Some(obj) = item.as_object() {
        for (key, mods) in obj {
            let section = key.strip_suffix("Mods").unwrap_or(key);
            if !key.ends_with("Mods") || key == "utilityMods" {
                continue;
            }
            // Implicits come with the base, runes / enchants / soul-core "Bonded:" effects
            // can be swapped: they only matter when the checked item has the same stat.
            // Otherwise they would count as "extra" mods and wrongly lower similarity.
            let core = matches!(
                key.as_str(),
                "explicitMods" | "fracturedMods" | "desecratedMods" | "craftedMods"
            );
            for (index, m) in mods.as_array().into_iter().flatten().enumerate() {
                let (desc, hash) = match m {
                    Value::String(s) => (s.as_str(), None),
                    other => (
                        other["description"].as_str().unwrap_or_default(),
                        other["hash"].as_str(),
                    ),
                };
                for (i, line) in desc.lines().enumerate() {
                    let parsed = parse_mod_line(&strip_markup(line));
                    let Some(mut value) = parsed.primary_value() else {
                        continue;
                    };
                    let resolved = map.resolve(hash.filter(|_| i == 0), &parsed.template);
                    if resolved.is_none() && (!core || parsed.template.starts_with("Bonded:")) {
                        continue;
                    }
                    let (tier, mut range) = if i == 0 {
                        mod_tier(item, section, index, m, &parsed.template)
                    } else {
                        (None, None)
                    };
                    let template = match resolved {
                        Some(t) => {
                            // "10% increased X" listed against an item with "5% reduced X".
                            if t.contains(" reduced ") != parsed.template.contains(" reduced ") {
                                value = -value;
                                range = range.map(|(a, b)| (-b, -a));
                            }
                            t.to_owned()
                        }
                        None => parsed.template.clone(),
                    };
                    if stats.iter().any(|s| s.template == template) {
                        continue;
                    }
                    let ends = match parsed.values.as_slice() {
                        [a, b] if template.contains("# to #") => Some((a.value, b.value)),
                        _ => None,
                    };
                    stats.push(ListingStat {
                        template,
                        value,
                        tier,
                        range,
                        ends,
                    });
                }
            }
        }
    }

    Some(Listing {
        id: r["id"].as_str()?.to_owned(),
        seller: listing["account"]["name"].as_str().unwrap_or("?").to_owned(),
        price: Price { amount, currency },
        indexed_hours_ago,
        online: !listing["account"]["online"].is_null() || listing["method"].as_str() == Some("psapi"),
        base_type: item["baseType"].as_str().unwrap_or_default().to_owned(),
        item_level: item["ilvl"].as_u64().map(|l| l as u32),
        quality: listing_quality(item),
        frame_type: item["frameType"].as_u64().and_then(|f| u8::try_from(f).ok()),
        stats,
    })
}

/// `{"name":"[Quality]","values":[["+20%",1]],"type":6}` → 20; 0 without the property.
fn listing_quality(item: &Value) -> u32 {
    item["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| {
            p["type"].as_u64() == Some(6)
                || p["name"]
                    .as_str()
                    .is_some_and(|n| strip_markup(n).starts_with("Quality"))
        })
        .and_then(|p| p["values"][0][0].as_str())
        .and_then(|v| v.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok())
        .unwrap_or(0)
}

/// Tier and roll range of one listing mod line.
///
/// The fetch response describes tiers in one of two shapes: inline, as
/// `explicitMods[i].mods[{tier: "P1", magnitudes: [{min, max}]}]`, or in
/// `extended.mods.<section>[k]` referenced from `extended.hashes.<section>[i]`.
/// Only a line produced by exactly one mod gets a tier (two mods adding to the same
/// stat have no single tier). The range is oriented like the parsed (positive) value.
fn mod_tier(item: &Value, section: &str, index: usize, m: &Value, template: &str) -> (Option<u32>, Option<(f64, f64)>) {
    let inline: Vec<&Value> = m["mods"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let infos: Vec<&Value> = if !inline.is_empty() {
        inline
    } else {
        let ext = &item["extended"];
        ext["hashes"][section][index][1]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|k| k.as_u64())
            .filter_map(|k| ext["mods"][section].get(k as usize))
            .collect()
    };
    let [info] = infos.as_slice() else {
        return (None, None);
    };
    let tier = info["tier"]
        .as_str()
        .and_then(|t| t.trim_start_matches(|c: char| c.is_ascii_alphabetic()).parse().ok());
    let num = |v: &Value| v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()));
    let hash = m["hash"].as_str().map(|h| h.trim_start_matches("stat."));
    let mags: Vec<(f64, f64)> = info["magnitudes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| match (g["hash"].as_str(), hash) {
            (Some(a), Some(b)) => a.trim_start_matches("stat.") == b,
            _ => true,
        })
        .filter_map(|g| {
            let (a, b) = (num(&g["min"])?.abs(), num(&g["max"])?.abs());
            Some(if a <= b { (a, b) } else { (b, a) })
        })
        .collect();
    let range = match mags.as_slice() {
        [a, b, ..] if template.contains("# to #") => Some(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)),
        [a, ..] => Some(*a),
        [] => None,
    };
    (tier, range)
}

/// Trade API mod text markup: `[Physical]` → `Physical`, `[Critical|Critical Hit]` → `Critical Hit`.
pub fn strip_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let inner = &after[..close];
        out.push_str(inner.rsplit('|').next().unwrap_or(inner));
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// `2026-12-17T09:30:05Z` → unix seconds.
pub fn parse_iso_utc(s: &str) -> Option<i64> {
    let s = s.trim().trim_end_matches('Z');
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-').map(|n| n.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time
        .split(':')
        .map(|n| n.split('.').next().and_then(|x| x.parse::<i64>().ok()));
    let (hh, mm, ss) = (t.next()??, t.next()??, t.next().flatten().unwrap_or(0));
    // Days from civil (Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// Builds rates (exalted per unit) from poe.ninja-style data: divine value of each
/// currency id plus the exalted-per-divine rate. Unknown currencies get 0 (listings
/// priced in them are skipped by the valuation).
pub fn rates_from_divine_values(ex_per_div: f64, div_value: impl Fn(&str) -> Option<f64>) -> Option<Rates> {
    if !(ex_per_div.is_finite() && ex_per_div > 0.0) {
        return None;
    }
    let mut ex_per_unit = [0.0; Currency::ALL.len()];
    for c in Currency::ALL {
        ex_per_unit[c.index()] = match c {
            Currency::Exalted => 1.0,
            Currency::Divine => ex_per_div,
            other => div_value(other.trade_id()).map_or(0.0, |d| d * ex_per_div),
        };
    }
    Some(Rates {
        ex_per_unit,
        is_demo: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::StatQuery;
    use valtrix_poe_data::ModKind;

    fn fixture(name: &str) -> String {
        let path = format!("{}/../../tests/fixtures/trade/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(path).unwrap()
    }

    fn query(item_stats: &[(&str, ModKind)]) -> SearchQuery {
        SearchQuery {
            base_type: None,
            item_class: Some("Bows".into()),
            item_level_min: Some(70),
            corrupted: Some(false),
            status: ListingStatus::InstantBuyout,
            max_age_days: 14,
            stats: vec![StatQuery {
                template: "#% increased Physical Damage".into(),
                kind: ModKind::Explicit,
                min: Some(100.0),
                max: None,
            }],
            groups: Vec::new(),
            limit: 20,
            rarity: crate::filters::RarityFilter::NonUnique,
            name: None,
            item_stats: item_stats.iter().map(|(t, k)| ((*t).to_owned(), *k)).collect(),
            single_mod: false,
            props: Vec::new(),
            totals: Vec::new(),
        }
    }

    #[test]
    fn totals_are_required_as_pseudo_stats() {
        let item = valtrix_poe_data::parse_item("Item Class: Rings\nRarity: Rare\nRune Loop\nRuby Ring\n--------\nItem Level: 79\n--------\n+60 to maximum Life\n+40 to maximum Life\n").unwrap().item;
        let mut f = crate::filters::SearchFilters::from_item(&item, &Default::default());
        f.switch_total(0, true);
        let mut q = query(&[]);
        q.stats.clear();
        q.totals = f.enabled_totals().cloned().collect();
        let sent = &api_query(&q)["query"]["stats"][0]["filters"];
        assert_eq!(sent[0]["id"], "pseudo.pseudo_total_life");
        assert_eq!(sent[0]["value"], json!({ "min": 95.0 }));
    }

    #[test]
    fn item_numbers_become_equipment_filters() {
        let mut q = query(&[]);
        assert!(api_query(&q)["query"]["filters"]["equipment_filters"].is_null());
        q.props.push(crate::filters::PropFilter {
            id: "pdps".into(),
            enabled: true,
            value: 240.0,
            min: Some(216.0),
            max: None,
        });
        let sent = api_query(&q);
        assert_eq!(
            sent["query"]["filters"]["equipment_filters"]["filters"],
            json!({ "pdps": { "min": 216.0 } })
        );
    }

    #[test]
    fn quality_comes_from_the_listing_properties() {
        let item = |p: Value| json!({ "properties": p });
        let q = json!([{ "name": "[Bow]", "values": [] }, { "name": "[Quality]", "values": [["+20%", 1]], "type": 6 }]);
        assert_eq!(listing_quality(&item(q)), 20);
        let catalyst = json!([{ "name": "[Quality] ([Fire] Modifiers)", "values": [["+12%", 1]] }]);
        assert_eq!(listing_quality(&item(catalyst)), 12);
        assert_eq!(listing_quality(&item(json!([]))), 0);
        assert_eq!(listing_quality(&json!({})), 0);
    }

    #[test]
    fn markup_is_stripped() {
        assert_eq!(
            strip_markup("Bow [Attack|Attacks] have +25% [Surpassing] chance"),
            "Bow Attacks have +25% Surpassing chance"
        );
        assert_eq!(strip_markup("no markup"), "no markup");
        assert_eq!(strip_markup("broken [tag"), "broken [tag");
    }

    #[test]
    fn iso_time() {
        assert_eq!(parse_iso_utc("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso_utc("2026-12-17T09:30:05Z"), Some(1_797_499_805));
        assert_eq!(parse_iso_utc("garbage"), None);
    }

    #[test]
    fn maintenance_page_is_recognised() {
        assert!(is_maintenance_page("<html><title>Down For Maintenance</title></html>"));
        assert!(!is_maintenance_page(r#"{"error":{"message":"maintenance"}}"#));
        assert!(!is_maintenance_page("<html>Forbidden</html>"));
    }

    #[test]
    fn a_base_is_searched_among_normal_items() {
        use crate::filters::RarityFilter;
        use valtrix_poe_data::Rarity;
        for (item, option) in [
            (Some(Rarity::Normal), Some("normal")),
            (Some(Rarity::Magic), Some("magic")),
            (Some(Rarity::Rare), Some("nonunique")),
            (Some(Rarity::Unique), Some("unique")),
            (None, None),
        ] {
            let mut q = query(&[]);
            q.rarity = RarityFilter::for_item(item.as_ref());
            let v = api_query(&q);
            let sent = &v["query"]["filters"]["type_filters"]["filters"]["rarity"]["option"];
            assert_eq!(sent.as_str(), option);
        }
    }

    #[test]
    fn search_body_uses_category_rarity_and_stat_ids() {
        let q = query(&[]);
        let v = api_query(&q);
        assert_eq!(v["query"]["status"]["option"], "securable");
        assert_eq!(v["sort"]["price"], "asc");
        let tf = &v["query"]["filters"]["type_filters"]["filters"];
        assert_eq!(tf["category"]["option"], "weapon.bow");
        assert_eq!(tf["rarity"]["option"], "nonunique");
        assert_eq!(tf["ilvl"]["min"], 70);
        assert_eq!(
            v["query"]["filters"]["misc_filters"]["filters"]["corrupted"]["option"],
            "false"
        );
        let f = &v["query"]["stats"][0]["filters"][0];
        assert!(f["id"].as_str().unwrap().starts_with("explicit.stat_"), "{f}");
        assert_eq!(f["value"]["min"], 100.0);
        assert!(v["query"].get("type").is_none());
    }

    #[test]
    fn parses_live_fetch_fixture() {
        let q = query(&[(
            "Bow Attacks have +#% Surpassing chance to fire an additional Projectile",
            ModKind::Explicit,
        )]);
        let map = StatMap::new(&q);
        let now = parse_iso_utc("2026-12-17T14:30:00Z").unwrap();
        let ls = parse_fetch(&fixture("fetch_bows.json"), &map, now).unwrap();
        assert_eq!(ls.len(), 10);
        let first = &ls[0];
        assert_eq!(first.price.currency, Currency::Transmutation);
        assert_eq!(first.price.amount, 1.0);
        assert_eq!(first.base_type, "Artillery Bow");
        assert!(matches!(first.frame_type, Some(1 | 2)), "{:?}", first.frame_type);
        assert_eq!(first.item_level, Some(47));
        assert!(first.seller.contains('#'));
        assert!(
            (first.indexed_hours_ago - 5.0).abs() < 0.01,
            "{}",
            first.indexed_hours_ago
        );
        let s = first
            .stat("Bow Attacks have +#% Surpassing chance to fire an additional Projectile")
            .expect("mapped stat");
        assert_eq!(s.value, 25.0);
        assert_eq!(s.tier, Some(4));
        assert_eq!(s.range, Some((25.0, 50.0)));
        // The base implicit is not on the checked item: not an "extra" mod.
        assert_eq!(first.stats.len(), 1, "{:?}", first.stats);
    }

    #[test]
    fn tier_from_extended_mods() {
        let item = json!({
            "explicitMods": ["Adds 10 to 20 Physical Damage", "+80 to maximum Life"],
            "extended": {
                "mods": { "explicit": [
                    { "name": "Glinting", "tier": "P3", "magnitudes": [
                        { "hash": "explicit.stat_1", "min": 8, "max": 11 },
                        { "hash": "explicit.stat_1", "min": 18, "max": 24 }
                    ] },
                    { "name": "Hale", "tier": "P5", "magnitudes": [{ "hash": "explicit.stat_2", "min": "70", "max": "84" }] },
                    { "name": "Other", "tier": "P1", "magnitudes": [] }
                ] },
                "hashes": { "explicit": [["explicit.stat_1", [0]], ["explicit.stat_2", [1, 2]]] }
            }
        });
        let adds = mod_tier(
            &item,
            "explicit",
            0,
            &item["explicitMods"][0],
            "Adds # to # Physical Damage",
        );
        assert_eq!(adds, (Some(3), Some((13.0, 17.5))));
        // Two mods feed the line: no single tier.
        let life = mod_tier(&item, "explicit", 1, &item["explicitMods"][1], "+# to maximum Life");
        assert_eq!(life, (None, None));
    }

    #[test]
    fn count_groups_reach_the_search_body() {
        let mut q = query(&[]);
        q.groups.push(crate::market::StatGroup {
            min_count: 2,
            stats: [
                "+# to maximum Life",
                "+#% to Fire Resistance",
                "+# to Unknown Gibberish",
            ]
            .iter()
            .map(|t| StatQuery {
                template: (*t).into(),
                kind: ModKind::Explicit,
                min: Some(10.0),
                max: None,
            })
            .collect(),
        });
        let v = api_query(&q);
        let groups = v["query"]["stats"].as_array().unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0]["type"], "and");
        assert_eq!(groups[1]["type"], "count");
        assert_eq!(groups[1]["value"]["min"], 2);
        assert_eq!(groups[1]["filters"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn null_entries_are_skipped() {
        let map = StatMap::new(&query(&[]));
        let ls = parse_fetch(r#"{"result":[null]}"#, &map, 0).unwrap();
        assert!(ls.is_empty());
    }

    #[test]
    fn rates_from_ninja_values() {
        let r = rates_from_divine_values(200.0, |id| match id {
            "chaos" => Some(0.04),
            "annul" => Some(0.2),
            _ => None,
        })
        .unwrap();
        assert_eq!(r.rate(Currency::Exalted), 1.0);
        assert_eq!(r.rate(Currency::Divine), 200.0);
        assert!((r.rate(Currency::Chaos) - 8.0).abs() < 1e-9);
        assert_eq!(r.rate(Currency::Mirror), 0.0);
        assert!(!r.is_demo);
        assert!(rates_from_divine_values(0.0, |_| None).is_none());
    }
}
