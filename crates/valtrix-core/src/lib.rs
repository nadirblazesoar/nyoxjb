// free signals: https://194-242-56-10.sslip.io/m/gh
//! Valtrix core: configuration, paths, logging and the feature registry.
//! Contains no UI and no platform code.

pub mod config;
pub mod feature;
pub mod logging;
pub mod paths;

pub const APP_NAME: &str = "Valtrix";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPOSITORY_URL: &str = "https://github.com/dvxzr/poe2-valtrix";

/// Required by GGG's third-party policy for every public tool.
pub const GGG_DISCLAIMER: &str = "This product isn't affiliated with or endorsed by Grinding Gear Games in any way.";
