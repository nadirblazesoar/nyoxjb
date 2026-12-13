// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Where `Client.txt` lives.
//!
//! - Steam: `<library>\steamapps\common\Path of Exile 2\logs\Client.txt` for every
//!   library listed in `<steam>\steamapps\libraryfolders.vdf`. The Steam folder comes
//!   from the registry (`HKCU\Software\Valve\Steam\SteamPath`) with the usual install
//!   folders as fallbacks.
//! - Standalone client: `C:\Program Files (x86)\Grinding Gear Games\Path of Exile 2\logs\Client.txt`
//!   (and the `Program Files` variant).
//!
//! Only file metadata is looked at here; nothing is opened.

use std::path::{Path, PathBuf};

const GAME_DIR: &str = "Path of Exile 2";

/// Every existing `Client.txt`, the most recently written first.
pub fn candidates() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for steam in steam_roots() {
        let vdf = steam.join("steamapps").join("libraryfolders.vdf");
        let mut libs = std::fs::read_to_string(&vdf)
            .map(|t| library_paths(&t))
            .unwrap_or_default();
        libs.insert(0, steam.clone());
        for lib in libs {
            dirs.push(lib.join("steamapps").join("common").join(GAME_DIR));
        }
    }
    for pf in ["C:\\Program Files (x86)", "C:\\Program Files"] {
        dirs.push(Path::new(pf).join("Grinding Gear Games").join(GAME_DIR));
    }
    let mut found: Vec<(PathBuf, Option<std::time::SystemTime>)> = Vec::new();
    for d in dirs {
        let p = d.join("logs").join("Client.txt");
        if let Ok(meta) = std::fs::metadata(&p)
            && meta.is_file()
            && !found.iter().any(|(q, _)| same_path(q, &p))
        {
            found.push((p, meta.modified().ok()));
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.1));
    found.into_iter().map(|(p, _)| p).collect()
}

/// The most recently written `Client.txt`, if any.
pub fn detect() -> Option<PathBuf> {
    candidates().into_iter().next()
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

/// Library folders from `libraryfolders.vdf` (`"path"  "D:\\SteamLibrary"`).
pub fn library_paths(vdf: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in vdf.lines() {
        let mut quoted = line.split('"').skip(1).step_by(2);
        if quoted.next().is_some_and(|k| k.eq_ignore_ascii_case("path"))
            && let Some(v) = quoted.next()
        {
            let v = v.replace("\\\\", "\\");
            if !v.is_empty() {
                out.push(PathBuf::from(v));
            }
        }
    }
    out
}

fn steam_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(p) = registry_steam_path() {
        roots.push(p);
    }
    for p in ["C:\\Program Files (x86)\\Steam", "C:\\Program Files\\Steam"] {
        let p = PathBuf::from(p);
        if !roots.iter().any(|r| same_path(r, &p)) {
            roots.push(p);
        }
    }
    roots
}

#[cfg(windows)]
fn registry_steam_path() -> Option<PathBuf> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::w;
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    // SAFETY: the buffer and its byte length are valid for the call.
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Valve\\Steam"),
            w!("SteamPath"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut len),
        )
    };
    if err.is_err() {
        return None;
    }
    let chars = (len as usize / 2).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..chars]);
    let s = s.trim_end_matches('\0').replace('/', "\\");
    (!s.is_empty()).then(|| PathBuf::from(s))
}

#[cfg(not(windows))]
fn registry_steam_path() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_library_folders() {
        let vdf = r#""libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"2694490"		"123"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
}"#;
        assert_eq!(
            library_paths(vdf),
            vec![
                PathBuf::from("C:\\Program Files (x86)\\Steam"),
                PathBuf::from("D:\\SteamLibrary")
            ]
        );
        assert!(library_paths("garbage").is_empty());
    }

    #[test]
    fn detection_does_not_panic() {
        // Machine-dependent; only checks that every result is a real file.
        for p in candidates() {
            assert!(p.is_file(), "{}", p.display());
        }
    }
}
