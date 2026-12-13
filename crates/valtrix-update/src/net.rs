// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! The only network access of the updater: GitHub's REST API for the release and the
//! release asset download (github.com, which redirects to a githubusercontent.com
//! storage host). Redirects are followed by hand so nothing outside GitHub is ever
//! contacted. No token, no telemetry.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::UpdateError;
use crate::release::{Asset, Release, parse_release, parse_releases};

pub const API_LATEST: &str = "https://api.github.com/repos/dvxzr/poe2-valtrix/releases/latest";
/// Newest releases first, including pre-releases (the beta channel).
pub const API_LIST: &str = "https://api.github.com/repos/dvxzr/poe2-valtrix/releases?per_page=15";
/// The web page that redirects to the latest stable release (`…/releases/tag/<tag>`).
/// Not part of the REST API, so GitHub's 60-requests-an-hour anonymous API limit does
/// not apply: the fallback when the API answers 403 / 429.
pub const WEB_LATEST: &str = "https://github.com/dvxzr/poe2-valtrix/releases/latest";
const WEB_DOWNLOAD: &str = "https://github.com/dvxzr/poe2-valtrix/releases/download";
const ACCEPT_JSON: &str = "application/vnd.github+json";

/// Hosts the updater may talk to (always over https).
pub fn allowed_host(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return false;
    }
    let host = authority.split(':').next().unwrap_or_default().to_ascii_lowercase();
    matches!(host.as_str(), "api.github.com" | "github.com") || host.ends_with(".githubusercontent.com")
}

fn agent(user_agent: &str, timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        // Redirects are followed in `get` after a host check.
        .max_redirects(0)
        .user_agent(user_agent)
        .build()
        .into()
}

/// GET with manual, host-checked redirects. Non-2xx answers become errors; GitHub's
/// rate limit (403 / 429) is [`UpdateError::RateLimited`].
fn get(agent: &ureq::Agent, url: &str, accept: &str) -> Result<ureq::http::Response<ureq::Body>, UpdateError> {
    let mut url = url.to_owned();
    for _ in 0..6 {
        if !allowed_host(&url) {
            return Err(UpdateError::ForeignHost(url));
        }
        let resp = agent
            .get(&url)
            .header("Accept", accept)
            .header("X-GitHub-Api-Version", "2022-11-28")
            .call()
            .map_err(|e| UpdateError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        match status {
            200..=299 => return Ok(resp),
            301 | 302 | 303 | 307 | 308 => {
                let loc = resp
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| UpdateError::BadResponse("redirect without a location".into()))?;
                url = if loc.starts_with('/') {
                    // Same-origin relative redirect.
                    let origin_end = url["https://".len()..]
                        .find('/')
                        .map_or(url.len(), |i| i + "https://".len());
                    format!("{}{loc}", &url[..origin_end])
                } else {
                    loc.to_owned()
                };
            }
            403 | 429 => return Err(UpdateError::RateLimited),
            404 => return Err(UpdateError::NotFound),
            _ => return Err(UpdateError::Http(status)),
        }
    }
    Err(UpdateError::BadResponse("too many redirects".into()))
}

/// The releases to choose from: the latest stable one, or (beta channel) the newest
/// few including pre-releases. `Ok(vec![])` when the repository has no release yet.
pub fn fetch_releases(user_agent: &str, beta: bool) -> Result<Vec<Release>, UpdateError> {
    let agent = agent(user_agent, Duration::from_secs(30));
    let url = if beta { API_LIST } else { API_LATEST };
    let mut resp = match get(&agent, url, ACCEPT_JSON) {
        Ok(r) => r,
        // `/releases/latest` is 404 while nothing is published.
        Err(UpdateError::NotFound) => return Ok(Vec::new()),
        // API limit reached (shared by everything on this IP): the latest stable release
        // from the web redirect instead (the beta channel then sees stable releases only).
        Err(UpdateError::RateLimited) => {
            tracing::info!("GitHub API rate limited; using the releases page redirect");
            return latest_from_web(&agent).map(|r| r.into_iter().collect());
        }
        Err(e) => return Err(e),
    };
    let text = resp
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| UpdateError::Network(e.to_string()))?;
    if beta {
        parse_releases(&text)
    } else {
        parse_release(&text).map(|r| vec![r])
    }
}

/// The latest stable release without the API: the tag from the redirect of
/// [`WEB_LATEST`], the asset URLs from the release workflow's fixed names. No notes or
/// sizes (the download is checked against the published SHA-256 instead).
fn latest_from_web(agent: &ureq::Agent) -> Result<Option<Release>, UpdateError> {
    let resp = agent
        .get(WEB_LATEST)
        .call()
        .map_err(|e| UpdateError::Network(e.to_string()))?;
    let status = resp.status().as_u16();
    if status == 404 {
        return Ok(None);
    }
    let location = resp
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .ok_or(UpdateError::Http(status))?;
    Ok(release_from_location(location))
}

/// `…/releases/tag/v1.2.3` → a release with the workflow's two assets. `None` when the
/// redirect does not point at a tag (no release published yet).
fn release_from_location(location: &str) -> Option<Release> {
    let tag = location
        .split("/releases/tag/")
        .nth(1)?
        .split(['?', '#'])
        .next()?
        .trim();
    if tag.is_empty() || !tag.starts_with('v') {
        return None;
    }
    let zip = format!("valtrix-{}-windows-x64.zip", &tag[1..]);
    let asset = |name: String| Asset {
        browser_download_url: format!("{WEB_DOWNLOAD}/{tag}/{name}"),
        name,
        size: 0,
    };
    Some(Release {
        tag_name: tag.to_owned(),
        name: None,
        body: None,
        html_url: format!("https://github.com/dvxzr/poe2-valtrix/releases/tag/{tag}"),
        draft: false,
        prerelease: false,
        published_at: None,
        assets: vec![asset(format!("{zip}.sha256")), asset(zip)],
    })
}

/// Downloads a small text asset (the `.sha256` file).
pub fn fetch_text(user_agent: &str, asset: &Asset) -> Result<String, UpdateError> {
    let agent = agent(user_agent, Duration::from_secs(30));
    let mut resp = get(&agent, &asset.browser_download_url, "application/octet-stream")?;
    resp.body_mut()
        .with_config()
        .limit(64 * 1024)
        .read_to_string()
        .map_err(|e| UpdateError::Network(e.to_string()))
}

/// Streams `asset` into `dest` (created or truncated), reporting `(done, total)` bytes,
/// checking `cancel` between chunks. Returns the SHA-256 (lower-case hex) of what was
/// written. On any error the partial file is removed.
pub fn download(
    user_agent: &str,
    asset: &Asset,
    dest: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<String, UpdateError> {
    let result = download_inner(user_agent, asset, dest, cancel, progress);
    if result.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    result
}

fn download_inner(
    user_agent: &str,
    asset: &Asset,
    dest: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<String, UpdateError> {
    let agent = agent(user_agent, Duration::from_secs(15 * 60));
    let mut resp = get(&agent, &asset.browser_download_url, "application/octet-stream")?;
    let total = if asset.size > 0 {
        asset.size
    } else {
        resp.headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok()?.parse().ok())
            .unwrap_or(0)
    };
    let mut file = std::fs::File::create(dest).map_err(|e| UpdateError::NoWriteAccess(e.to_string()))?;
    let mut reader = resp.body_mut().as_reader();
    copy_hashed(&mut reader, &mut file, total, cancel, progress)
}

/// Copies `src` into `dst` while hashing, with progress, cancel and the expected size
/// enforced (never more than `total` bytes when it is known, exactly `total` at the end).
pub fn copy_hashed(
    src: &mut dyn Read,
    dst: &mut dyn Write,
    total: u64,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<String, UpdateError> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    progress(0, total);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(UpdateError::Cancelled);
        }
        let n = match src.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(UpdateError::Network(e.to_string())),
        };
        done += n as u64;
        if total > 0 && done > total {
            return Err(UpdateError::SizeMismatch {
                expected: total,
                got: done,
            });
        }
        hasher.update(&buf[..n]);
        dst.write_all(&buf[..n]).map_err(|e| UpdateError::Io(e.to_string()))?;
        progress(done, total);
    }
    dst.flush().map_err(|e| UpdateError::Io(e.to_string()))?;
    if total > 0 && done != total {
        return Err(UpdateError::SizeMismatch {
            expected: total,
            got: done,
        });
    }
    Ok(hex(&hasher.finalize()))
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

/// SHA-256 of a file on disk.
pub fn sha256_file(path: &Path) -> Result<String, UpdateError> {
    let mut f = std::fs::File::open(path).map_err(|e| UpdateError::Io(e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| UpdateError::Io(e.to_string()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_from_the_latest_redirect() {
        let r = release_from_location("https://github.com/dvxzr/poe2-valtrix/releases/tag/v0.2.0").unwrap();
        assert_eq!(r.tag_name, "v0.2.0");
        let pkg = crate::release::select_package(&r.assets).unwrap();
        assert_eq!(pkg.name, "valtrix-0.2.0-windows-x64.zip");
        assert_eq!(
            pkg.browser_download_url,
            "https://github.com/dvxzr/poe2-valtrix/releases/download/v0.2.0/valtrix-0.2.0-windows-x64.zip"
        );
        assert!(crate::release::select_checksum(&r.assets, pkg).is_some());
        assert!(allowed_host(&pkg.browser_download_url));
        // No release yet: the page redirects to the releases list, not a tag.
        assert!(release_from_location("https://github.com/dvxzr/poe2-valtrix/releases").is_none());
    }

    #[test]
    fn only_github_hosts() {
        for ok in [
            API_LATEST,
            "https://github.com/dvxzr/poe2-valtrix/releases/download/v0.2.0/x.zip",
            "https://objects.githubusercontent.com/github-production-release-asset/1?x=y",
            "https://release-assets.githubusercontent.com/github-production-release-asset/1",
            "https://GitHub.com:443/x",
        ] {
            assert!(allowed_host(ok), "{ok}");
        }
        for bad in [
            "http://github.com/x",
            "https://github.com.evil.example/x",
            "https://evil.example/github.com",
            "https://githubusercontent.com.evil.example/",
            "https://user@evil.example/",
            "https://github.com@evil.example/",
            "ftp://github.com/",
            "",
        ] {
            assert!(!allowed_host(bad), "{bad}");
        }
    }

    #[test]
    fn sha256_known_answers() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn copy_enforces_size_and_reports_progress() {
        let data: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
        let never = AtomicBool::new(false);
        let mut seen = Vec::new();
        let mut out = Vec::new();
        let hash = copy_hashed(&mut &data[..], &mut out, data.len() as u64, &never, &mut |d, t| {
            seen.push((d, t))
        })
        .unwrap();
        assert_eq!(out, data);
        assert_eq!(hash, sha256_hex(&data));
        assert_eq!(seen.first(), Some(&(0, 200_000)));
        assert_eq!(seen.last(), Some(&(200_000, 200_000)));

        // Shorter or longer than announced.
        let short = copy_hashed(&mut &data[..], &mut Vec::new(), 300_000, &never, &mut |_, _| {});
        assert_eq!(
            short,
            Err(UpdateError::SizeMismatch {
                expected: 300_000,
                got: 200_000
            })
        );
        let long = copy_hashed(&mut &data[..], &mut Vec::new(), 1000, &never, &mut |_, _| {});
        assert!(matches!(long, Err(UpdateError::SizeMismatch { expected: 1000, .. })));
        // Unknown size: anything goes.
        assert!(copy_hashed(&mut &data[..], &mut Vec::new(), 0, &never, &mut |_, _| {}).is_ok());

        // Cancelled midway.
        let cancel = AtomicBool::new(false);
        let mut chunks = 0;
        let r = copy_hashed(&mut &data[..], &mut Vec::new(), 0, &cancel, &mut |_, _| {
            chunks += 1;
            if chunks == 2 {
                cancel.store(true, Ordering::Relaxed);
            }
        });
        assert_eq!(r, Err(UpdateError::Cancelled));
    }
}
