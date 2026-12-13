//! The shown build: imported from a Path of Building code / build-site link, a build
//! saved by Path of Building on this PC, a passive tree link, an in-game Build Planner
//! file the user dropped (or pasted poe.ninja character JSON); decoded on a worker
//! thread and remembered on disk.
//!
//! Two kinds of import: the user's own character (saved, shown again on the next
//! start) and a temporary look at another build (`temp`), which keeps the saved one
//! untouched until the user goes back to it.
//!
//! Network: only build-site links the user pasted (`pobb.in`, `pastebin.com`), one
//! request per link, cached on disk, never retried. No other requests — in
//! particular none to poe.ninja's internal character / build endpoints. Local files
//! are read only on user action (opening the list, Refresh, a click or a drop).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

use crate::local::{self, LocalBuild};
use crate::model::{Character, parse_character};
use crate::pob::{self, Input, PobLink};
use crate::sources;

/// Where the shown build came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A Path of Building code, build-site link or pasted XML.
    PathOfBuilding,
    /// Character JSON from poe.ninja, pasted by the user.
    PoeNinja,
    /// A build file Path of Building saved on this PC.
    LocalFile,
    /// A passive tree link (tree only).
    TreeLink,
    /// An in-game Build Planner `.build` file.
    Planner,
}

impl Source {
    fn tag(self) -> &'static str {
        match self {
            Self::PathOfBuilding => "pob",
            Self::PoeNinja => "ninja",
            Self::LocalFile => "file",
            Self::TreeLink => "tree",
            Self::Planner => "planner",
        }
    }

    fn from_tag(tag: &str) -> Option<Self> {
        Some(match tag {
            "pob" => Self::PathOfBuilding,
            "ninja" => Self::PoeNinja,
            "file" => Self::LocalFile,
            "tree" => Self::TreeLink,
            "planner" => Self::Planner,
            _ => return None,
        })
    }
}

/// Why an import failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    /// The text is not a code, link or build.
    Invalid(String),
    /// The build site has no such paste.
    NotFound,
    /// The build site answered with this HTTP status.
    Http(u16),
    Network(String),
    /// A local file could not be read.
    File(String),
}

/// Path of Building builds found on this PC.
#[derive(Debug, Clone, Default)]
pub struct LocalList {
    pub dir: Option<PathBuf>,
    pub builds: Vec<LocalBuild>,
    pub scanning: bool,
    /// A scan has finished at least once.
    pub scanned: bool,
    /// The folder could not be read.
    pub error: Option<String>,
}

/// The user's own (saved) build, kept while another build is viewed.
#[derive(Debug, Clone)]
pub struct Mine {
    pub data: Arc<Character>,
    pub source: Source,
    pub link: Option<String>,
    pub file: Option<PathBuf>,
    pub imported_at: Option<SystemTime>,
}

/// A build resolved for the library (a link downloaded, the text parsed), without
/// changing the shown build.
#[derive(Debug, Clone)]
pub struct Resolved {
    /// The ticket [`BuildService::resolve`] returned.
    pub ticket: u64,
    /// `(text to store, build-site link, parsed build)`.
    pub result: Result<(String, Option<String>, Arc<Character>), ImportError>,
}

/// What the UI shows.
#[derive(Debug, Clone, Default)]
pub struct BuildState {
    pub data: Option<Arc<Character>>,
    pub source: Option<Source>,
    /// Build-site link the build came from (`pobb.in/abc`).
    pub link: Option<String>,
    /// Local file the build came from (Path of Building build, `.build` file).
    pub file: Option<PathBuf>,
    pub imported_at: Option<SystemTime>,
    pub loading: bool,
    /// Last import error; the previous build (if any) stays shown.
    pub error: Option<ImportError>,
    /// The shown build is a temporary look at another build.
    pub viewing_other: bool,
    /// A saved build exists (to go back to from a temporary one).
    pub has_saved: bool,
    /// The saved build itself (the user's own), also while another one is shown.
    pub mine: Option<Mine>,
    pub local: LocalList,
    /// Finished [`BuildService::resolve`] jobs, oldest first (taken by the UI).
    pub resolved: Vec<Resolved>,
}

type Waker = Arc<dyn Fn() + Send + Sync>;

enum Job {
    /// Shows the saved build; `force` replaces a shown one (back from a temporary build).
    LoadLast {
        force: bool,
    },
    Import {
        input: Input,
        name: Option<String>,
        temp: bool,
    },
    ImportFile {
        path: PathBuf,
        temp: bool,
    },
    Scan(PathBuf),
    Resolve {
        input: Input,
        ticket: u64,
    },
}

pub struct BuildService {
    inner: Arc<Mutex<BuildState>>,
    tx: Sender<Job>,
    next_ticket: std::sync::atomic::AtomicU64,
}

fn lock(m: &Mutex<BuildState>) -> MutexGuard<'_, BuildState> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl BuildService {
    /// `cache_dir`: app cache root (the build lives in `<cache_dir>/build/`);
    /// `user_agent`: sent with build-site requests.
    pub fn new(cache_dir: PathBuf, user_agent: String, waker: Waker) -> Self {
        let inner = Arc::new(Mutex::new(BuildState::default()));
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(false)
            .user_agent(user_agent)
            .build()
            .into();
        let (tx, rx) = channel();
        {
            let inner = inner.clone();
            let dir = cache_dir.join("build");
            let _ = std::thread::Builder::new()
                .name("build-import".into())
                .spawn(move || worker(rx, &inner, &agent, &dir, &waker));
        }
        Self {
            inner,
            tx,
            next_ticket: std::sync::atomic::AtomicU64::new(1),
        }
    }

    pub fn state(&self) -> BuildState {
        lock(&self.inner).clone()
    }

    /// Shows the saved build (no network; a saved Path of Building file is re-read).
    pub fn load_last(&self) {
        lock(&self.inner).loading = true;
        let _ = self.tx.send(Job::LoadLast { force: false });
    }

    /// Leaves a temporary build and shows the saved one again.
    pub fn back_to_saved(&self) {
        let mut st = lock(&self.inner);
        st.loading = true;
        st.error = None;
        drop(st);
        let _ = self.tx.send(Job::LoadLast { force: true });
    }

    /// Imports a pasted text (user action). Returns `false` — and does nothing — when
    /// the text is not a PoB code, PoB XML, build-site link, tree link, Build Planner
    /// file or poe.ninja JSON. `name`: character name to show when the build does not
    /// carry one; `temp`: look at it without replacing the saved build.
    pub fn import(&self, text: &str, name: Option<&str>, temp: bool) -> bool {
        let Some(input) = pob::classify(text) else {
            return false;
        };
        self.start();
        let name = name.map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned);
        let _ = self.tx.send(Job::Import { input, name, temp });
        true
    }

    /// Imports a Path of Building build (`.xml`) or Build Planner file (`.build`).
    pub fn import_file(&self, path: PathBuf, temp: bool) {
        self.start();
        let _ = self.tx.send(Job::ImportFile { path, temp });
    }

    /// Reads a pasted code / link / XML for the build library without showing it: a
    /// link is downloaded (once, cached). Returns a ticket — the result appears in
    /// [`BuildState::resolved`] — or `None` when the text is not a build.
    pub fn resolve(&self, text: &str) -> Option<u64> {
        let input = pob::classify(text)?;
        let ticket = self.next_ticket.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let _ = self.tx.send(Job::Resolve { input, ticket });
        Some(ticket)
    }

    /// Takes the finished [`Self::resolve`] results.
    pub fn take_resolved(&self) -> Vec<Resolved> {
        std::mem::take(&mut lock(&self.inner).resolved)
    }

    /// Lists the Path of Building builds in `dir`.
    pub fn scan_local(&self, dir: PathBuf) {
        let mut st = lock(&self.inner);
        st.local.scanning = true;
        st.local.dir = Some(dir.clone());
        drop(st);
        let _ = self.tx.send(Job::Scan(dir));
    }

    fn start(&self) {
        let mut st = lock(&self.inner);
        st.loading = true;
        st.error = None;
    }

    /// Replaces the shown state (offline developer screenshots).
    pub fn insert(&self, data: Option<Character>, source: Source, link: Option<String>, error: Option<ImportError>) {
        let mut st = lock(&self.inner);
        let local = std::mem::take(&mut st.local);
        let data = data.map(Arc::new);
        *st = BuildState {
            mine: data.clone().map(|data| Mine {
                data,
                source,
                link: link.clone(),
                file: None,
                imported_at: Some(SystemTime::now()),
            }),
            data,
            source: Some(source),
            link,
            imported_at: Some(SystemTime::now()),
            error,
            has_saved: true,
            local,
            ..Default::default()
        };
    }

    /// Replaces the local build list (offline developer screenshots).
    pub fn insert_local(&self, dir: PathBuf, builds: Vec<LocalBuild>) {
        lock(&self.inner).local = LocalList {
            dir: Some(dir),
            builds,
            scanning: false,
            scanned: true,
            error: None,
        };
    }

    /// Marks the shown build as a temporary one (offline developer screenshots).
    pub fn set_viewing_other(&self, on: bool) {
        lock(&self.inner).viewing_other = on;
    }
}

/// `<dir>/last.txt` (the code / XML / JSON as imported) and `<dir>/last.meta`
/// (source tag, link, name, file path — one per line).
fn last_files(dir: &Path) -> (PathBuf, PathBuf) {
    (dir.join("last.txt"), dir.join("last.meta"))
}

fn link_file(dir: &Path, link: &PobLink) -> PathBuf {
    let safe = |s: &str| -> String {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    dir.join("links")
        .join(format!("{}-{}.txt", safe(link.site), safe(&link.id)))
}

/// Parses a build text the library stored (a code, XML, tree link, Build Planner or
/// poe.ninja JSON; not a link — those are stored as the downloaded code).
pub fn parse_text(text: &str) -> Result<Character, ImportError> {
    let input = pob::classify(text).ok_or_else(|| ImportError::Invalid(pob::PobError::NotACode.to_string()))?;
    parse(&input).map(|(ch, _)| ch)
}

/// Parsed build from a code / XML / JSON / tree-link text.
fn parse(input: &Input) -> Result<(Character, Source), ImportError> {
    let invalid = |e: String| ImportError::Invalid(e);
    match input {
        Input::Code(code) => pob::parse_code(code)
            .map(|c| (c, Source::PathOfBuilding))
            .map_err(|e| invalid(e.to_string())),
        Input::Xml(xml) => pob::parse_xml(xml)
            .map(|c| (c, Source::PathOfBuilding))
            .map_err(|e| invalid(e.to_string())),
        Input::NinjaJson(json) => parse_character(json)
            .map(|c| (c, Source::PoeNinja))
            .map_err(|e| invalid(e.to_string())),
        Input::TreeLink(text) => sources::parse_tree_link(text)
            .map(|c| (c, Source::TreeLink))
            .map_err(invalid),
        Input::Planner(json) => sources::parse_planner(json)
            .map(|c| (c, Source::Planner))
            .map_err(invalid),
        Input::Link(_) => Err(invalid("link".into())),
    }
}

fn input_text(input: &Input) -> &str {
    match input {
        Input::Code(s) | Input::Xml(s) | Input::NinjaJson(s) | Input::TreeLink(s) | Input::Planner(s) => s,
        Input::Link(_) => "",
    }
}

/// Reads and parses a local build file (`.build` → Build Planner, else PoB XML).
fn read_file(path: &Path) -> Result<(Character, Source, String), ImportError> {
    let meta = std::fs::metadata(path).map_err(|e| ImportError::File(e.to_string()))?;
    if meta.len() > 32 << 20 {
        return Err(ImportError::File("file too large".into()));
    }
    let text = std::fs::read_to_string(path).map_err(|e| ImportError::File(e.to_string()))?;
    let text = text.trim_start_matches('\u{feff}').to_owned();
    let planner = path.extension().is_some_and(|x| x.eq_ignore_ascii_case("build"));
    let mut ch = if planner {
        sources::parse_planner(&text).map_err(ImportError::Invalid)?
    } else {
        pob::parse_xml(&text).map_err(|e| ImportError::Invalid(e.to_string()))?
    };
    if ch.name.is_empty()
        && let Some(stem) = path.file_stem()
    {
        ch.name = stem.to_string_lossy().into_owned();
    }
    let source = if planner { Source::Planner } else { Source::LocalFile };
    Ok((ch, source, text))
}

/// Downloads a build-site paste (one request; disk-cached per link).
fn fetch_link(agent: &ureq::Agent, dir: &Path, link: &PobLink) -> Result<String, ImportError> {
    let file = link_file(dir, link);
    if let Ok(text) = std::fs::read_to_string(&file)
        && !text.trim().is_empty()
    {
        return Ok(text);
    }
    let mut resp = agent
        .get(&link.download_url)
        .header("Accept", "text/plain")
        .call()
        .map_err(|e| ImportError::Network(e.to_string()))?;
    match resp.status().as_u16() {
        200 => {}
        404 => return Err(ImportError::NotFound),
        s => return Err(ImportError::Http(s)),
    }
    let text = resp
        .body_mut()
        .with_config()
        .limit(4 << 20)
        .read_to_string()
        .map_err(|e| ImportError::Network(e.to_string()))?;
    let text = text.trim().to_owned();
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&file, &text);
    Ok(text)
}

/// A successful import, ready to show (and to save unless temporary).
struct Imported {
    ch: Character,
    source: Source,
    text: String,
    link: Option<String>,
    file: Option<PathBuf>,
    name: Option<String>,
}

fn save_last(dir: &Path, im: &Imported) {
    let (txt, meta) = last_files(dir);
    let _ = std::fs::create_dir_all(dir);
    let meta_text = format!(
        "{}\n{}\n{}\n{}\n",
        im.source.tag(),
        im.link.clone().unwrap_or_default(),
        im.name.clone().unwrap_or_default(),
        im.file
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    );
    if let Err(e) = std::fs::write(&txt, &im.text).and_then(|_| std::fs::write(&meta, meta_text)) {
        tracing::warn!("saving the build failed: {e}");
    }
}

fn show(st: &mut BuildState, mut im: Imported, temp: bool, at: Option<SystemTime>) {
    if im.ch.name.is_empty()
        && let Some(n) = &im.name
    {
        im.ch.name = n.clone();
    }
    let data = Arc::new(im.ch);
    let imported_at = at.or_else(|| Some(SystemTime::now()));
    if !temp {
        st.mine = Some(Mine {
            data: data.clone(),
            source: im.source,
            link: im.link.clone(),
            file: im.file.clone(),
            imported_at,
        });
    }
    st.data = Some(data);
    st.source = Some(im.source);
    st.link = im.link;
    st.file = im.file;
    st.imported_at = imported_at;
    st.error = None;
    st.viewing_other = temp;
}

fn load_saved(dir: &Path) -> Option<(Imported, Option<SystemTime>)> {
    let (txt, meta) = last_files(dir);
    let meta = std::fs::read_to_string(&meta).unwrap_or_default();
    let mut lines = meta.lines();
    let tag = lines.next().unwrap_or_default();
    let link = lines.next().filter(|l| !l.is_empty()).map(str::to_owned);
    let name = lines.next().filter(|l| !l.is_empty()).map(str::to_owned);
    let file = lines.next().filter(|l| !l.is_empty()).map(PathBuf::from);
    // A saved local file is read again (Path of Building may have updated it).
    if let Some(path) = &file
        && let Ok((ch, source, text)) = read_file(path)
    {
        let at = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let im = Imported {
            ch,
            source,
            text,
            link,
            file: file.clone(),
            name,
        };
        return Some((im, at));
    }
    let text = std::fs::read_to_string(&txt).ok()?;
    let input = pob::classify(&text)?;
    let (ch, source) = parse(&input).ok()?;
    let source = Source::from_tag(tag)
        .filter(|s| matches!(s, Source::LocalFile | Source::Planner) && file.is_some())
        .unwrap_or(source);
    let at = std::fs::metadata(&txt).and_then(|m| m.modified()).ok();
    Some((
        Imported {
            ch,
            source,
            text,
            link,
            file,
            name,
        },
        at,
    ))
}

fn worker(rx: Receiver<Job>, inner: &Mutex<BuildState>, agent: &ureq::Agent, dir: &Path, waker: &Waker) {
    for job in rx {
        match job {
            Job::LoadLast { force } => {
                let saved = load_saved(dir);
                let mut st = lock(inner);
                st.loading = false;
                st.has_saved = saved.is_some();
                match saved {
                    Some((im, at)) if force || st.data.is_none() || st.mine.is_none() => {
                        if force || st.data.is_none() {
                            show(&mut st, im, false, at);
                        } else {
                            // Another build is shown: only remember the saved one.
                            st.mine = Some(Mine {
                                data: Arc::new(im.ch),
                                source: im.source,
                                link: im.link,
                                file: im.file,
                                imported_at: at,
                            });
                        }
                    }
                    _ => {}
                }
            }
            Job::Scan(path) => {
                let result = local::scan(&path);
                let mut st = lock(inner);
                if st.local.dir.as_deref() == Some(path.as_path()) {
                    st.local.scanning = false;
                    st.local.scanned = true;
                    match result {
                        Ok(list) => {
                            st.local.builds = list;
                            st.local.error = None;
                        }
                        Err(e) => {
                            st.local.builds.clear();
                            st.local.error = Some(e.to_string());
                        }
                    }
                }
            }
            Job::Resolve { input, ticket } => {
                let result = match &input {
                    Input::Link(l) => fetch_link(agent, dir, l).and_then(|text| match pob::classify(&text) {
                        Some(i @ (Input::Code(_) | Input::Xml(_))) => {
                            parse(&i).map(|(ch, _)| (text, Some(l.display()), Arc::new(ch)))
                        }
                        _ => Err(ImportError::Invalid(pob::PobError::NotACode.to_string())),
                    }),
                    other => parse(other).map(|(ch, _)| (input_text(other).to_owned(), None, Arc::new(ch))),
                };
                if let Err(e) = &result {
                    tracing::info!("build for the library not read: {e:?}");
                }
                lock(inner).resolved.push(Resolved { ticket, result });
            }
            Job::ImportFile { path, temp } => {
                let result = read_file(&path).map(|(ch, source, text)| Imported {
                    ch,
                    source,
                    text,
                    link: None,
                    file: Some(path.clone()),
                    name: None,
                });
                finish(inner, dir, result, temp);
            }
            Job::Import { input, name, temp } => {
                let result = match &input {
                    Input::Link(l) => fetch_link(agent, dir, l).and_then(|text| match pob::classify(&text) {
                        Some(i @ (Input::Code(_) | Input::Xml(_))) => parse(&i).map(|(ch, source)| Imported {
                            ch,
                            source,
                            text,
                            link: Some(l.display()),
                            file: None,
                            name: name.clone(),
                        }),
                        _ => Err(ImportError::Invalid(pob::PobError::NotACode.to_string())),
                    }),
                    other => parse(other).map(|(ch, source)| Imported {
                        ch,
                        source,
                        text: input_text(other).to_owned(),
                        link: None,
                        file: None,
                        name: name.clone(),
                    }),
                };
                finish(inner, dir, result, temp);
            }
        }
        waker();
    }
}

fn finish(inner: &Mutex<BuildState>, dir: &Path, result: Result<Imported, ImportError>, temp: bool) {
    match result {
        Ok(im) => {
            tracing::info!(
                "build imported ({:?}, {} items, {} skills{})",
                im.source,
                im.ch.equipment.len(),
                im.ch.skills.len(),
                if temp { ", temporary" } else { "" }
            );
            if !temp {
                save_last(dir, &im);
            }
            let mut st = lock(inner);
            st.loading = false;
            st.has_saved |= !temp;
            show(&mut st, im, temp, None);
        }
        Err(e) => {
            tracing::info!("build import failed: {e:?}");
            let mut st = lock(inner);
            st.loading = false;
            st.error = Some(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(svc: &BuildService) -> BuildState {
        for _ in 0..200 {
            let st = svc.state();
            if !st.loading {
                return st;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        svc.state()
    }

    #[test]
    fn import_remember_and_reload() {
        let dir = std::env::temp_dir().join(format!("valtrix-build-svc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let code = pob::encode_code(
            r#"<PathOfBuilding2><Build level="5" className="Ranger" ascendClassName="None"/></PathOfBuilding2>"#,
        );
        let svc = BuildService::new(dir.clone(), "test".into(), Arc::new(|| {}));
        assert!(!svc.import("just a name", None, false));
        assert!(svc.import(&code, Some("SomeChar"), false));
        let st = wait(&svc);
        let ch = st.data.expect("imported");
        assert_eq!(
            (ch.class.as_str(), ch.level, ch.name.as_str()),
            ("Ranger", 5, "SomeChar")
        );
        assert_eq!(st.source, Some(Source::PathOfBuilding));

        // A broken code keeps the shown build and reports the error.
        assert!(svc.import(&"A".repeat(64), None, false));
        let st = wait(&svc);
        assert!(matches!(st.error, Some(ImportError::Invalid(_))));
        assert!(st.data.is_some());

        // A new service (next start) shows the remembered build without network.
        let svc2 = BuildService::new(dir.clone(), "test".into(), Arc::new(|| {}));
        svc2.load_last();
        let st = wait(&svc2);
        assert_eq!(st.data.map(|c| c.name.clone()).as_deref(), Some("SomeChar"));
        drop((svc, svc2));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn temporary_builds_and_local_files() {
        let dir = std::env::temp_dir().join(format!("valtrix-build-tmp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let xml = |cls: &str, lvl: u32| {
            format!(
                r#"<PathOfBuilding2><Build level="{lvl}" className="{cls}" ascendClassName="None"/></PathOfBuilding2>"#
            )
        };
        let file = dir.join("Mine.xml");
        std::fs::write(&file, xml("Monk", 20)).unwrap();
        let svc = BuildService::new(dir.join("cache"), "test".into(), Arc::new(|| {}));
        svc.scan_local(dir.clone());
        svc.import_file(file.clone(), false);
        let st = wait(&svc);
        assert_eq!(st.local.builds.len(), 1);
        let ch = st.data.clone().unwrap();
        assert_eq!((ch.name.as_str(), ch.level), ("Mine", 20));
        assert_eq!(
            (st.source, st.file.as_deref()),
            (Some(Source::LocalFile), Some(file.as_path()))
        );
        assert!(!st.viewing_other && st.has_saved);

        // A temporary look at another build keeps the saved one.
        assert!(svc.import(&pob::encode_code(&xml("Ranger", 5)), None, true));
        let st = wait(&svc);
        assert!(st.viewing_other);
        assert_eq!(st.data.unwrap().class, "Ranger");
        // The user's own build stays available for comparisons.
        let mine = st.mine.expect("mine");
        assert_eq!((mine.data.class.as_str(), mine.source), ("Monk", Source::LocalFile));

        // Path of Building updated the file: going back re-reads it.
        std::fs::write(&file, xml("Monk", 21)).unwrap();
        svc.back_to_saved();
        let st = wait(&svc);
        assert!(!st.viewing_other);
        assert_eq!(st.data.unwrap().level, 21);
        drop(svc);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn resolve_for_the_library() {
        let dir = std::env::temp_dir().join(format!("valtrix-build-resolve-{}", std::process::id()));
        let svc = BuildService::new(dir.clone(), "test".into(), Arc::new(|| {}));
        let xml = r#"<PathOfBuilding2><Build level="7" className="Witch" ascendClassName="None"/></PathOfBuilding2>"#;
        let code = pob::encode_code(xml);
        assert!(svc.resolve("not a build").is_none());
        let t = svc.resolve(&code).unwrap();
        let mut got = Vec::new();
        for _ in 0..200 {
            got.extend(svc.take_resolved());
            if !got.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let r = got.pop().expect("resolved");
        assert_eq!(r.ticket, t);
        let (text, link, ch) = r.result.unwrap();
        assert_eq!((text.as_str(), link, ch.level), (code.as_str(), None, 7));
        // The shown build is untouched, and a stored text parses back.
        assert!(svc.state().data.is_none());
        assert_eq!(parse_text(&text).unwrap().class, "Witch");
        assert!(parse_text("hello").is_err());
        drop(svc);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn link_cache_paths_are_sanitized() {
        let l = PobLink {
            site: "pobb.in",
            id: "../x".into(),
            download_url: String::new(),
        };
        assert!(link_file(Path::new("c"), &l).ends_with("links/pobb_in-___x.txt"));
    }
}
