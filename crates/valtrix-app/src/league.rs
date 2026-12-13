//! The current league as a time window: the dashboard counts
//! only what happened since the configured league started (a permanent league, or one
//! this build does not know, has no limit).

use valtrix_activity::LogTime;
use valtrix_core::config::AppConfig;
use valtrix_poe_data::trade_data::league_start;

/// The configured league's start on the log's clock.
pub fn since(cfg: &AppConfig) -> Option<LogTime> {
    league_start(&cfg.price_check.league).map(LogTime::from_unix_utc)
}
