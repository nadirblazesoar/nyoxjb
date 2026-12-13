//! Price Checker feature logic (no UI, no platform code).
//!
//! * [`filters`] — Search Filters derived from the immutable item data.
//! * [`market`] — market source abstraction; [`trade`] is the official trade site,
//!   [`demo`] the synthetic one; [`ratelimit`] keeps trade requests within GGG limits.
//! * [`similarity`] — Similarity Engine.
//! * [`valuation`] — search ladder, robust price range, confidence.
//! * [`session`] — UI-facing session running valuations on a worker thread.

mod cookies;
pub mod currency;
pub mod demo;
pub mod filters;
pub mod market;
pub mod ratelimit;
pub mod session;
pub mod similarity;
pub mod trade;
pub mod trade_url;
pub mod valuation;
