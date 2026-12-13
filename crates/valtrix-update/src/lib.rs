// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Self-update from the project's GitHub Releases (`dvxzr/poe2-valtrix`).
//!
//! - [`version`]: semver parsing and ordering of release tags;
//! - [`release`]: release JSON, choice of the release (stable / beta) and of the
//!   Windows asset and its `.sha256`;
//! - [`net`]: the GitHub requests (API and asset download, GitHub hosts only);
//! - [`zip`]: taking `valtrix.exe` out of the release zip;
//! - [`install`]: replacing the running exe with rollback, relaunch, leftover cleanup;
//! - [`service`]: the background [`Updater`] the app drives.
//!
//! Nothing is installed without an explicit call to [`Updater::install_and_relaunch`].

pub mod install;
pub mod net;
pub mod release;
pub mod service;
pub mod version;
pub mod zip;

pub use install::{RELAUNCH_ENV, Staging};
pub use release::{Asset, Release, Update};
pub use service::{Status, Updater};
pub use version::Version;

/// Everything that can go wrong; `Clone` so it can sit in the UI status.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UpdateError {
    /// GitHub answered 403 / 429: the anonymous API limit (60 requests an hour).
    #[error("GitHub's request limit is reached, try again later")]
    RateLimited,
    #[error("not found on GitHub")]
    NotFound,
    #[error("network error: {0}")]
    Network(String),
    #[error("GitHub answered HTTP {0}")]
    Http(u16),
    #[error("unexpected answer from GitHub: {0}")]
    BadResponse(String),
    /// A redirect or asset URL outside GitHub; never contacted.
    #[error("refused a non-GitHub address: {0}")]
    ForeignHost(String),
    #[error("the release has no Windows build")]
    NoAsset,
    #[error("download size {got} bytes, expected {expected}")]
    SizeMismatch { expected: u64, got: u64 },
    #[error("the download does not match its SHA-256 checksum")]
    ChecksumMismatch,
    #[error("bad update package: {0}")]
    BadPackage(String),
    #[error("cancelled")]
    Cancelled,
    /// The exe's folder is not writable (e.g. under Program Files).
    #[error("cannot write to the program folder: {0}")]
    NoWriteAccess(String),
    #[error("file error: {0}")]
    Io(String),
    #[error("install failed: {0}")]
    Install(String),
    #[error("could not start the new version: {0}")]
    Relaunch(String),
}
