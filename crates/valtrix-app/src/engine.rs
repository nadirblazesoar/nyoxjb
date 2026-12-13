// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! The embedded Path of Building engine (`valtrix-pobcalc`) for the whole app: one
//! worker thread, a queue of questions about a build and a cache of the answers.
//!
//! The Build page asks for every skill's damage, the defences, passive power, support
//! gems and the calculation options; the Price Checker and Crafting ask what an item
//! would change in the user's build. Starting the engine takes a few seconds and it
//! holds about 160 MB, so by default it is dropped when the queue is empty; with "keep
//! the engine running" (Build page) it stays. While a page showing its numbers is in
//! use (the Build page, the Price Checker's "For your build") it is not dropped either. Calculation option changes made in the
//! app are kept per build for the session (the build file is not changed).

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};

use valtrix_pobcalc::{
    Anoints, ConfigOption, ConfigValue, Defence, GroupCalc, ItemCompare, NodeAction, NodePower, StatSources,
    SupportRank, TradeWeights, TreeWhatIf,
};

/// A question about a build.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Query {
    /// Every skill group, per weapon set.
    Groups,
    Defence,
    /// An item's game text (English).
    Item(String),
    /// Passive power around the tree.
    Nodes,
    /// Support gems for a skill group (1-based Path of Building index).
    Supports(usize),
    /// The calculation options.
    Config,
    /// Every number of the character sheet.
    Sheet,
    /// Where the sheet's numbers come from.
    Breakdown,
    /// Amulet anoints.
    Anoints,
    /// The build with passives allocated and refunded.
    TreeWhatIf(Vec<NodeAction>),
    /// Modifier weights for a trade search: Path of Building's slot name and the mode
    /// (`damage`, `defence`, `both`).
    Weights(String, String),
}

impl Query {
    /// Lower runs first: an item check waits for nothing but a running question.
    fn priority(&self) -> u8 {
        match self {
            Query::Item(_) => 0,
            Query::Groups | Query::Sheet | Query::TreeWhatIf(_) | Query::Weights(..) => 1,
            Query::Defence | Query::Config => 2,
            Query::Supports(_) | Query::Breakdown => 3,
            Query::Nodes => 4,
            Query::Anoints => 5,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Answer {
    Groups(Arc<Vec<GroupCalc>>),
    Defence(Arc<Defence>),
    Item(Arc<ItemCompare>),
    Nodes(Arc<NodePower>),
    Supports(Arc<SupportRank>),
    Config(Arc<Vec<ConfigOption>>),
    Sheet(Arc<Vec<(String, f64)>>),
    Breakdown(Arc<Vec<StatSources>>),
    Anoints(Arc<Anoints>),
    TreeWhatIf(Arc<TreeWhatIf>),
    Weights(Arc<TradeWeights>),
}

/// Where an answer is.
#[derive(Debug, Clone)]
pub enum Poll<T> {
    Waiting,
    Ready(T),
    Failed(String),
}

impl<T> Poll<T> {
    pub fn ready(&self) -> Option<&T> {
        match self {
            Poll::Ready(t) => Some(t),
            _ => None,
        }
    }

    fn map<U>(self, f: impl FnOnce(T) -> Option<U>) -> Poll<U> {
        match self {
            Poll::Waiting => Poll::Waiting,
            Poll::Failed(e) => Poll::Failed(e),
            Poll::Ready(t) => f(t).map_or_else(|| Poll::Failed("unexpected answer".into()), Poll::Ready),
        }
    }
}

type Key = (u64, Query);
type Config = Vec<(String, ConfigValue)>;

struct Job {
    key: Key,
    xml: Arc<str>,
    config: Config,
}

enum Cmd {
    Run(Job),
    Keep(bool),
}

#[derive(Default)]
struct Inner {
    done: HashMap<Key, Result<Answer, String>>,
    pending: HashSet<Key>,
    /// Option changes per build (hash of the XML).
    config: HashMap<u64, Config>,
    keep: bool,
    /// When a page showing the engine's numbers was last in use ([`EngineService::touch`]).
    touched: Option<std::time::Instant>,
}

pub struct EngineService {
    inner: Arc<Mutex<Inner>>,
    tx: Mutex<Option<Sender<Cmd>>>,
    loaded: Arc<AtomicBool>,
    busy: Arc<AtomicBool>,
    ctx: egui::Context,
}

/// Hash of a build's XML.
pub fn build_key(xml: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    xml.hash(&mut h);
    h.finish()
}

impl EngineService {
    pub fn new(ctx: &egui::Context, keep: bool) -> Arc<Self> {
        let svc = Arc::new(Self {
            inner: Arc::new(Mutex::new(Inner {
                keep,
                ..Default::default()
            })),
            tx: Mutex::new(None),
            loaded: Arc::new(AtomicBool::new(false)),
            busy: Arc::new(AtomicBool::new(false)),
            ctx: ctx.clone(),
        });
        if keep {
            svc.send(Cmd::Keep(true));
        }
        svc
    }

    /// Keeps the engine started between questions (starting it now), or lets it go
    /// when the queue is empty.
    pub fn set_keep(&self, keep: bool) {
        {
            let mut inner = self.inner.lock().expect("engine state");
            if inner.keep == keep {
                return;
            }
            inner.keep = keep;
        }
        self.send(Cmd::Keep(keep));
    }

    /// A page with the engine's numbers is open and in use (call it every frame it is):
    /// the engine is not let go under the reader. It still goes after [`HOLD_MAX`]
    /// without a question.
    pub fn touch(&self) {
        if self.loaded() {
            self.inner.lock().expect("engine state").touched = Some(std::time::Instant::now());
        }
    }

    /// The engine is started and holding its memory.
    pub fn loaded(&self) -> bool {
        self.loaded.load(Ordering::Relaxed)
    }

    /// The engine is working on a question.
    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::Relaxed)
    }

    /// The app's option changes for a build.
    pub fn config_changes(&self, xml: &str) -> Config {
        let inner = self.inner.lock().expect("engine state");
        inner.config.get(&build_key(xml)).cloned().unwrap_or_default()
    }

    /// Changes a calculation option of a build (session only). `None` goes back to
    /// the build's own value.
    pub fn set_config(&self, xml: &str, var: &str, value: Option<ConfigValue>) {
        let mut inner = self.inner.lock().expect("engine state");
        let list = inner.config.entry(build_key(xml)).or_default();
        list.retain(|(v, _)| v != var);
        if let Some(value) = value {
            list.push((var.to_owned(), value));
        }
        list.sort_by(|a, b| a.0.cmp(&b.0));
    }

    /// Forgets the app's option changes for a build.
    pub fn reset_config(&self, xml: &str) {
        self.inner.lock().expect("engine state").config.remove(&build_key(xml));
    }

    /// The answer to `query` about the build `xml` (with the app's option changes);
    /// asks the engine the first time.
    pub fn get(&self, xml: &Arc<str>, query: Query) -> Poll<Answer> {
        self.get_with(xml, None, query)
    }

    /// [`Self::get`] with the build's own options (`plain`) or the app's changes.
    fn get_with(&self, xml: &Arc<str>, plain: Option<()>, query: Query) -> Poll<Answer> {
        let (key, job) = {
            let mut inner = self.inner.lock().expect("engine state");
            let config = match plain {
                Some(()) => Vec::new(),
                None => inner.config.get(&build_key(xml)).cloned().unwrap_or_default(),
            };
            let mut h = std::collections::hash_map::DefaultHasher::new();
            xml.hash(&mut h);
            config.hash(&mut h);
            let key = (h.finish(), query);
            match inner.done.get(&key) {
                Some(Ok(a)) => return Poll::Ready(a.clone()),
                Some(Err(e)) => return Poll::Failed(e.clone()),
                None => {}
            }
            if !inner.pending.insert(key.clone()) {
                return Poll::Waiting;
            }
            (
                key.clone(),
                Job {
                    key,
                    xml: xml.clone(),
                    config,
                },
            )
        };
        if !self.send(Cmd::Run(job)) {
            let mut inner = self.inner.lock().expect("engine state");
            inner.pending.remove(&key);
            inner.done.insert(key, Err("the engine thread is not running".into()));
        }
        Poll::Waiting
    }

    pub fn groups(&self, xml: &Arc<str>) -> Poll<Arc<Vec<GroupCalc>>> {
        self.get(xml, Query::Groups).map(|a| match a {
            Answer::Groups(g) => Some(g),
            _ => None,
        })
    }

    pub fn defence(&self, xml: &Arc<str>) -> Poll<Arc<Defence>> {
        self.get(xml, Query::Defence).map(|a| match a {
            Answer::Defence(d) => Some(d),
            _ => None,
        })
    }

    /// Defences with the build's own calculation options (no app changes).
    pub fn defence_plain(&self, xml: &Arc<str>) -> Poll<Arc<Defence>> {
        self.get_with(xml, Some(()), Query::Defence).map(|a| match a {
            Answer::Defence(d) => Some(d),
            _ => None,
        })
    }

    pub fn item(&self, xml: &Arc<str>, text: &str) -> Poll<Arc<ItemCompare>> {
        self.get(xml, Query::Item(text.to_owned())).map(|a| match a {
            Answer::Item(i) => Some(i),
            _ => None,
        })
    }

    pub fn nodes(&self, xml: &Arc<str>) -> Poll<Arc<NodePower>> {
        self.get(xml, Query::Nodes).map(|a| match a {
            Answer::Nodes(n) => Some(n),
            _ => None,
        })
    }

    pub fn supports(&self, xml: &Arc<str>, group: usize) -> Poll<Arc<SupportRank>> {
        self.get(xml, Query::Supports(group)).map(|a| match a {
            Answer::Supports(s) => Some(s),
            _ => None,
        })
    }

    pub fn config(&self, xml: &Arc<str>) -> Poll<Arc<Vec<ConfigOption>>> {
        self.get(xml, Query::Config).map(|a| match a {
            Answer::Config(c) => Some(c),
            _ => None,
        })
    }

    pub fn sheet(&self, xml: &Arc<str>) -> Poll<Arc<Vec<(String, f64)>>> {
        self.get(xml, Query::Sheet).map(|a| match a {
            Answer::Sheet(s) => Some(s),
            _ => None,
        })
    }

    pub fn breakdown(&self, xml: &Arc<str>) -> Poll<Arc<Vec<StatSources>>> {
        self.get(xml, Query::Breakdown).map(|a| match a {
            Answer::Breakdown(b) => Some(b),
            _ => None,
        })
    }

    pub fn anoints(&self, xml: &Arc<str>) -> Poll<Arc<Anoints>> {
        self.get(xml, Query::Anoints).map(|a| match a {
            Answer::Anoints(x) => Some(x),
            _ => None,
        })
    }

    pub fn tree_whatif(&self, xml: &Arc<str>, actions: &[NodeAction]) -> Poll<Arc<TreeWhatIf>> {
        self.get(xml, Query::TreeWhatIf(actions.to_vec())).map(|a| match a {
            Answer::TreeWhatIf(w) => Some(w),
            _ => None,
        })
    }

    pub fn weights(&self, xml: &Arc<str>, slot: &str, mode: &str) -> Poll<Arc<TradeWeights>> {
        self.get(xml, Query::Weights(slot.to_owned(), mode.to_owned()))
            .map(|a| match a {
                Answer::Weights(w) => Some(w),
                _ => None,
            })
    }

    fn send(&self, cmd: Cmd) -> bool {
        let mut tx = self.tx.lock().expect("engine sender");
        if tx.is_none() {
            match self.spawn() {
                Ok(s) => *tx = Some(s),
                Err(e) => {
                    tracing::warn!("cannot start the Path of Building engine thread: {e}");
                    return false;
                }
            }
        }
        let ok = tx.as_ref().is_some_and(|t| t.send(cmd).is_ok());
        if !ok {
            *tx = None;
        }
        ok
    }

    fn spawn(&self) -> std::io::Result<Sender<Cmd>> {
        let (tx, rx) = channel::<Cmd>();
        let inner = self.inner.clone();
        let loaded = self.loaded.clone();
        let busy = self.busy.clone();
        let ctx = self.ctx.clone();
        std::thread::Builder::new()
            .name("pob-engine".into())
            .stack_size(valtrix_pobcalc::STACK_SIZE)
            .spawn(move || worker(rx, inner, loaded, busy, ctx))?;
        Ok(tx)
    }
}

/// Without "keep the engine running" the engine is let go after this long without a
/// question (a price check asks two in a row: no restart in between).
const IDLE_STOP: std::time::Duration = std::time::Duration::from_secs(45);

/// A page in use keeps the engine this long after its last question at most.
const HOLD_MAX: std::time::Duration = std::time::Duration::from_secs(600);

/// Item answers kept (one per checked item); older ones are dropped beyond this.
const MAX_ITEM_ANSWERS: usize = 64;

fn worker(
    rx: Receiver<Cmd>,
    inner: Arc<Mutex<Inner>>,
    loaded: Arc<AtomicBool>,
    busy: Arc<AtomicBool>,
    ctx: egui::Context,
) {
    let mut engine: Option<valtrix_pobcalc::Engine> = None;
    let mut queue: Vec<Job> = Vec::new();
    let start = |engine: &mut Option<valtrix_pobcalc::Engine>| -> Result<(), String> {
        if engine.is_none() {
            let t = std::time::Instant::now();
            *engine = Some(valtrix_pobcalc::Engine::new().map_err(|e| e.to_string())?);
            loaded.store(true, Ordering::Relaxed);
            tracing::info!("Path of Building engine started in {:.1}s", t.elapsed().as_secs_f64());
            ctx.request_repaint();
        }
        Ok(())
    };
    let stop = |engine: &mut Option<valtrix_pobcalc::Engine>| {
        if engine.take().is_some() {
            loaded.store(false, Ordering::Relaxed);
            tracing::info!("Path of Building engine stopped");
            ctx.request_repaint();
        }
    };
    let keep = || inner.lock().map(|i| i.keep).unwrap_or(false);
    // A page with the engine's numbers was in use within the idle time.
    let in_use = || {
        inner
            .lock()
            .ok()
            .and_then(|i| i.touched)
            .is_some_and(|t| t.elapsed() < IDLE_STOP)
    };
    let mut asked = std::time::Instant::now();
    loop {
        // Wait for work, then take everything that arrived.
        let first = if queue.is_empty() {
            if engine.is_some() && !keep() {
                match rx.recv_timeout(IDLE_STOP) {
                    Ok(c) => Some(c),
                    Err(RecvTimeoutError::Timeout) => {
                        if !in_use() || asked.elapsed() >= HOLD_MAX {
                            stop(&mut engine);
                        }
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match rx.recv() {
                    Ok(c) => Some(c),
                    Err(_) => break,
                }
            }
        } else {
            None
        };
        for cmd in first.into_iter().chain(rx.try_iter()) {
            match cmd {
                Cmd::Run(job) => queue.push(job),
                Cmd::Keep(true) => {
                    if let Err(e) = start(&mut engine) {
                        tracing::warn!("Path of Building engine failed to start: {e}");
                    }
                }
                Cmd::Keep(false) => {
                    if queue.is_empty() {
                        stop(&mut engine);
                    }
                }
            }
        }
        // The most urgent question; the newest among equals.
        let Some(pos) = queue
            .iter()
            .enumerate()
            .min_by_key(|(i, j)| (j.key.1.priority(), std::cmp::Reverse(*i)))
            .map(|(i, _)| i)
        else {
            continue;
        };
        let job = queue.remove(pos);
        asked = std::time::Instant::now();
        busy.store(true, Ordering::Relaxed);
        let t = std::time::Instant::now();
        let result = start(&mut engine).and_then(|()| {
            let e = engine.as_mut().expect("started");
            e.load(&job.xml, &job.config).map_err(|e| e.to_string())?;
            answer(e, &job.key.1).map_err(|e| e.to_string())
        });
        match &result {
            Ok(_) => tracing::debug!("engine: {:?} in {:.2}s", short(&job.key.1), t.elapsed().as_secs_f64()),
            Err(e) => tracing::warn!("engine: {:?} failed: {e}", short(&job.key.1)),
        }
        busy.store(false, Ordering::Relaxed);
        if let Ok(mut i) = inner.lock() {
            i.pending.remove(&job.key);
            if matches!(job.key.1, Query::Item(_))
                && i.done.keys().filter(|k| matches!(k.1, Query::Item(_))).count() >= MAX_ITEM_ANSWERS
            {
                i.done.retain(|k, _| !matches!(k.1, Query::Item(_)));
            }
            if matches!(job.key.1, Query::TreeWhatIf(_))
                && i.done.keys().filter(|k| matches!(k.1, Query::TreeWhatIf(_))).count() >= MAX_ITEM_ANSWERS
            {
                i.done.retain(|k, _| !matches!(k.1, Query::TreeWhatIf(_)));
            }
            i.done.insert(job.key, result);
        }
        ctx.request_repaint();
    }
}

fn short(q: &Query) -> &'static str {
    match q {
        Query::Groups => "groups",
        Query::Defence => "defence",
        Query::Item(_) => "item",
        Query::Nodes => "nodes",
        Query::Supports(_) => "supports",
        Query::Config => "config",
        Query::Sheet => "sheet",
        Query::Breakdown => "breakdown",
        Query::Anoints => "anoints",
        Query::TreeWhatIf(_) => "tree what-if",
        Query::Weights(..) => "weights",
    }
}

/// How far around the tree passive power looks (points), and how long the whole paths
/// for "best next points" may be.
const NODE_DEPTH: u32 = 8;
const PATH_DEPTH: u32 = 6;

fn answer(e: &valtrix_pobcalc::Engine, q: &Query) -> Result<Answer, valtrix_pobcalc::Error> {
    Ok(match q {
        Query::Groups => Answer::Groups(Arc::new(e.groups()?)),
        Query::Defence => Answer::Defence(Arc::new(e.defence()?)),
        Query::Item(text) => Answer::Item(Arc::new(e.item(text)?)),
        Query::Nodes => Answer::Nodes(Arc::new(e.nodes(NODE_DEPTH, PATH_DEPTH)?)),
        Query::Supports(i) => Answer::Supports(Arc::new(e.supports(*i)?)),
        Query::Config => Answer::Config(Arc::new(e.config()?)),
        Query::Sheet => Answer::Sheet(Arc::new(e.sheet()?)),
        Query::Breakdown => Answer::Breakdown(Arc::new(e.breakdown()?)),
        Query::Anoints => Answer::Anoints(Arc::new(e.anoints()?)),
        Query::TreeWhatIf(actions) => Answer::TreeWhatIf(Arc::new(e.tree_whatif(actions)?)),
        Query::Weights(slot, mode) => Answer::Weights(Arc::new(e.weights(slot, mode)?)),
    })
}
