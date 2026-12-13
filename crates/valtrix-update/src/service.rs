// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Background updater: check → (click) download, verify, extract → (click) install and
//! restart. Network work runs on its own thread; the UI polls [`Updater::status`].

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::install::Staging;
use crate::release::{Update, parse_checksum, select_update};
use crate::version::Version;
use crate::{UpdateError, net};

/// Pause between automatic checks while the app runs (the first one follows the start).
pub const CHECK_INTERVAL: Duration = Duration::from_secs(5 * 60 * 60);

pub type Waker = Arc<dyn Fn() + Send + Sync>;

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Idle,
    Checking,
    /// The newest release is not newer than this one (`None`: nothing published yet).
    UpToDate(Option<Version>),
    Available(Box<Update>),
    Downloading {
        update: Box<Update>,
        done: u64,
        total: u64,
    },
    /// Downloaded, verified and extracted next to the exe; a click installs it.
    Ready(Box<Update>),
    /// `update` is kept when the failure came after a successful check (retry / page link).
    Failed {
        error: UpdateError,
        update: Option<Box<Update>>,
    },
}

impl Status {
    /// The release this status is about, if any.
    pub fn update(&self) -> Option<&Update> {
        match self {
            Self::Available(u) | Self::Ready(u) | Self::Downloading { update: u, .. } => Some(u),
            Self::Failed { update, .. } => update.as_deref(),
            _ => None,
        }
    }

    pub fn busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Downloading { .. })
    }
}

struct Inner {
    status: Status,
    /// When GitHub was last asked since the start.
    last_check: Option<Instant>,
}

pub struct Updater {
    inner: Arc<Mutex<Inner>>,
    cancel: Arc<AtomicBool>,
    current: Version,
    waker: Waker,
}

fn lock(m: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A check that failed (no connection, rate limit) does not hide a release already found.
fn after_failed_check(error: UpdateError, known: Option<Box<Update>>) -> Status {
    match known {
        Some(u) => Status::Available(u),
        None => Status::Failed { error, update: None },
    }
}

impl Updater {
    /// `current`: the running version (`CARGO_PKG_VERSION`); `waker`: asks the UI
    /// to repaint.
    pub fn new(current: &str, waker: Waker) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                status: Status::Idle,
                last_check: None,
            })),
            cancel: Arc::new(AtomicBool::new(false)),
            current: Version::parse(current).unwrap_or(Version::new(0, 0, 0)),
            waker,
        }
    }

    pub fn current(&self) -> &Version {
        &self.current
    }

    pub fn status(&self) -> Status {
        lock(&self.inner).status.clone()
    }

    /// Time left until the next automatic check (zero: now); `None` while one runs, a
    /// download runs or an update is ready to install.
    pub fn next_check(&self) -> Option<Duration> {
        let inner = lock(&self.inner);
        if inner.status.busy() || matches!(inner.status, Status::Ready(_)) {
            return None;
        }
        Some(
            inner
                .last_check
                .map_or(Duration::ZERO, |at| CHECK_INTERVAL.saturating_sub(at.elapsed())),
        )
    }

    /// Replaces the status (developer screenshots show a fake release this way).
    pub fn set_status(&self, status: Status) {
        lock(&self.inner).status = status;
        (self.waker)();
    }

    /// Asks GitHub for the newest release on a background thread. Ignored while a
    /// check or download runs, or when an update is ready to install.
    pub fn check(&self, user_agent: &str, beta: bool) {
        let known = {
            let mut inner = lock(&self.inner);
            if inner.status.busy() || matches!(inner.status, Status::Ready(_)) {
                return;
            }
            match std::mem::replace(&mut inner.status, Status::Checking) {
                Status::Available(u) => Some(u),
                _ => None,
            }
        };
        (self.waker)();
        let (inner, waker, current, ua) = (
            self.inner.clone(),
            self.waker.clone(),
            self.current.clone(),
            user_agent.to_owned(),
        );
        let spawned = std::thread::Builder::new().name("update-check".into()).spawn(move || {
            let result = net::fetch_releases(&ua, beta);
            let mut g = lock(&inner);
            g.status = match result {
                Ok(releases) => {
                    let newest = releases
                        .iter()
                        .filter(|r| !r.draft)
                        .filter_map(|r| Version::parse(&r.tag_name))
                        .max();
                    match select_update(&releases, &current, beta) {
                        Some(u) => {
                            tracing::info!("update available: {} (running {current})", u.version);
                            Status::Available(Box::new(u))
                        }
                        None => Status::UpToDate(newest),
                    }
                }
                Err(e) => {
                    tracing::warn!("update check failed: {e}");
                    after_failed_check(e, known)
                }
            };
            // A rate-limited or failed check still counts: the automatic one does not retry
            // in a loop. A manual check is always possible.
            g.last_check = Some(Instant::now());
            drop(g);
            waker();
        });
        if spawned.is_err() {
            lock(&self.inner).status = Status::Idle;
        }
    }

    /// Downloads, verifies (size, SHA-256 when published) and extracts the available
    /// update next to the running exe, on a background thread. Nothing is installed.
    pub fn download(&self, user_agent: &str) {
        let staging = match Staging::current() {
            Ok(s) => s,
            Err(e) => return self.fail(e),
        };
        self.download_to(user_agent, staging);
    }

    /// [`Updater::download`] into an explicit staging set (tests, the install demo).
    pub fn download_to(&self, user_agent: &str, staging: Staging) {
        let update = {
            let mut inner = lock(&self.inner);
            let update = match &inner.status {
                Status::Available(u) => u.clone(),
                Status::Failed { update: Some(u), .. } => u.clone(),
                _ => return,
            };
            if update.package.is_none() {
                inner.status = Status::Failed {
                    error: UpdateError::NoAsset,
                    update: Some(update),
                };
                drop(inner);
                (self.waker)();
                return;
            }
            inner.status = Status::Downloading {
                update: update.clone(),
                done: 0,
                total: update.package.as_ref().map_or(0, |p| p.size),
            };
            update
        };
        self.cancel.store(false, Ordering::Relaxed);
        (self.waker)();
        let (inner, waker, cancel, ua) = (
            self.inner.clone(),
            self.waker.clone(),
            self.cancel.clone(),
            user_agent.to_owned(),
        );
        let spawned = std::thread::Builder::new()
            .name("update-download".into())
            .spawn(move || {
                let result = fetch_and_stage(&ua, &update, &staging, &cancel, &mut |done, total| {
                    if let Status::Downloading { done: d, total: t, .. } = &mut lock(&inner).status {
                        (*d, *t) = (done, total);
                    }
                    waker();
                });
                lock(&inner).status = match result {
                    Ok(()) => {
                        tracing::info!("update {} downloaded and verified", update.version);
                        Status::Ready(update)
                    }
                    Err(UpdateError::Cancelled) => Status::Available(update),
                    Err(e) => {
                        tracing::warn!("update download failed: {e}");
                        Status::Failed {
                            error: e,
                            update: Some(update),
                        }
                    }
                };
                waker();
            });
        if spawned.is_err() {
            self.fail(UpdateError::Io("cannot start the download thread".into()));
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Replaces the running exe with the downloaded one and starts it with `args`.
    /// On success the caller must quit promptly; on failure everything is rolled back
    /// and the status shows the error.
    pub fn install_and_relaunch(&self, args: &[std::ffi::OsString]) -> Result<(), UpdateError> {
        let Status::Ready(update) = self.status() else {
            return Err(UpdateError::Install("no downloaded update".into()));
        };
        let result = Staging::current().and_then(|s| s.install_and_relaunch(args, &self.current.to_string()));
        match result {
            Ok(_child) => {
                tracing::info!("installed {}; restarting", update.version);
                Ok(())
            }
            Err(e) => {
                tracing::error!("update install failed: {e}");
                self.set_status(Status::Failed {
                    error: e.clone(),
                    update: Some(update),
                });
                Err(e)
            }
        }
    }

    fn fail(&self, error: UpdateError) {
        let mut inner = lock(&self.inner);
        let update = inner.status.update().cloned().map(Box::new);
        inner.status = Status::Failed { error, update };
        drop(inner);
        (self.waker)();
    }
}

fn fetch_and_stage(
    ua: &str,
    update: &Update,
    staging: &Staging,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<(), UpdateError> {
    let package = update.package.as_ref().ok_or(UpdateError::NoAsset)?;
    staging.check_writable()?;
    let expected = match &update.checksum {
        Some(asset) => Some(
            parse_checksum(&net::fetch_text(ua, asset)?)
                .ok_or_else(|| UpdateError::BadResponse(format!("{} holds no SHA-256", asset.name)))?,
        ),
        None => None,
    };
    let got = net::download(ua, package, &staging.download, cancel, progress)?;
    if let Some(expected) = expected
        && expected != got
    {
        let _ = std::fs::remove_file(&staging.download);
        return Err(UpdateError::ChecksumMismatch);
    }
    staging.stage(update.package_is_zip())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn updater(tag: &str) -> (Updater, PathBuf) {
        let dir = std::env::temp_dir().join(format!("valtrix-updater-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        (Updater::new("0.1.0", Arc::new(|| {})), dir)
    }

    #[test]
    fn checks_after_start_and_then_every_five_hours() {
        let (u, dir) = updater("due");
        assert_eq!(u.current(), &Version::new(0, 1, 0));
        assert_eq!(u.next_check(), Some(Duration::ZERO), "not checked since the start");
        lock(&u.inner).last_check = Some(Instant::now());
        let wait = u.next_check().unwrap();
        assert!(wait > CHECK_INTERVAL - Duration::from_secs(60) && wait <= CHECK_INTERVAL);
        // A ready update is never replaced by a new automatic check.
        lock(&u.inner).last_check = None;
        u.set_status(Status::Ready(Box::new(fake_update(None))));
        assert_eq!(u.next_check(), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn failed_check_keeps_the_known_update() {
        let known = Box::new(fake_update(None));
        assert_eq!(
            after_failed_check(UpdateError::RateLimited, Some(known.clone())),
            Status::Available(known)
        );
        assert_eq!(
            after_failed_check(UpdateError::RateLimited, None),
            Status::Failed {
                error: UpdateError::RateLimited,
                update: None
            }
        );
    }

    fn fake_update(package: Option<crate::release::Asset>) -> Update {
        Update {
            version: Version::new(0, 2, 0),
            tag: "v0.2.0".into(),
            title: "Valtrix 0.2.0".into(),
            notes: String::new(),
            date: None,
            page_url: "https://github.com/dvxzr/poe2-valtrix/releases/tag/v0.2.0".into(),
            prerelease: false,
            package,
            checksum: None,
        }
    }

    #[test]
    fn download_without_package_fails_but_keeps_the_release() {
        let (u, dir) = updater("noasset");
        u.set_status(Status::Available(Box::new(fake_update(None))));
        u.download_to("test", Staging::for_exe(&dir.join("valtrix.exe")));
        match u.status() {
            Status::Failed {
                error: UpdateError::NoAsset,
                update: Some(up),
            } => assert_eq!(up.tag, "v0.2.0"),
            other => panic!("{other:?}"),
        }
        // Nothing to install.
        assert!(u.install_and_relaunch(&[]).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A non-GitHub download URL is refused before any connection is made.
    #[test]
    fn foreign_download_host_is_refused() {
        let (u, dir) = updater("foreign");
        let asset = crate::release::Asset {
            name: "valtrix-0.2.0-windows-x64.zip".into(),
            size: 10,
            browser_download_url: "https://example.com/valtrix.zip".into(),
        };
        u.set_status(Status::Available(Box::new(fake_update(Some(asset)))));
        u.download_to("test", Staging::for_exe(&dir.join("valtrix.exe")));
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while u.status().busy() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            matches!(
                u.status(),
                Status::Failed {
                    error: UpdateError::ForeignHost(_),
                    update: Some(_)
                }
            ),
            "{:?}",
            u.status()
        );
        assert!(!dir.join("valtrix.exe.download").exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}
