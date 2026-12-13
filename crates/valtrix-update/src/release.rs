// free signals: https://194-242-56-10.sslip.io/m/gh
//! GitHub release JSON (`/repos/{owner}/{repo}/releases[/latest]`) and the choice of
//! the release and asset to update to.

use serde::Deserialize;

use crate::UpdateError;
use crate::version::Version;

/// The fields of a GitHub release this crate reads; everything else is ignored.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    pub html_url: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Asset {
    pub name: String,
    #[serde(default)]
    pub size: u64,
    pub browser_download_url: String,
}

/// A newer release than the running one.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    pub version: Version,
    pub tag: String,
    /// Release title (falls back to the tag).
    pub title: String,
    /// Release notes as GitHub stores them (Markdown source).
    pub notes: String,
    /// `YYYY-MM-DD` of `published_at`.
    pub date: Option<String>,
    /// The release's GitHub page.
    pub page_url: String,
    pub prerelease: bool,
    /// The Windows build to install; `None` when the release has none (the page link still works).
    pub package: Option<Asset>,
    /// `<package>.sha256`, when the release publishes one.
    pub checksum: Option<Asset>,
}

impl Update {
    /// `true` when the package is a zip (otherwise it is the plain exe).
    pub fn package_is_zip(&self) -> bool {
        self.package
            .as_ref()
            .is_some_and(|a| a.name.to_ascii_lowercase().ends_with(".zip"))
    }
}

pub fn parse_release(json: &str) -> Result<Release, UpdateError> {
    serde_json::from_str(json).map_err(|e| UpdateError::BadResponse(e.to_string()))
}

pub fn parse_releases(json: &str) -> Result<Vec<Release>, UpdateError> {
    serde_json::from_str(json).map_err(|e| UpdateError::BadResponse(e.to_string()))
}

/// The Windows build among a release's assets: `valtrix-<version>-windows-x64.zip`
/// (what the release workflow publishes), else any `valtrix*-windows-x64.zip`, else a
/// plain `valtrix*.exe`.
pub fn select_package(assets: &[Asset]) -> Option<&Asset> {
    let lower = |a: &Asset| a.name.to_ascii_lowercase();
    let usable = |a: &&Asset| a.browser_download_url.starts_with("https://");
    assets
        .iter()
        .filter(usable)
        .find(|a| {
            let n = lower(a);
            n.starts_with("valtrix") && n.ends_with("-windows-x64.zip")
        })
        .or_else(|| {
            assets.iter().filter(usable).find(|a| {
                let n = lower(a);
                n.starts_with("valtrix") && n.ends_with(".exe")
            })
        })
}

/// `<package name>.sha256` among the assets.
pub fn select_checksum<'a>(assets: &'a [Asset], package: &Asset) -> Option<&'a Asset> {
    let want = format!("{}.sha256", package.name).to_ascii_lowercase();
    assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase() == want && a.browser_download_url.starts_with("https://"))
}

/// The newest release newer than `current`, skipping drafts and, unless `beta`,
/// pre-releases (by GitHub's flag or a pre-release version). Tags that are not
/// versions are ignored.
pub fn select_update(releases: &[Release], current: &Version, beta: bool) -> Option<Update> {
    let best = releases
        .iter()
        .filter(|r| !r.draft)
        .filter_map(|r| Version::parse(&r.tag_name).map(|v| (v, r)))
        .filter(|(v, r)| beta || !(r.prerelease || v.is_prerelease()))
        .max_by(|a, b| a.0.cmp(&b.0))?;
    let (version, r) = best;
    if version <= *current {
        return None;
    }
    let package = select_package(&r.assets).cloned();
    let checksum = package.as_ref().and_then(|p| select_checksum(&r.assets, p).cloned());
    let title = r
        .name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or(&r.tag_name)
        .to_owned();
    Some(Update {
        prerelease: r.prerelease || version.is_prerelease(),
        version,
        tag: r.tag_name.clone(),
        title,
        notes: r
            .body
            .clone()
            .unwrap_or_default()
            .replace("\r\n", "\n")
            .trim()
            .to_owned(),
        date: r
            .published_at
            .as_deref()
            .filter(|d| d.len() >= 10 && d.is_char_boundary(10))
            .map(|d| d[..10].to_owned()),
        page_url: r.html_url.clone(),
        package,
        checksum,
    })
}

/// The SHA-256 in a `.sha256` file: `sha256sum` format (`<hex>  <name>`) or the bare
/// hex digest. Lower-cased.
pub fn parse_checksum(text: &str) -> Option<String> {
    let token = text.trim_start_matches('\u{feff}').split_whitespace().next()?;
    let token = token.trim_start_matches('\\');
    (token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())).then(|| token.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATEST: &str = include_str!("../tests/fixtures/release-latest.json");
    const LIST: &str = include_str!("../tests/fixtures/releases-list.json");
    const NO_ASSET: &str = include_str!("../tests/fixtures/release-no-asset.json");

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn latest_release_with_zip_and_checksum() {
        let r = parse_release(LATEST).unwrap();
        let u = select_update(std::slice::from_ref(&r), &v("0.1.0"), false).unwrap();
        assert_eq!(u.version, v("0.2.0"));
        assert_eq!(u.tag, "v0.2.0");
        assert_eq!(u.title, "Valtrix 0.2.0");
        assert_eq!(u.date.as_deref(), Some("2027-01-15"));
        assert!(u.notes.starts_with("## What's Changed\n"), "{:?}", u.notes);
        assert!(!u.notes.contains('\r'));
        let p = u.package.as_ref().unwrap();
        assert_eq!(p.name, "valtrix-0.2.0-windows-x64.zip");
        assert_eq!(p.size, 9_437_184);
        assert!(u.package_is_zip());
        assert_eq!(
            u.checksum.as_ref().unwrap().name,
            "valtrix-0.2.0-windows-x64.zip.sha256"
        );
        assert_eq!(u.page_url, "https://github.com/dvxzr/poe2-valtrix/releases/tag/v0.2.0");

        // Same or newer installed: nothing to do.
        assert_eq!(select_update(std::slice::from_ref(&r), &v("0.2.0"), false), None);
        assert_eq!(select_update(std::slice::from_ref(&r), &v("0.3.0-beta.1"), false), None);
    }

    #[test]
    fn list_skips_drafts_and_prereleases_unless_beta() {
        let list = parse_releases(LIST).unwrap();
        assert_eq!(list.len(), 5);
        // Stable channel: v0.3.0 is a draft, v0.3.0-beta.1 a pre-release, "nightly" no version.
        let stable = select_update(&list, &v("0.1.0"), false).unwrap();
        assert_eq!(stable.version, v("0.2.1"));
        assert!(!stable.prerelease);
        // Beta channel: the pre-release is newest (the draft still never counts).
        let beta = select_update(&list, &v("0.1.0"), true).unwrap();
        assert_eq!(beta.version, v("0.3.0-beta.1"));
        assert!(beta.prerelease);
        // A beta user already on the pre-release has nothing newer.
        assert_eq!(select_update(&list, &v("0.3.0-beta.1"), true), None);
        // The plain-exe fallback and a release title of only whitespace.
        assert_eq!(beta.package.as_ref().unwrap().name, "valtrix.exe");
        assert!(!beta.package_is_zip());
        assert_eq!(beta.checksum, None);
        assert_eq!(beta.title, "v0.3.0-beta.1");
    }

    #[test]
    fn release_without_windows_build() {
        let r = parse_release(NO_ASSET).unwrap();
        let u = select_update(&[r], &v("0.1.0"), false).unwrap();
        assert_eq!(u.package, None);
        assert_eq!(u.checksum, None);
        assert_eq!(u.notes, "");
        assert_eq!(u.date, None);
    }

    #[test]
    fn asset_choice() {
        let a = |name: &str| Asset {
            name: name.into(),
            size: 1,
            browser_download_url: format!("https://github.com/x/y/releases/download/v1/{name}"),
        };
        let assets = [
            a("valtrix-1.0.0-linux-x64.tar.gz"),
            a("valtrix.exe"),
            a("Valtrix-1.0.0-Windows-x64.zip"),
            a("valtrix-1.0.0-windows-x64.zip.sha256"),
        ];
        let p = select_package(&assets).unwrap();
        assert_eq!(
            p.name, "Valtrix-1.0.0-Windows-x64.zip",
            "zip preferred, case-insensitive"
        );
        assert_eq!(
            select_checksum(&assets, p).unwrap().name,
            "valtrix-1.0.0-windows-x64.zip.sha256"
        );
        let mut http = a("valtrix-1.0.0-windows-x64.zip");
        http.browser_download_url = "http://example.com/valtrix-1.0.0-windows-x64.zip".into();
        assert_eq!(select_package(&[http]), None, "plain http is never used");
        assert_eq!(select_package(&[a("source.zip")]), None);
    }

    #[test]
    fn bad_json_is_an_error() {
        assert!(matches!(parse_release("{"), Err(UpdateError::BadResponse(_))));
        assert!(matches!(
            parse_release("{\"message\":\"Not Found\"}"),
            Err(UpdateError::BadResponse(_))
        ));
    }

    #[test]
    fn checksum_files() {
        let hex = "9F86D081884C7D659A2FEAA0C55AD015A3BF4F1B2B0B822CD15D6C15B0F00A08";
        let lower = hex.to_ascii_lowercase();
        assert_eq!(parse_checksum(hex).as_deref(), Some(lower.as_str()));
        assert_eq!(
            parse_checksum(&format!("\u{feff}{lower}  valtrix-0.2.0-windows-x64.zip\r\n")).as_deref(),
            Some(lower.as_str())
        );
        assert_eq!(
            parse_checksum(&format!("{lower} *file.zip")).as_deref(),
            Some(lower.as_str())
        );
        assert_eq!(parse_checksum("abc"), None);
        assert_eq!(parse_checksum(""), None);
        assert_eq!(parse_checksum(&"z".repeat(64)), None);
    }
}
