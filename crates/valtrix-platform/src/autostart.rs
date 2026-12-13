// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! "Start with Windows": one value under the current user's `Run` key, which Windows reads
//! at sign-in. Nothing else in the registry is touched and no rights are needed.

#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// The argument of a start by Windows: only then may the program start hidden in the
/// tray. Started by hand, it always shows its window.
pub const STARTUP_ARG: &str = "--startup";

/// True when Windows started the program at sign-in.
pub fn started_by_windows() -> bool {
    std::env::args().skip(1).any(|a| a == STARTUP_ARG)
}

/// The command Windows runs: the program's full path in quotes (it may hold spaces)
/// and [`STARTUP_ARG`].
fn command(exe: &std::path::Path) -> String {
    format!("\"{}\" {STARTUP_ARG}", exe.display())
}

/// Adds this program to the apps started at sign-in under `name`, or removes it. Called
/// with `on` at every start too, so the entry follows a program that was moved.
#[cfg(windows)]
pub fn set(name: &str, on: bool) -> std::io::Result<()> {
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
    use windows::core::HSTRING;

    let (key, name) = (HSTRING::from(RUN_KEY), HSTRING::from(name));
    let status = if on {
        let cmd: Vec<u16> = command(&std::env::current_exe()?)
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let bytes = (cmd.len() * 2) as u32;
        // SAFETY: valid NUL-terminated names; the data is `bytes` long and outlives the call.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &key,
                &name,
                REG_SZ.0,
                Some(cmd.as_ptr().cast()),
                bytes,
            )
        }
    } else {
        // SAFETY: valid NUL-terminated names.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &name) }
    };
    if status == ERROR_SUCCESS || (!on && status == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(status.0 as i32))
    }
}

#[cfg(not(windows))]
pub fn set(_name: &str, _on: bool) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_quoted() {
        let exe = std::path::Path::new(r"C:\My Apps\valtrix.exe");
        assert_eq!(command(exe), r#""C:\My Apps\valtrix.exe" --startup"#);
    }

    #[cfg(windows)]
    #[test]
    fn adds_and_removes_its_own_entry() {
        let name = format!("ValtrixTest{}", std::process::id());
        set(&name, true).unwrap();
        set(&name, true).unwrap(); // again: the entry is replaced
        set(&name, false).unwrap();
        set(&name, false).unwrap(); // already gone
    }
}
