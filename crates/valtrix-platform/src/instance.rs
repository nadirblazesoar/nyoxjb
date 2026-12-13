//! Single running instance: a second launch brings the first window back (it may be
//! hidden in the tray) instead of starting another copy that could not register the
//! hotkey.

/// Claims the per-user instance lock. `false` when another Valtrix is already running.
/// The lock lives as long as the process.
#[cfg(windows)]
pub fn claim(name: &str) -> bool {
    use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::HSTRING;

    let name = HSTRING::from(format!("Local\\{name}"));
    // SAFETY: plain Win32 call with a valid, NUL-terminated name; the handle is
    // intentionally leaked so the mutex lives until the process exits.
    match unsafe { CreateMutexW(None, true, &name) } {
        Ok(handle) => {
            let err = unsafe { GetLastError() };
            if err == ERROR_ALREADY_EXISTS {
                // Not ours: close the extra handle, or the mutex would outlive its owner
                // and a later retry (the new process after an update) could never claim it.
                // SAFETY: closes the handle CreateMutexW just returned.
                let _ = unsafe { CloseHandle(handle) };
                return false;
            }
            true
        }
        Err(e) => {
            tracing::warn!("instance lock unavailable: {e}");
            true
        }
    }
}

/// [`claim`], retried for up to `wait` while another instance still holds the lock:
/// the process started by an update waits for the old version to exit.
pub fn claim_waiting(name: &str, wait: std::time::Duration) -> bool {
    let until = std::time::Instant::now() + wait;
    loop {
        if claim(name) {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

/// Asks the running instance to show its window (see [`listen`]).
#[cfg(windows)]
pub fn signal_show(name: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};
    use windows::core::HSTRING;

    let name = HSTRING::from(format!("Local\\{name}.Show"));
    // SAFETY: opens a named event by a valid name and signals it.
    unsafe {
        match OpenEventW(EVENT_MODIFY_STATE, false, &name) {
            Ok(h) => {
                let ok = SetEvent(h).is_ok();
                let _ = CloseHandle(h);
                ok
            }
            Err(_) => false,
        }
    }
}

/// Runs `on_show` (on a background thread) whenever another launch calls
/// [`signal_show`]. The app then shows its own window through its UI framework,
/// which keeps the framework's idea of visibility in sync.
#[cfg(windows)]
pub fn listen(name: &str, on_show: impl Fn() + Send + 'static) {
    use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
    use windows::core::HSTRING;

    let name = HSTRING::from(format!("Local\\{name}.Show"));
    // SAFETY: creates an auto-reset event with a valid name; the handle is owned by
    // the listener thread for the life of the process.
    let handle = match unsafe { CreateEventW(None, false, false, &name) } {
        Ok(h) => h.0 as usize,
        Err(e) => {
            tracing::warn!("instance show event unavailable: {e}");
            return;
        }
    };
    std::thread::Builder::new()
        .name("instance-show".into())
        .spawn(move || {
            let h = windows::Win32::Foundation::HANDLE(handle as *mut core::ffi::c_void);
            loop {
                // SAFETY: waits on the event handle created above.
                let r = unsafe { WaitForSingleObject(h, INFINITE) };
                if r.0 != 0 {
                    break;
                }
                on_show();
            }
        })
        .ok();
}

#[cfg(not(windows))]
pub fn claim(_name: &str) -> bool {
    true
}

#[cfg(not(windows))]
pub fn signal_show(_name: &str) -> bool {
    false
}

#[cfg(not(windows))]
pub fn listen(_name: &str, _on_show: impl Fn() + Send + 'static) {}
