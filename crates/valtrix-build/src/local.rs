//! Builds saved by Path of Building (PoE 2) on this PC.
//!
//! Path of Building keeps its user data in `<Documents>/Path of Building (PoE2)/`
//! (`Main.lua`: `GetUserPath() .. "/Path of Building (PoE2)/"`) and saves builds as
//! XML files under `Builds/` there, in sub-folders if the user made any; the folder
//! can be changed in its options (`<Misc buildPath="…">` in `Settings.xml`). Files are
//! read only when the user opens the list or clicks Refresh.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Folder name Path of Building (PoE 2) uses under Documents.
pub const POB_USER_FOLDER: &str = "Path of Building (PoE2)";

/// Builds deeper than this many sub-folders are not listed.
const MAX_DEPTH: usize = 4;
/// At most this many builds are listed.
const MAX_FILES: usize = 400;

#[derive(Debug, Clone, PartialEq)]
pub struct LocalBuild {
    pub path: PathBuf,
    /// File name without `.xml`.
    pub name: String,
    /// Sub-folder relative to the builds folder (`Leveling/Old`), empty at the top.
    pub folder: String,
    pub modified: Option<SystemTime>,
    /// Ascendancy (or class) and level from the file's `<Build>` element.
    pub class: String,
    pub level: u32,
}

/// Path of Building's builds folder: its custom `buildPath` setting, else
/// `<Documents>/Path of Building (PoE2)/Builds`.
pub fn default_builds_dir() -> Option<PathBuf> {
    let user = directories::UserDirs::new()?.document_dir()?.join(POB_USER_FOLDER);
    if let Ok(text) = std::fs::read_to_string(user.join("Settings.xml"))
        && let Some(p) = custom_build_path(&text)
    {
        return Some(p);
    }
    Some(user.join("Builds"))
}

/// `<Misc buildPath="…">` from Path of Building's `Settings.xml`.
fn custom_build_path(settings_xml: &str) -> Option<PathBuf> {
    let opts = roxmltree::ParsingOptions {
        allow_dtd: false,
        ..Default::default()
    };
    let doc = roxmltree::Document::parse_with_options(settings_xml, opts).ok()?;
    let p = doc
        .descendants()
        .find(|n| n.has_tag_name("Misc"))?
        .attribute("buildPath")?
        .trim();
    (!p.is_empty()).then(|| PathBuf::from(p))
}

/// Lists the builds in `dir` (recursively), newest first.
pub fn scan(dir: &Path) -> std::io::Result<Vec<LocalBuild>> {
    let mut out = Vec::new();
    std::fs::read_dir(dir)?;
    walk(dir, dir, 0, &mut out);
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
    Ok(out)
}

fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<LocalBuild>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if out.len() >= MAX_FILES {
            return;
        }
        let path = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if depth < MAX_DEPTH {
                walk(root, &path, depth + 1, out);
            }
            continue;
        }
        if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("xml")) {
            continue;
        }
        let (class, level) = read_header(&path).unwrap_or_default();
        let folder = path
            .parent()
            .and_then(|p| p.strip_prefix(root).ok())
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        out.push(LocalBuild {
            name: path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            folder,
            modified: e.metadata().and_then(|m| m.modified()).ok(),
            class,
            level,
            path,
        });
    }
}

/// Class and level from the `<Build …>` start tag (only the file's head is read).
fn read_header(path: &Path) -> Option<(String, u32)> {
    use std::io::Read;
    let mut head = vec![0u8; 4096];
    let n = std::fs::File::open(path).ok()?.read(&mut head).ok()?;
    let text = String::from_utf8_lossy(&head[..n]);
    if !text.contains("<PathOfBuilding2") {
        return None;
    }
    let start = text.find("<Build ")?;
    let tag = &text[start..start + text[start..].find('>')?];
    let attr = |name: &str| -> Option<String> {
        let key = format!(" {name}=\"");
        let i = tag.find(&key)? + key.len();
        Some(tag[i..i + tag[i..].find('"')?].to_owned())
    };
    let asc = attr("ascendClassName").filter(|a| !a.is_empty() && a != "None");
    let class = asc.or_else(|| attr("className")).unwrap_or_default();
    let level = attr("level").and_then(|l| l.parse().ok()).unwrap_or(0);
    Some((class, level))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_folder() {
        let dir = std::env::temp_dir().join(format!("valtrix-pob-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Leveling")).unwrap();
        let xml = |cls: &str, asc: &str, lvl: u32| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<PathOfBuilding2>\n\t<Build ascendClassName=\"{asc}\" className=\"{cls}\" level=\"{lvl}\" mainSocketGroup=\"1\">\n\t</Build>\n</PathOfBuilding2>"
            )
        };
        std::fs::write(dir.join("Main.xml"), xml("Shadow", "Assassin", 63)).unwrap();
        std::fs::write(dir.join("Leveling").join("Start.xml"), xml("Witch", "None", 12)).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let list = scan(&dir).unwrap();
        assert_eq!(list.len(), 2);
        let main = list.iter().find(|b| b.name == "Main").unwrap();
        assert_eq!(
            (main.class.as_str(), main.level, main.folder.as_str()),
            ("Assassin", 63, "")
        );
        let lv = list.iter().find(|b| b.name == "Start").unwrap();
        assert_eq!(
            (lv.class.as_str(), lv.level, lv.folder.as_str()),
            ("Witch", 12, "Leveling")
        );
        assert!(scan(&dir.join("missing")).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn settings_build_path() {
        let s = r#"<?xml version="1.0"?><PathOfBuilding2><Misc buildSortMode="NAME" buildPath="D:/PoB/Builds/"/></PathOfBuilding2>"#;
        assert_eq!(custom_build_path(s), Some(PathBuf::from("D:/PoB/Builds/")));
        assert_eq!(custom_build_path("<PathOfBuilding2><Misc/></PathOfBuilding2>"), None);
    }
}
