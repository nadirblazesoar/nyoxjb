//! The trade source against a local server standing in for the site: what goes out with
//! a request, what the limiter learns from the answers, and what happens to the session
//! cookie the site hands a visitor.

#[path = "support/stub_server.rs"]
mod stub_server;

use std::io::Write;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;
use stub_server::{Canned, Seen, StubServer};
use valtrix_pricecheck::market::MarketError;
use valtrix_pricecheck::ratelimit::{Endpoint, checks_available};
use valtrix_pricecheck::trade::{RatesProvider, TradeMarket};

const UA: &str = "Valtrix/test (contact: test)";
/// The value of the stand-in session cookie: must never show up outside a request.
const SECRET: &str = "0123abcd";

/// The stand-in trade API.
fn site(seen: &Seen) -> Canned {
    let limits = |c: Canned, policy: &str, rules: &str, state: &str| {
        c.header("X-Rate-Limit-Policy", policy)
            .header("X-Rate-Limit-Rules", "Ip")
            .header("X-Rate-Limit-Ip", rules)
            .header("X-Rate-Limit-Ip-State", state)
    };
    let path = seen.path.split('?').next().unwrap_or_default();
    match path {
        "/api/trade2/search/poe2/Standard" => limits(
            Canned::json(200, r#"{"id":"q1","total":2,"result":["a","b"]}"#),
            "trade-search-request-limit",
            "5:10:60,15:60:300,30:300:1800",
            "1:10:0,1:60:0,1:300:0",
        ),
        "/api/trade2/fetch/a,b" => limits(
            Canned::json(200, r#"{"result":[{"id":"a"},{"id":"b"}]}"#),
            "trade-fetch-request-limit",
            "12:4:60,16:12:60",
            "1:4:0,1:12:0",
        ),
        // An announced rule was broken: the answer says which.
        "/api/trade2/fetch/limited" => limits(
            Canned::json(429, r#"{"error":{"code":3,"message":"Rate limit exceeded"}}"#).header("Retry-After", "60"),
            "trade-fetch-request-limit",
            "12:4:60,16:12:60",
            "13:4:60,13:12:0",
        ),
        // The block the site announces nowhere: no rate-limit headers at all.
        "/api/trade2/fetch/blocked" => {
            Canned::json(429, r#"{"error":{"code":3,"message":"Rate limit exceeded"}}"#).header("Retry-After", "600")
        }
        "/api/trade2/fetch/moved" => Canned::json(302, "{}").header(
            "Location",
            &format!("http://{}/elsewhere", seen.header("host").unwrap()),
        ),
        "/api/trade2/fetch/closed" => Canned::html(503, "<html><title>Down For Maintenance</title></html>"),
        _ => Canned::json(404, r#"{"error":{"code":1,"message":"Resource not found"}}"#),
    }
}

/// The same API handing a session cookie to a visitor without one, as the site does for
/// everybody.
fn site_with_sessions(seen: &Seen) -> Canned {
    let answer = site(seen);
    if seen.header("cookie").is_some() {
        return answer;
    }
    answer
        .header(
            "Set-Cookie",
            &format!("POESESSID={SECRET}; path=/; domain=.pathofexile.com; secure; HttpOnly"),
        )
        .header("Set-Cookie", "other=1; Path=/")
}

fn market(server: &StubServer) -> TradeMarket {
    let rates: RatesProvider = Arc::new(|_| None);
    let market = TradeMarket::new(UA, rates)
        .with_api_base(&format!("{}/api/trade2", server.base))
        .with_random_spacing(Duration::ZERO, Duration::ZERO);
    market.set_league("Standard");
    market
}

/// Runs `f` and returns what it logged at info level and above.
fn logged(f: impl FnOnce()) -> String {
    #[derive(Clone, Default)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);
    impl Write for Buffer {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, f);
    String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap()
}

fn no_cancel() -> AtomicBool {
    AtomicBool::new(false)
}

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| (*s).to_owned()).collect()
}

fn cookies_sent(server: &StubServer) -> Vec<Option<String>> {
    server
        .seen()
        .iter()
        .map(|s| s.header("cookie").map(str::to_owned))
        .collect()
}

#[test]
fn a_search_and_a_fetch_go_out_as_the_api_expects() {
    let server = StubServer::start(site);
    let market = market(&server);
    let query = json!({ "query": { "status": { "option": "online" } }, "sort": { "price": "asc" } });
    let (id, total, found) = market.search_ids(&query, &no_cancel()).unwrap();
    assert_eq!((id.as_str(), total, found), ("q1", 2, ids(&["a", "b"])));
    assert_eq!(
        market.fetch_raw(&ids(&["a", "b"]), "q1", &no_cancel()).unwrap().len(),
        2
    );

    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    assert_eq!(
        (seen[0].method.as_str(), seen[0].body.as_str()),
        ("POST", query.to_string().as_str())
    );
    assert_eq!(seen[0].header("content-type"), Some("application/json"));
    assert_eq!(
        (seen[1].method.as_str(), seen[1].path.as_str()),
        ("GET", "/api/trade2/fetch/a,b?query=q1")
    );
    for s in &seen {
        assert_eq!(s.header("user-agent"), Some(UA), "the app's own name, always");
        assert_eq!(s.header("accept"), Some("application/json"));
        assert_eq!(s.header("cookie"), None, "nothing to send back: the site set nothing");
    }
    // The limiter learnt the server's rules from the headers.
    let limits = market.limits();
    assert!(
        limits.iter().all(|l| l.from_server && l.shared_left.is_none()),
        "{limits:?}"
    );
}

#[test]
fn the_sites_session_is_sent_back_and_shown_nowhere() {
    let server = StubServer::start(site_with_sessions);
    let market = market(&server);
    let query = json!({ "query": {} });
    let log = logged(|| {
        market.search_ids(&query, &no_cancel()).unwrap();
        market.fetch_raw(&ids(&["a", "b"]), "q1", &no_cancel()).unwrap();
        market.fetch_raw(&ids(&["a", "b"]), "q2", &no_cancel()).unwrap();
        // Errors and blocks do not spill it either.
        market.fetch_raw(&ids(&["nothing"]), "q1", &no_cancel()).unwrap_err();
        market.fetch_raw(&ids(&["blocked"]), "q1", &no_cancel()).unwrap_err();
    });
    let session = Some(format!("POESESSID={SECRET}; other=1"));
    assert_eq!(
        cookies_sent(&server),
        [None, session.clone(), session.clone(), session.clone(), session],
        "from the second request on"
    );
    // The log names each cookie once, at every level, and never shows a value.
    assert_eq!(log.matches("set the cookie POESESSID").count(), 1, "{log}");
    assert_eq!(log.matches("set the cookie other").count(), 1, "{log}");
    assert!(!log.contains(SECRET), "{log}");
    assert!(!format!("{:?}", market.limits()).contains(SECRET));

    // A new run of the app starts without it: nothing was kept anywhere.
    let again = self::market(&server);
    again.search_ids(&query, &no_cancel()).unwrap();
    assert_eq!(cookies_sent(&server).last().unwrap(), &None);
}

#[test]
fn a_redirect_is_not_followed() {
    let server = StubServer::start(site_with_sessions);
    let market = market(&server);
    market.search_ids(&json!({ "query": {} }), &no_cancel()).unwrap();
    let err = market.fetch_raw(&ids(&["moved"]), "q1", &no_cancel()).unwrap_err();
    assert!(matches!(&err, MarketError::Network(m) if m == "HTTP 302"), "{err:?}");
    let paths: Vec<String> = server.seen().iter().map(|s| s.path.clone()).collect();
    assert_eq!(
        paths,
        ["/api/trade2/search/poe2/Standard", "/api/trade2/fetch/moved?query=q1"],
        "the cookie went to the API and nowhere else"
    );
}

#[test]
fn an_announced_limit_pauses_its_endpoint_only() {
    let server = StubServer::start(site);
    let market = market(&server);
    let log = logged(|| {
        let err = market.fetch_raw(&ids(&["limited"]), "q1", &no_cancel()).unwrap_err();
        assert!(
            matches!(err, MarketError::RateLimited { retry_after_secs: 60 }),
            "{err:?}"
        );
    });
    assert!(
        log.contains("trade API rate limited (Fetch): retry-after Some(60), waiting 60s; headers: x-rate-limit-"),
        "{log}"
    );
    assert!(!log.contains("outside the announced limits"), "{log}");
    let [search, fetch] = market.limits();
    assert_eq!((search.endpoint, fetch.endpoint), (Endpoint::Search, Endpoint::Fetch));
    assert!(search.blocked_for.is_zero() && !fetch.blocked_for.is_zero());
    assert!(search.shared_left.is_none() && fetch.shared_left.is_none());
    // Not asked again while it is paused.
    let err = market.fetch_raw(&ids(&["a", "b"]), "q1", &no_cancel()).unwrap_err();
    assert!(matches!(err, MarketError::RateLimited { .. }), "{err:?}");
    assert_eq!(server.seen().len(), 1);
}

#[test]
fn an_unannounced_block_brings_the_shared_limit() {
    let server = StubServer::start(site);
    let market = market(&server);
    market.search_ids(&json!({ "query": {} }), &no_cancel()).unwrap();
    let log = logged(|| {
        let err = market.fetch_raw(&ids(&["blocked"]), "q1", &no_cancel()).unwrap_err();
        assert!(
            matches!(err, MarketError::RateLimited { retry_after_secs: 600 }),
            "{err:?}"
        );
    });
    assert!(
        log.contains("retry-after Some(600), waiting 600s; headers: none"),
        "{log}"
    );
    assert!(
        log.contains("a block outside the announced limits; at most 28 requests per 300s until restart"),
        "{log}"
    );
    // Two requests are counted against the 28, for both endpoints alike.
    let limits = market.limits();
    assert!(limits.iter().all(|l| l.shared_left == Some(26)), "{limits:?}");
    assert_eq!(checks_available(&limits), 0, "the fetch endpoint is paused");
}

#[test]
fn a_maintenance_page_and_an_api_error_are_told_apart() {
    let server = StubServer::start(site);
    let market = market(&server);
    let err = market.fetch_raw(&ids(&["closed"]), "q1", &no_cancel()).unwrap_err();
    assert!(matches!(err, MarketError::Maintenance), "{err:?}");
    let err = market.fetch_raw(&ids(&["nothing"]), "q1", &no_cancel()).unwrap_err();
    assert!(
        matches!(&err, MarketError::BadResponse(m) if m == "Resource not found"),
        "{err:?}"
    );
    assert_eq!(server.seen().len(), 2);
}
