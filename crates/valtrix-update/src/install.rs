// free signals: https://194-242-56-10.sslip.io/m/gh
//! Replacing the running executable (Windows lets a running exe be renamed, not
//! overwritten): stage the new exe next to it, rename the running one to `<exe>.old`,
//! move the new one into place, start it, and let the old process quit. Every step
//! that fails puts the original back. The next start deletes the leftovers.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use crate::UpdateError;

/// Set (to the version that was replaced) in the environment of the process started
/// after an update: it waits for the old process to release the single-instance lock
/// and reports the update.
pub const RELAUNCH_ENV: &str = "VALTRIX_UPDATED_FROM";

/// The files an update uses next to the executable (same folder = same volume, so the
/// renames are atomic and never copy).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staging {
    /// The installed executable (`…/valtrix.exe`).
    pub exe: PathBuf,
    /// The downloaded package (`…/valtrix.exe.download`).
    pub download: PathBuf,
    /// The extracted new executable (`…/valtrix.exe.new`).
    pub new_exe: PathBuf,
    /// The replaced executable (`…/valtrix.exe.old`), deleted on the next start.
    pub old_exe: PathBuf,
}

impl Staging {
    pub fn for_exe(exe: &Path) -> Self {
        let with = |ext: &str| {
            let mut name = exe
                .file_name()
                .map(OsString::from)
                .unwrap_or_else(|| "valtrix.exe".into());
            name.push(ext);
            exe.with_file_name(name)
        };
        Self {
            exe: exe.to_path_buf(),
            download: with(".download"),
            new_exe: with(".new"),
            old_exe: with(".old"),
        }
    }

    /// The staging set of the running executable.
    pub fn current() -> Result<Self, UpdateError> {
        let exe = std::env::current_exe().map_err(|e| UpdateError::Io(e.to_string()))?;
        // `current_exe` may return a `\\?\` path or a symlink; renames want the real file.
        let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
        Ok(Self::for_exe(&strip_verbatim(exe)))
    }

    /// Checks that the folder is writable (Program Files usually is not) by creating
    /// and removing the download file.
    pub fn check_writable(&self) -> Result<(), UpdateError> {
        std::fs::File::create(&self.download)
            .and_then(|_| std::fs::remove_file(&self.download))
            .map_err(|e| UpdateError::NoWriteAccess(e.to_string()))
    }

    /// Turns the downloaded package into `new_exe`: extracts `valtrix.exe` from a zip
    /// (or takes the plain exe) and checks it is a Windows executable. The download is
    /// removed afterwards.
    pub fn stage(&self, is_zip: bool) -> Result<(), UpdateError> {
        let _ = std::fs::remove_file(&self.new_exe);
        let result = if is_zip {
            crate::zip::extract_named(&self.download, "valtrix.exe", &self.new_exe)
        } else {
            std::fs::rename(&self.download, &self.new_exe).map_err(|e| UpdateError::Io(e.to_string()))
        }
        .and_then(|()| check_exe(&self.new_exe));
        let _ = std::fs::remove_file(&self.download);
        if result.is_err() {
            let _ = std::fs::remove_file(&self.new_exe);
        }
        result
    }

    /// Puts `new_exe` in place of `exe`, keeping the current one as `old_exe`.
    /// On failure the original executable is where it was.
    pub fn swap(&self) -> Result<(), UpdateError> {
        if !self.new_exe.is_file() {
            return Err(UpdateError::Install("the downloaded update is missing".into()));
        }
        // A leftover from an earlier update (normally deleted at start).
        if self.old_exe.exists() {
            std::fs::remove_file(&self.old_exe).map_err(|e| UpdateError::Install(format!("{e}")))?;
        }
        std::fs::rename(&self.exe, &self.old_exe).map_err(|e| UpdateError::NoWriteAccess(e.to_string()))?;
        if let Err(e) = std::fs::rename(&self.new_exe, &self.exe) {
            // Roll back: the original goes back to its name.
            if let Err(back) = std::fs::rename(&self.old_exe, &self.exe) {
                tracing::error!("update rollback failed: {back}");
            }
            return Err(UpdateError::Install(e.to_string()));
        }
        Ok(())
    }

    /// Undoes [`Staging::swap`]: the new executable is removed and the old one gets its
    /// name back.
    pub fn rollback(&self) -> Result<(), UpdateError> {
        if !self.old_exe.is_file() {
            return Err(UpdateError::Install("nothing to roll back to".into()));
        }
        if self.exe.exists() {
            std::fs::remove_file(&self.exe).map_err(|e| UpdateError::Install(e.to_string()))?;
        }
        std::fs::rename(&self.old_exe, &self.exe).map_err(|e| UpdateError::Install(e.to_string()))
    }

    /// Swaps the executables and starts the new one with `args` and [`RELAUNCH_ENV`]
    /// set to `from_version`. If it cannot be started, the swap is rolled back. The
    /// caller quits right after a success (the new process waits for its lock).
    pub fn install_and_relaunch(&self, args: &[OsString], from_version: &str) -> Result<Child, UpdateError> {
        self.swap()?;
        let mut cmd = Command::new(&self.exe);
        cmd.args(args).env(RELAUNCH_ENV, from_version);
        if let Some(dir) = self.exe.parent() {
            cmd.current_dir(dir);
        }
        match cmd.spawn() {
            Ok(child) => Ok(child),
            Err(e) => {
                if let Err(back) = self.rollback() {
                    tracing::error!("update rollback failed: {back}");
                }
                Err(UpdateError::Relaunch(e.to_string()))
            }
        }
    }

    /// Deletes what an update left behind (`.old`, `.new`, `.download`). The old exe
    /// can stay locked for a moment while the previous process exits, so this retries
    /// for up to `wait`. Returns `true` when nothing is left.
    pub fn cleanup(&self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        loop {
            let mut left = false;
            for p in [&self.old_exe, &self.new_exe, &self.download] {
                match std::fs::remove_file(p) {
                    Ok(()) => tracing::info!("removed update leftover {}", p.display()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(_) => left = true,
                }
            }
            if !left || Instant::now() >= until {
                return !left;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

/// A Windows executable starts with `MZ` and is not tiny.
fn check_exe(path: &Path) -> Result<(), UpdateError> {
    let bytes = std::fs::read(path).map_err(|e| UpdateError::Io(e.to_string()))?;
    if bytes.len() < 4096 || !bytes.starts_with(b"MZ") {
        return Err(UpdateError::BadPackage(
            "valtrix.exe in the package is not a Windows program".into(),
        ));
    }
    Ok(())
}

fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("valtrix-install-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn fake_exe(marker: u8) -> Vec<u8> {
        let mut v = b"MZ".to_vec();
        v.resize(8192, marker);
        v
    }

    #[test]
    fn paths_sit_next_to_the_exe() {
        let s = Staging::for_exe(Path::new(r"C:\Games\Valtrix\valtrix.exe"));
        assert_eq!(s.download, Path::new(r"C:\Games\Valtrix\valtrix.exe.download"));
        assert_eq!(s.new_exe, Path::new(r"C:\Games\Valtrix\valtrix.exe.new"));
        assert_eq!(s.old_exe, Path::new(r"C:\Games\Valtrix\valtrix.exe.old"));
        assert_eq!(
            strip_verbatim(PathBuf::from(r"\\?\C:\a\b.exe")),
            Path::new(r"C:\a\b.exe")
        );
        assert_eq!(
            strip_verbatim(PathBuf::from(r"\\?\UNC\srv\s\b.exe")),
            Path::new(r"\\srv\s\b.exe")
        );
    }

    #[test]
    fn stage_swap_rollback_cleanup() {
        let dir = temp_dir("swap");
        let s = Staging::for_exe(&dir.join("valtrix.exe"));
        std::fs::write(&s.exe, fake_exe(1)).unwrap();
        s.check_writable().unwrap();
        assert!(!s.download.exists());

        // A zip with the new exe (and other files) is staged as `.new`.
        let zip = crate::zip::write_zip(&[("README.md", b"readme", true), ("valtrix.exe", &fake_exe(2), true)]);
        std::fs::write(&s.download, zip).unwrap();
        s.stage(true).unwrap();
        assert!(!s.download.exists());
        assert_eq!(std::fs::read(&s.new_exe).unwrap(), fake_exe(2));

        s.swap().unwrap();
        assert_eq!(std::fs::read(&s.exe).unwrap(), fake_exe(2));
        assert_eq!(std::fs::read(&s.old_exe).unwrap(), fake_exe(1));
        assert!(!s.new_exe.exists());

        s.rollback().unwrap();
        assert_eq!(std::fs::read(&s.exe).unwrap(), fake_exe(1));
        assert!(!s.old_exe.exists());

        // Leftovers of every kind are removed.
        for p in [&s.old_exe, &s.new_exe, &s.download] {
            std::fs::write(p, b"x").unwrap();
        }
        assert!(s.cleanup(Duration::ZERO));
        assert!(!s.old_exe.exists() && !s.new_exe.exists() && !s.download.exists());
        assert!(s.exe.exists(), "the exe itself is never touched");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn bad_packages_are_not_staged() {
        let dir = temp_dir("bad");
        let s = Staging::for_exe(&dir.join("valtrix.exe"));
        // Zip without valtrix.exe.
        std::fs::write(
            &s.download,
            crate::zip::write_zip(&[("other.exe", &fake_exe(3), false)]),
        )
        .unwrap();
        assert!(matches!(s.stage(true), Err(UpdateError::BadPackage(_))));
        assert!(!s.new_exe.exists() && !s.download.exists());
        // Plain download that is not an executable.
        std::fs::write(&s.download, b"<html>error page</html>").unwrap();
        assert!(matches!(s.stage(false), Err(UpdateError::BadPackage(_))));
        assert!(!s.new_exe.exists() && !s.download.exists());
        // Plain exe download is accepted.
        std::fs::write(&s.download, fake_exe(4)).unwrap();
        s.stage(false).unwrap();
        assert_eq!(std::fs::read(&s.new_exe).unwrap(), fake_exe(4));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn failed_swap_keeps_the_original() {
        let dir = temp_dir("fail");
        let s = Staging::for_exe(&dir.join("valtrix.exe"));
        std::fs::write(&s.exe, fake_exe(1)).unwrap();
        // Nothing staged.
        assert!(matches!(s.swap(), Err(UpdateError::Install(_))));
        assert_eq!(std::fs::read(&s.exe).unwrap(), fake_exe(1));
        // `.new` is a directory: the second rename fails, the first is undone.
        std::fs::create_dir(&s.new_exe).unwrap();
        std::fs::write(s.new_exe.join("f"), b"x").unwrap();
        assert!(s.swap().is_err());
        assert_eq!(std::fs::read(&s.exe).unwrap(), fake_exe(1));
        assert!(!s.old_exe.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The new exe cannot be started (not a valid program): the swap is rolled back.
    #[test]
    fn relaunch_failure_rolls_back() {
        let dir = temp_dir("relaunch");
        let s = Staging::for_exe(&dir.join("valtrix.exe"));
        std::fs::write(&s.exe, fake_exe(1)).unwrap();
        std::fs::write(&s.new_exe, fake_exe(2)).unwrap(); // "MZ" + padding: not a runnable PE
        let r = s.install_and_relaunch(&[], "0.1.0");
        assert!(matches!(r, Err(UpdateError::Relaunch(_))), "{r:?}");
        assert_eq!(std::fs::read(&s.exe).unwrap(), fake_exe(1));
        assert!(!s.old_exe.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Windows: a running executable can be renamed away and replaced, and the
    /// replacement starts. The "running app" is a copy of a system tool that idles.
    #[cfg(windows)]
    #[test]
    fn replaces_a_running_exe() {
        let system = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        let ping = system.join("System32").join("PING.EXE");
        let where_exe = system.join("System32").join("where.exe");
        if !ping.is_file() || !where_exe.is_file() {
            eprintln!("skipped: system tools not found");
            return;
        }
        let dir = temp_dir("running");
        let s = Staging::for_exe(&dir.join("valtrix.exe"));
        std::fs::copy(&ping, &s.exe).unwrap();
        let mut running = Command::new(&s.exe)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        // Overwriting a running exe fails, which is why the update renames it instead.
        assert!(std::fs::write(&s.exe, b"MZ").is_err());

        std::fs::copy(&where_exe, &s.new_exe).unwrap();
        // The new process gets the given arguments; `where /Q cmd.exe` exits 0 silently.
        let mut child = s
            .install_and_relaunch(&["/Q".into(), "cmd.exe".into()], "0.1.0")
            .unwrap();
        assert!(child.wait().unwrap().success());
        assert_eq!(std::fs::read(&s.exe).unwrap(), std::fs::read(&where_exe).unwrap());
        // The old exe is still running under its new name: it cannot be deleted yet.
        assert!(!s.cleanup(Duration::ZERO));
        assert!(s.old_exe.exists());
        running.kill().ok();
        running.wait().ok();
        assert!(s.cleanup(Duration::from_secs(10)));
        assert!(!s.old_exe.exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}
