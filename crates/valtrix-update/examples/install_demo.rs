// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! End-to-end check of the install flow without GitHub (Windows):
//!
//! ```sh
//! cargo run -p valtrix-update --example install_demo
//! ```
//!
//! 1. copies this example's exe into a temp folder as `valtrix.exe` (the "installed
//!    app") and builds a "new version" (the same exe with a marker appended) packed the
//!    way the release workflow packs it (`Compress-Archive` zip + `.sha256` file);
//! 2. starts the installed copy, which takes a single-instance lock, verifies the
//!    package checksum, extracts it next to itself, renames its own running exe to
//!    `.old`, moves the new one in place, starts it with the same arguments and exits
//!    a moment later, still holding the lock until then;
//! 3. the new process waits for the lock, deletes `valtrix.exe.old` and reports back.
//!
//! The orchestrator checks the result and removes the temp folder.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use valtrix_update::install::{RELAUNCH_ENV, Staging};
use valtrix_update::net::sha256_file;
use valtrix_update::release::parse_checksum;

const MARKER: &[u8] = b"VALTRIX-INSTALL-DEMO-NEW-BUILD";

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let result = match args.first().and_then(|a| a.to_str()) {
        Some("app") => app(&args),
        _ => orchestrate(),
    };
    if let Err(e) = result {
        eprintln!("install_demo: {e}");
        std::process::exit(1);
    }
}

fn lock_name(dir: &Path) -> String {
    format!(
        "Valtrix.InstallDemo.{}",
        dir.file_name().unwrap_or_default().to_string_lossy()
    )
}

fn has_marker(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|b| b.ends_with(MARKER))
}

/// Runs as the installed app (old process) or, after the update, as the new one.
fn app(args: &[OsString]) -> Result<(), String> {
    let dir = PathBuf::from(args.get(1).ok_or("missing folder")?);
    let staging = Staging::current().map_err(|e| e.to_string())?;
    let log = |name: &str, text: String| std::fs::write(dir.join(name), text).map_err(|e| e.to_string());

    if let Some(from) = std::env::var_os(RELAUNCH_ENV) {
        // New process: the old one still runs for a moment and holds the lock.
        let started = Instant::now();
        let busy_at_start = !valtrix_platform::instance::claim(&lock_name(&dir));
        let claimed =
            busy_at_start && valtrix_platform::instance::claim_waiting(&lock_name(&dir), Duration::from_secs(20));
        let waited = started.elapsed();
        let cleaned = staging.cleanup(Duration::from_secs(30));
        return log(
            "done.txt",
            format!(
                "from={}\nlock_busy_at_start={busy_at_start}\nclaimed_after_wait={claimed}\nwaited_ms={}\ncleanup={cleaned}\nnew_build={}\nargs={:?}\n",
                from.to_string_lossy(),
                waited.as_millis(),
                has_marker(&staging.exe),
                args,
            ),
        );
    }

    // Old process.
    if !valtrix_platform::instance::claim(&lock_name(&dir)) {
        return Err("lock already taken".into());
    }
    let pkg = dir.join("pkg").join("valtrix-9.9.9-windows-x64.zip");
    let sums = std::fs::read_to_string(dir.join("pkg").join("valtrix-9.9.9-windows-x64.zip.sha256"))
        .map_err(|e| e.to_string())?;
    let expected = parse_checksum(&sums).ok_or("bad .sha256")?;
    staging.check_writable().map_err(|e| e.to_string())?;
    // Stands in for the download: the package lands in `valtrix.exe.download`.
    std::fs::copy(&pkg, &staging.download).map_err(|e| e.to_string())?;
    let got = sha256_file(&staging.download).map_err(|e| e.to_string())?;
    if got != expected {
        return Err(format!("checksum mismatch: {got} != {expected}"));
    }
    staging.stage(true).map_err(|e| e.to_string())?;
    staging.install_and_relaunch(args, "0.0.1").map_err(|e| e.to_string())?;
    log("old.txt", "installed and relaunched\n".into())?;
    // Like the app closing its window and tray: the lock goes with the process.
    std::thread::sleep(Duration::from_millis(1500));
    Ok(())
}

fn orchestrate() -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = std::env::temp_dir().join(format!("valtrix-install-demo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let pkg_dir = dir.join("pkg");
    let content = dir.join("content");
    for d in [&pkg_dir, &content.join("licenses")] {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let installed = dir.join("valtrix.exe");
    std::fs::copy(&me, &installed).map_err(|e| e.to_string())?;

    // The "new version": same program, marker appended (PE files allow trailing data).
    let mut new_exe = std::fs::read(&me).map_err(|e| e.to_string())?;
    new_exe.extend_from_slice(MARKER);
    std::fs::write(content.join("valtrix.exe"), &new_exe).map_err(|e| e.to_string())?;
    std::fs::write(content.join("README.md"), "# Valtrix\n").map_err(|e| e.to_string())?;
    std::fs::write(content.join("licenses").join("LICENSE"), "MIT\n").map_err(|e| e.to_string())?;
    let zip = pkg_dir.join("valtrix-9.9.9-windows-x64.zip");
    let ps = format!(
        "$ErrorActionPreference='Stop'; Compress-Archive -Path '{}\\*' -DestinationPath '{}'; \
         $h=(Get-FileHash -Algorithm SHA256 '{}').Hash.ToLower(); \
         [IO.File]::WriteAllText('{}', \"$h  valtrix-9.9.9-windows-x64.zip`n\")",
        content.display(),
        zip.display(),
        zip.display(),
        pkg_dir.join("valtrix-9.9.9-windows-x64.zip.sha256").display(),
    );
    let st = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
        .status()
        .map_err(|e| e.to_string())?;
    if !st.success() {
        return Err("Compress-Archive failed".into());
    }

    println!("installed copy: {}", installed.display());
    let mut old = Command::new(&installed)
        .arg("app")
        .arg(&dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    let done = dir.join("done.txt");
    let until = Instant::now() + Duration::from_secs(60);
    while !done.exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(200));
    }
    let old_status = old.wait().map_err(|e| e.to_string())?;
    // `done.txt` may still be being written.
    std::thread::sleep(Duration::from_millis(300));
    let report = std::fs::read_to_string(&done).map_err(|e| format!("no report from the new process: {e}"))?;
    println!("old process: {old_status}");
    println!("new process report:\n{report}");

    let staging = Staging::for_exe(&installed);
    let checks = [
        ("old process exited cleanly", old_status.success()),
        ("installed exe is the new build", has_marker(&installed)),
        ("new process saw the update", report.contains("from=0.0.1")),
        ("lock was busy at start", report.contains("lock_busy_at_start=true")),
        (
            "lock claimed after the old process exited",
            report.contains("claimed_after_wait=true"),
        ),
        ("same arguments", report.contains("\"app\"")),
        (
            "leftovers removed",
            report.contains("cleanup=true") && !staging.old_exe.exists(),
        ),
        (
            "no staging files left",
            !staging.new_exe.exists() && !staging.download.exists(),
        ),
    ];
    let mut ok = true;
    for (name, pass) in checks {
        println!("{} {name}", if pass { "PASS" } else { "FAIL" });
        ok &= pass;
    }
    std::fs::remove_dir_all(&dir).ok();
    if ok { Ok(()) } else { Err("some checks failed".into()) }
}
