// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Build module: a PoE 2 build on one page laid out like a character screen —
//! equipment as a paper doll with in-game style tooltips next to the character
//! sheet, then the skills with their damage, then the passive tree.
//!
//! Every source is a user action: a build Path of Building saved on this PC (the
//! folder is listed when the page opens and on Refresh), a PoB code / `pobb.in` /
//! `pastebin.com` link / passive tree link pasted here (a link is downloaded once,
//! see `valtrix-build`), an in-game Build Planner `.build` file dropped on the page, or
//! poe.ninja's code: Refresh opens the character's poe.ninja page in the browser, reads
//! the code from that page's own field (see `valtrix_platform::browser`) and, for up to
//! two minutes, also watches the clipboard in case the user copies it. The clipboard is read only during that watch (and when Paste is clicked).
//! The app never calls poe.ninja's character / build endpoints.
//!
//! The user's own character is saved; any other build can be viewed temporarily
//! without replacing it ("Back to my character").
//!
//! A build library ([`library`]) keeps builds the user wants to work toward (by name,
//! with a note); picking one compares it with the user's build ([`compare`]).

mod compare;
mod conditions;
mod defence;
mod doll;
mod engine;
mod gains;
mod gear;
mod gems;
pub(crate) mod library;
mod power;
mod quests;
mod sheet;
mod similar;
pub(crate) mod strings;
mod supports;
mod trade;
mod tree;
mod upgrade;

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Frame, Galley, Layout, Margin, Rect, RichText, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};
use valtrix_build::profile::{ProfileRef, account_display, account_page_url, character_page, league_slug, parse_link};
use valtrix_build::{BuildService, BuildState, Character, ImportError, Input, LocalBuild, Source};
use valtrix_core::config::{AppConfig, Language};
use valtrix_core::paths::AppPaths;
use valtrix_platform::browser::{Button, PageWatch, Wanted};
use valtrix_poe_data::trade_data::{LEAGUES, resolve_league};

use crate::i18n::{Tr, fmt1, fmt2, tr};
use crate::theme::*;
use crate::widgets::*;
use strings::{Bt, bt};

/// Synthetic data for offline developer screenshots (no real player).
const DEV_NINJA: &str = include_str!("../../../../tests/fixtures/build/ninja-character.json");
const DEV_POB: &str = include_str!("../../../../tests/fixtures/build/pob-build.txt");
const DEV_TARGET: &str = include_str!("../../../../tests/fixtures/build/pob-target.xml");

/// poe.ninja's "Refresh character" in the languages of the site. Only the owner of the
/// character sees it, when logged in there.
const NINJA_REFRESH: Button = Button {
    names: &[
        "Refresh character",
        "Обновить персонажа",
        "Charakter aktualisieren",
        "Rafraîchir le personnage",
        "Actualizar personaje",
        "Atualizar personagem",
        "캐릭터 새로고침",
        "キャラクターを更新",
        "重新整理角色",
        "รีเฟรชตัวละคร",
    ],
    busy: &[
        "Refreshing...",
        "Обновление...",
        "Wird aktualisiert ...",
        "Rafraîchissement...",
        "Actualizando...",
        "Atualizando...",
        "새로고침 중...",
        "更新中...",
        "重新整理中……",
        "กำลังรีเฟรช...",
    ],
};

/// How long Refresh watches the clipboard for a code.
const WATCH_FOR: Duration = Duration::from_secs(120);
/// How often the watch looks at the clipboard's sequence number (the text is read only
/// when the number changes).
const WATCH_POLL: Duration = Duration::from_millis(250);

const LIFE: Color32 = Color32::from_rgb(0xff, 0x5e, 0x72);
const ES: Color32 = Color32::from_rgb(0x86, 0xd9, 0xff);
const MANA: Color32 = Color32::from_rgb(0x6a, 0x8e, 0xff);
const SPIRIT: Color32 = Color32::from_rgb(0xe9, 0xd9, 0xa6);
const ARMOUR: Color32 = Color32::from_rgb(0xd0, 0xa4, 0x7a);
const EVASION: Color32 = Color32::from_rgb(0x7c, 0xe0, 0x9c);
const PHYSICAL: Color32 = Color32::from_rgb(0xc9, 0xb8, 0x9e);
pub(crate) const FIRE: Color32 = Color32::from_rgb(0xff, 0x7a, 0x48);
pub(crate) const COLD: Color32 = Color32::from_rgb(0x6c, 0xc8, 0xff);
pub(crate) const LIGHTNING: Color32 = Color32::from_rgb(0xff, 0xdf, 0x5a);
pub(crate) const CHAOS: Color32 = Color32::from_rgb(0xc8, 0x78, 0xff);
const STR: Color32 = Color32::from_rgb(0xff, 0x6b, 0x6b);
const DEX: Color32 = Color32::from_rgb(0x7c, 0xe0, 0x8a);
const INT: Color32 = Color32::from_rgb(0x7a, 0xa8, 0xff);

/// Who waits for the copied code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WatchFor {
    /// The user's own character.
    Mine,
    /// A build of the library.
    Saved(u64),
    /// The "Add build" panel.
    Add,
}

/// Clipboard watch started by Refresh.
struct Watch {
    target: WatchFor,
    started: Instant,
    next_poll: Instant,
    /// Clipboard sequence number at the last look (content is read only when it changes).
    seq: Option<u32>,
    /// Hash of the clipboard text when Refresh was clicked: that value is ignored. Only used
    /// without a sequence number; with one, copying the same code again counts as a copy.
    baseline: Option<u64>,
    /// Character name shown for the imported build.
    name: String,
    /// Reads the code from the opened page itself, so it need not be copied.
    page: valtrix_platform::browser::PageWatch,
}

/// Tabs of the character view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CharTab {
    /// Paper doll, sheet, skills and tree.
    Character,
    /// Engine defences: effective hit pool, the biggest hits survived, mitigation.
    Defence,
    /// Passive power: best next points and a heat map on the tree.
    Passives,
    /// Support gems ranked by the damage they add.
    Supports,
    /// Calculation options (boss, charges, conditions) with a recalculation.
    Conditions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoadTab {
    Local,
    Code,
    Ninja,
}

/// Whether a build loaded from the "Load" card becomes the user's character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoadMode {
    Mine,
    View,
}

pub struct BuildPage {
    svc: Arc<BuildService>,
    /// PoE account (Settings → General), `Name#1234`.
    account: String,
    character: String,
    /// League id (Price Checker → Search).
    league: String,
    /// PoB code / link field.
    code: String,
    watch: Option<Watch>,
    /// The browser tab to close after its code was imported, and since when.
    close_tab: Option<(valtrix_platform::window::Foreground, Instant)>,
    /// The open "Find similar" popup.
    similar: Option<similar::Similar>,
    ctx: egui::Context,
    watch_timed_out: bool,
    input_error: Option<&'static str>,
    /// Developer screenshots: bundled fixtures, never the network or the clipboard.
    offline: bool,
    dev_waiting: bool,
    /// "Open settings" was clicked (the account is set there).
    go_settings: bool,
    /// Weapon set shown on the paper doll (1 or 2).
    weapon_set: u8,
    /// The character the weapon set was preselected for (a fingerprint).
    weapon_set_for: u64,
    /// The price checker's filter defaults, for the items' trade searches.
    trade_defaults: valtrix_pricecheck::filters::FilterDefaults,
    /// Developer screenshots: section to scroll to (`skills`, `tree`).
    dev_focus: Option<String>,
    /// Developer screenshots: opens the "Find similar" popup of this item.
    dev_similar: Option<usize>,
    /// Developer screenshots: the doll's weapon set (`VALTRIX_DEV_WEAPON_SET=2`).
    dev_weapon_set: Option<u8>,
    icons: crate::icons::Icons,
    load_open: bool,
    load_tab: LoadTab,
    load_mode: LoadMode,
    /// Path of Building builds folder being edited (`Some` while the field is shown).
    dir_edit: Option<String>,
    /// The page has been opened (saved build and local list read once).
    opened: bool,
    /// A saved character exists (only then can a build be opened temporarily).
    has_saved: bool,
    tree: tree::TreeView,
    /// Interface language of the last frame.
    lang: Language,
    /// Saved builds (`<data>/build-library.json`).
    library: valtrix_build::library::Library,
    /// Library builds decoded so far.
    parsed: HashMap<u64, Result<Arc<Character>, String>>,
    view: library::PageView,
    /// How a selected saved build is shown (remembered across cards).
    saved_mode: library::SavedMode,
    /// Side A of a comparison (B is the selected saved build) …
    pair_a: library::Side,
    /// … unless swapped: then the selected build is A and `pair_a` is B.
    swapped: bool,
    add: library::AddForm,
    edit: Option<library::EditForm>,
    /// The library card being dragged to another place.
    drag: Option<library::Drag>,
    undo: Option<library::Undo>,
    /// Fingerprint of the user's build (by the build's address).
    mine_fp: Option<(usize, String)>,
    cmp: Option<compare::CmpCache>,
    cmp_tree: tree::TreeView,
    /// Every next step shown (not only the first few).
    all_steps: bool,
    /// Gear comparison: every mod of the target items is listed, not only what is left to do.
    gear_everything: bool,
    /// Every skill's damage from the embedded Path of Building engine.
    engine: engine::DamageEngine,
    /// Character view: which tab is open.
    char_tab: CharTab,
    /// Passives tab: heat map and the path shown on the tree.
    power: power::PowerView,
    /// Supports tab: the skill group looked at (Path of Building index).
    supports_group: Option<usize>,
    /// Saved builds being read again from their links: ticket → build id.
    refreshing: HashMap<u64, u64>,
    /// The last refresh: build id, error (if any), when.
    refresh_note: Option<(u64, Option<String>, Instant)>,
    /// The shown build's loadouts (by the build's XML).
    loadouts: Option<(u64, Arc<Vec<valtrix_build::pob::Loadout>>)>,
    /// The loadout picked instead of the one the build was saved with.
    loadout: Option<usize>,
    /// The build with the picked loadout: source build's address, loadout, the
    /// character, and whether its sheet has the engine's numbers yet.
    loadout_ch: Option<(usize, usize, Arc<Character>, bool)>,
}

impl BuildPage {
    pub fn new(
        ctx: &egui::Context,
        paths: &AppPaths,
        cfg: &AppConfig,
        engine: Arc<crate::engine::EngineService>,
    ) -> Self {
        let waker_ctx = ctx.clone();
        let svc = Arc::new(BuildService::new(
            paths.data_dir.join("cache"),
            cfg.user_agent(),
            Arc::new(move || waker_ctx.request_repaint()),
        ));
        Self {
            svc,
            account: cfg.build.account.clone(),
            character: cfg.build.character.clone(),
            league: resolve_league(&cfg.price_check.league).to_owned(),
            code: String::new(),
            watch: None,
            close_tab: None,
            similar: None,
            ctx: ctx.clone(),
            watch_timed_out: false,
            input_error: None,
            offline: false,
            dev_waiting: false,
            go_settings: false,
            weapon_set: 1,
            weapon_set_for: 0,
            trade_defaults: valtrix_pricecheck::filters::FilterDefaults::default(),
            dev_focus: None,
            dev_similar: None,
            dev_weapon_set: None,
            icons: crate::icons::Icons::new(ctx),
            load_open: false,
            load_tab: LoadTab::Local,
            load_mode: LoadMode::Mine,
            dir_edit: None,
            opened: false,
            has_saved: false,
            tree: tree::TreeView::default(),
            lang: cfg.general.language,
            library: valtrix_build::library::Library::load(paths.data_dir.join("build-library.json")),
            parsed: HashMap::new(),
            view: library::PageView::Single,
            saved_mode: library::SavedMode::View,
            pair_a: library::Side::Mine,
            swapped: false,
            add: library::AddForm::default(),
            edit: None,
            undo: None,
            drag: None,
            mine_fp: None,
            cmp: None,
            cmp_tree: tree::TreeView::default(),
            all_steps: false,
            gear_everything: false,
            engine: engine::DamageEngine::new(engine),
            char_tab: CharTab::Character,
            power: power::PowerView::default(),
            supports_group: None,
            refreshing: HashMap::new(),
            refresh_note: None,
            loadouts: None,
            loadout: None,
            loadout_ch: None,
        }
    }

    /// True once after "Open settings" was clicked.
    pub fn take_go_settings(&mut self) -> bool {
        std::mem::take(&mut self.go_settings)
    }

    /// The build service (the dashboard shows a summary of the current build).
    pub fn service(&self) -> Arc<BuildService> {
        self.svc.clone()
    }

    /// Developer screenshots (offline): the bundled synthetic PoB build, or
    /// `ninja` (pasted poe.ninja JSON), `waiting` (Refresh clipboard watch), `error`,
    /// `empty`, `load` / `code` (load card open), `other` (viewing another build),
    /// `last` (the build saved on this PC), `compare` (the demo library comparing with a
    /// synthetic target), `view` (the target on its own page), `pair` (two saved builds
    /// compared), `library` (adding a build), `edit` (editing a saved build), `nomine`
    /// (a saved build without a build of one's own).
    /// `VALTRIX_DEV_TAB=skills|tree|steps|gear` scrolls to that section;
    /// `defence|passives|supports|conditions` opens that tab of the character;
    /// `similar<n>` opens the "Find similar" popup of the n-th item.
    pub fn dev_fixture(&mut self, state: Option<&str>) {
        if self.offline {
            return;
        }
        self.offline = true;
        self.opened = true;
        self.account = "ExileExample#0000".into();
        self.character = "ExampleChar".into();
        self.league = resolve_league("").to_owned();
        let tab = std::env::var("VALTRIX_DEV_TAB").unwrap_or_default();
        self.char_tab = match tab.as_str() {
            "defence" => CharTab::Defence,
            "passives" => CharTab::Passives,
            "supports" => CharTab::Supports,
            "conditions" => CharTab::Conditions,
            _ => CharTab::Character,
        };
        self.dev_similar = tab.strip_prefix("similar").map(|n| n.parse().unwrap_or(0));
        self.dev_focus = Some(tab).filter(|v| matches!(v.as_str(), "skills" | "quests" | "tree" | "steps" | "gear"));
        self.tree.dev_zoom = std::env::var("VALTRIX_DEV_ZOOM")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        self.cmp_tree.dev_zoom = self.tree.dev_zoom;
        self.dev_weapon_set = std::env::var("VALTRIX_DEV_WEAPON_SET")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|n| matches!(n, 1 | 2));
        self.dev_library(state);
        let pob = valtrix_build::pob::parse_code(DEV_POB).ok().map(|mut c| {
            c.name = "ExampleChar".into();
            c
        });
        let link = Some("pobb.in/Example".to_owned());
        let day = Duration::from_secs(86_400);
        let ago = |d: Duration| SystemTime::now().checked_sub(d);
        let local = |name: &str, folder: &str, class: &str, level: u32, age: Duration| LocalBuild {
            path: PathBuf::from(format!("{name}.xml")),
            name: name.into(),
            folder: folder.into(),
            modified: ago(age),
            class: class.into(),
            level,
        };
        self.svc.insert_local(
            PathBuf::from("Documents/Path of Building (PoE2)/Builds"),
            vec![
                local("ExampleChar", "", "Infernalist", 91, day * 2),
                local("Lightning Spear", "", "Deadeye", 78, day * 9),
                local("Leveling Monk", "Leveling", "Invoker", 35, day * 30),
            ],
        );
        match state {
            // The build saved on this PC (local review shots only; never committed).
            Some("last") => self.svc.load_last(),
            Some("empty") => {
                self.svc.insert(None, Source::PathOfBuilding, None, None);
                self.load_open = true;
            }
            Some("ninja") => self.svc.insert(
                valtrix_build::parse_character(DEV_NINJA).ok(),
                Source::PoeNinja,
                None,
                None,
            ),
            Some("error") => self
                .svc
                .insert(pob, Source::PathOfBuilding, link, Some(ImportError::NotFound)),
            Some("waiting") => {
                self.dev_waiting = true;
                self.load_open = true;
                self.load_tab = LoadTab::Ninja;
                self.svc.insert(pob, Source::PathOfBuilding, link, None);
            }
            Some("load") => {
                self.load_open = true;
                self.load_mode = LoadMode::View;
                self.svc.insert(pob, Source::PathOfBuilding, link, None);
            }
            Some("code") => {
                self.load_open = true;
                self.load_mode = LoadMode::View;
                self.load_tab = LoadTab::Code;
                self.svc.insert(pob, Source::PathOfBuilding, link, None);
            }
            Some("other") => {
                self.svc.insert(pob, Source::PathOfBuilding, link, None);
                self.svc.set_viewing_other(true);
            }
            Some("nomine") => self.svc.insert(None, Source::PathOfBuilding, None, None),
            _ => self.svc.insert(pob, Source::PathOfBuilding, link, None),
        }
    }

    /// Developer screenshots: an in-memory library of synthetic builds. States:
    /// `compare` (the target compared with the user's build), `view` (the target on its
    /// own page), `pair` (a saved build compared with the target), `library` (the add
    /// panel with a pasted code), `edit` (a saved build's edit panel), `nomine` (a saved
    /// build without a build of one's own).
    fn dev_library(&mut self, state: Option<&str>) {
        use valtrix_build::library::Library;
        let mut lib = Library::in_memory(Vec::new());
        let day = 86_400;
        let mini = |class: &str, asc: &str, level: u32, gem: &str| {
            format!(
                r#"<PathOfBuilding2><Build level="{level}" className="{class}" ascendClassName="{asc}" mainSocketGroup="1"/>
                <Skills><Skill mainActiveSkill="1"><Gem nameSpec="{gem}" skillId="{gem}" level="20"/></Skill></Skills></PathOfBuilding2>"#
            )
        };
        let mut add = |text: &str, link: Option<&str>, name: &str, note: &str, age: u64| {
            let ch = valtrix_build::parse_text(text).ok()?;
            let id = lib.add(&ch, text, link.map(str::to_owned), name, note);
            if let Some(b) = lib.builds.iter_mut().find(|b| b.id == id) {
                b.added = b.added.saturating_sub(age);
            }
            Some(id)
        };
        let target = add(
            DEV_TARGET,
            Some("pobb.in/Example2"),
            "Fireball Infernalist — endgame",
            "Synthetic guide build",
            day * 3,
        );
        let copy = add(DEV_POB, None, "", "", day * 12);
        add(
            &mini("Ranger", "Deadeye", 88, "Lightning Spear"),
            None,
            "Lightning Spear Deadeye",
            "",
            day * 20,
        );
        add(
            &mini("Monk", "Invoker", 35, "Falling Thunder"),
            None,
            "Leveling Monk",
            "",
            3600 * 5,
        );
        self.library = lib;
        let Some(target) = target else {
            return;
        };
        // Two steps ticked off, to show both states.
        self.library.set_done(target, "level", true);
        self.library.set_done(target, "sup:fireball:spell echo", true);
        if matches!(state, Some("compare" | "nomine" | "pair")) {
            self.saved_mode = library::SavedMode::Compare;
        }
        match state {
            Some("compare" | "nomine") => self.view = library::PageView::Saved(target),
            Some("view") => {
                self.view = library::PageView::Saved(target);
                self.saved_mode = library::SavedMode::View;
            }
            Some("pair") => {
                self.view = library::PageView::Saved(target);
                if let Some(copy) = copy {
                    self.pair_a = library::Side::Saved(copy);
                }
            }
            Some("library") => {
                self.add.open = true;
                self.add.name = String::new();
                self.paste_into_add(&valtrix_build::pob::encode_code(&mini(
                    "Witch",
                    "Lich",
                    94,
                    "Essence Drain",
                )));
            }
            Some("edit") => {
                self.view = library::PageView::Saved(target);
                if let Some(b) = self.library.get(target) {
                    self.edit = Some(library::EditForm::new(b));
                }
            }
            _ => {}
        }
    }

    /// Draws the page; returns `true` when `cfg` changed.
    pub fn show(&mut self, ui: &mut Ui, cfg: &mut AppConfig) -> bool {
        // The page is being read or worked with: the engine stays for the next question.
        if ui
            .ctx()
            .input(|i| i.viewport().focused == Some(true) || i.pointer.has_pointer())
        {
            self.engine.svc.touch();
        }
        let t = tr(cfg.general.language);
        let s = bt(cfg.general.language);
        let lang = cfg.general.language;
        self.lang = lang;
        if !self.offline {
            // Account lives in Settings → General, the league in Price Checker → Search.
            self.account = cfg.build.account.clone();
            self.league = resolve_league(&cfg.price_check.league).to_owned();
        }
        // Same minimums as the price checker (Settings → Price Checker).
        self.trade_defaults.damage_defence_pct = cfg.price_check.damage_defence_pct;
        self.trade_defaults.core_stat_pct = cfg.price_check.core_stat_pct;
        self.trade_defaults.max_age_days = cfg.price_check.max_listing_age_days;
        if !self.opened {
            // Page opened: the saved build (a saved PoB file is read again) and the
            // list of Path of Building builds. Nothing is read before that.
            self.opened = true;
            self.svc.load_last();
            self.rescan(cfg);
        }
        let mut changed = self.handle_paste(ui, cfg);
        self.handle_drop(ui);
        self.poll_watch(ui.ctx());
        self.poll_close_tab(ui.ctx());
        let st = self.svc.state();
        self.has_saved = st.has_saved;
        if st.data.is_none() && !st.loading {
            self.load_open = true;
        }

        self.engine.svc.set_keep(cfg.build.keep_engine);
        ui.horizontal(|ui| {
            ui.label(sb(t.feat_build_tracker, 26.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(r) = self.profile()
                    && icon_text_button(ui, Icon::External, "poe.ninja", false)
                        .on_hover_text(t.build_open_ninja)
                        .clicked()
                {
                    let _ = open::that(r.page_url());
                }
                ui.add_space(8.0);
                let state = match (cfg.build.keep_engine, self.engine.svc.loaded()) {
                    (true, true) => Some(s.engine_loaded),
                    (true, false) => Some(s.engine_starting),
                    (false, _) => None,
                };
                let tip = match state {
                    Some(st) => format!("{}\n\n{st}", s.keep_engine_tip),
                    None => s.keep_engine_tip.to_owned(),
                };
                if crate::widgets::toggle(ui, &mut cfg.build.keep_engine, s.keep_engine)
                    .on_hover_text(tip)
                    .changed()
                {
                    changed = true;
                    self.engine.svc.set_keep(cfg.build.keep_engine);
                }
            });
        });
        // What the page is for, until there is a build on it: then the room is the build's.
        if st.data.is_none() {
            ui.label(RichText::new(s.page_subtitle).color(skin().text_dim));
        }
        ui.add_space(14.0);

        self.library_strip(ui, t, s, &st);
        ui.add_space(12.0);
        // A build opened on its own replaces the saved build's view.
        if st.viewing_other && matches!(self.view, library::PageView::Saved(_)) && st.loading {
            self.view = library::PageView::Single;
        }
        match self.view {
            library::PageView::Saved(id) => {
                self.saved_bar(ui, s, &st, id);
                if self.watching(WatchFor::Saved(id)) {
                    self.watch_panel(ui, t);
                    ui.add_space(12.0);
                }
                if self.load_open {
                    changed |= self.load_card(ui, t, s, cfg, lang, &st);
                    ui.add_space(14.0);
                }
                if let Some(e) = &st.error {
                    banner(ui, DANGER, t.build_err_title, &error_text(t, s, e));
                    ui.add_space(12.0);
                }
                match self.effective_mode(&st) {
                    library::SavedMode::Compare if st.mine.is_none() && st.loading => loading_state(ui),
                    library::SavedMode::Compare => self.compare_view(ui, t, s, lang, &st, id),
                    library::SavedMode::View => self.saved_view(ui, t, s, lang, &st, id),
                }
            }
            library::PageView::Single => {
                if let Some(ch) = st.data.clone() {
                    self.header(ui, t, s, lang, &ch, &st);
                    ui.add_space(12.0);
                }
                if self.load_open {
                    changed |= self.load_card(ui, t, s, cfg, lang, &st);
                    ui.add_space(14.0);
                }
                if let Some(e) = &st.error {
                    banner(ui, DANGER, t.build_err_title, &error_text(t, s, e));
                    ui.add_space(12.0);
                }
                match st.data.clone() {
                    Some(ch) => self.character_view(ui, t, s, lang, &ch),
                    None if st.loading => loading_state(ui),
                    None => {}
                }
            }
        }
        if let Some(p) = &mut self.similar
            && !p.show(ui.ctx(), t, s, lang, &self.icons, &self.engine.svc)
        {
            self.similar = None;
        }
        changed
    }

    /// The character's poe.ninja page reference (account from Settings).
    fn profile(&self) -> Option<ProfileRef> {
        ProfileRef::new(&self.account, &self.league, &self.character)
    }

    /// Path of Building builds folder: the user's choice, else Path of Building's own.
    fn pob_dir(cfg: &AppConfig) -> Option<PathBuf> {
        let custom = cfg.build.pob_dir.trim();
        if custom.is_empty() {
            valtrix_build::local::default_builds_dir()
        } else {
            Some(PathBuf::from(custom))
        }
    }

    fn rescan(&self, cfg: &AppConfig) {
        if self.offline {
            return;
        }
        if let Some(dir) = Self::pob_dir(cfg) {
            self.svc.scan_local(dir);
        }
    }

    /// Imports from the load card are temporary in "Just view" mode — unless there is
    /// no saved character yet: then the build becomes it.
    fn temp(&self) -> bool {
        self.load_mode == LoadMode::View && self.has_saved
    }

    // -----------------------------------------------------------------------
    // Active character header
    // -----------------------------------------------------------------------

    fn header(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, lang: Language, ch: &Character, st: &BuildState) {
        let tint = if st.viewing_other { accent2() } else { accent() };
        hero_card(ui, tint, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                emblem(ui, ch);
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.horizontal(|ui| {
                        caption(
                            ui,
                            if st.viewing_other {
                                s.viewing_other
                            } else {
                                s.active_character
                            },
                        );
                        if st.viewing_other {
                            status_pill(ui, s.temporary, accent2());
                        }
                    });
                    let name = if ch.name.is_empty() { t.build_unnamed } else { &ch.name };
                    ui.label(sb(name, 24.0).color(skin().text));
                    let mut line = Vec::new();
                    if !ch.class.is_empty() {
                        line.push(ch.class.clone());
                    }
                    if ch.level > 0 {
                        line.push(fmt1(t.build_level_fmt, ch.level));
                    }
                    if !ch.league.is_empty() {
                        line.push(league_display(&ch.league, lang));
                    }
                    line.push(source_text(s, st));
                    ui.label(sb(line.join("  ·  "), 13.5).color(accent_hi()));
                    let summary = tree::summary_line(s, ch);
                    ui.label(RichText::new(summary).size(12.0).color(skin().text_faint));
                });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    ui.vertical(|ui| {
                        ui.with_layout(Layout::top_down(Align::Max), |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            if let Some(w) = updated_text(t, s, st) {
                                ui.label(RichText::new(w).size(12.0).color(skin().text_faint));
                            }
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if st.viewing_other && st.has_saved {
                                        if primary_button(ui, s.back_to_mine).clicked() {
                                            self.svc.back_to_saved();
                                            self.load_open = false;
                                        }
                                    } else if ghost_button(ui, s.load_other).clicked() {
                                        self.open_load(LoadMode::View);
                                    }
                                    if !st.viewing_other && ghost_button(ui, s.change_character).clicked() {
                                        self.open_load(LoadMode::Mine);
                                    }
                                    self.refresh_button(ui, t, s, st);
                                });
                            });
                        });
                    });
                });
            });
            if self.watching(WatchFor::Mine) && !self.load_open {
                ui.add_space(10.0);
                self.watch_panel(ui, t);
            }
        });
    }

    fn open_load(&mut self, mode: LoadMode) {
        if self.load_open && self.load_mode == mode {
            self.load_open = false;
        } else {
            self.load_open = true;
            self.load_mode = mode;
        }
    }

    /// Refresh: re-imports from the build's source — a local file is read again, a
    /// poe.ninja character goes through the copy-code flow; a pasted code has nothing
    /// to refresh from.
    fn refresh_button(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, st: &BuildState) {
        let file = st.file.clone();
        // A build that came through poe.ninja's "Copy code" carries the character name.
        let from_ninja = st.source == Some(Source::PoeNinja)
            || st
                .data
                .as_ref()
                .is_some_and(|c| !c.name.is_empty() && c.name.eq_ignore_ascii_case(self.character.trim()));
        let ninja = file.is_none() && from_ninja && self.profile().is_some() && !st.viewing_other;
        let can = !self.offline && !st.loading && (file.is_some() || ninja);
        let tip = if file.is_some() {
            s.refresh_file_tip
        } else if ninja {
            t.build_refresh_tip
        } else {
            s.refresh_none_tip
        };
        let resp = ui.add_enabled_ui(can, |ui| icon_text_button(ui, Icon::Refresh, t.build_refresh, true));
        if resp.inner.on_hover_text(tip).clicked() {
            if let Some(path) = file {
                self.svc.import_file(path, st.viewing_other);
            } else if ninja {
                self.start_watch();
            }
        }
    }

    // -----------------------------------------------------------------------
    // Load card
    // -----------------------------------------------------------------------

    fn load_card(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, cfg: &mut AppConfig, lang: Language, st: &BuildState) -> bool {
        let mut changed = false;
        let has_build = st.data.is_some();
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let title = match (has_build, self.load_mode) {
                    (false, _) => s.load_title_first,
                    (true, LoadMode::Mine) => s.load_title_mine,
                    (true, LoadMode::View) => s.load_title_other,
                };
                ui.label(sb(title, 16.0).color(skin().text));
                if has_build {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_button(ui, s.hide).clicked() {
                            self.load_open = false;
                        }
                    });
                }
            });
            ui.add_space(2.0);
            let intro = match (has_build, self.load_mode) {
                (false, _) => s.load_intro_first,
                (true, LoadMode::Mine) => s.load_intro_mine,
                (true, LoadMode::View) => s.load_intro_other,
            };
            ui.label(RichText::new(intro).size(12.5).color(skin().text_dim));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let n = st.local.builds.len();
                let local_label = if n > 0 {
                    format!("{}  {n}", s.tab_local)
                } else {
                    s.tab_local.to_owned()
                };
                segmented(
                    ui,
                    &mut self.load_tab,
                    &[
                        (LoadTab::Local, local_label.as_str()),
                        (LoadTab::Code, s.tab_code),
                        (LoadTab::Ninja, "poe.ninja"),
                    ],
                );
                if has_build {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        segmented(
                            ui,
                            &mut self.load_mode,
                            &[(LoadMode::View, s.mode_view), (LoadMode::Mine, s.mode_mine)],
                        )
                        .on_hover_text(s.mode_tip);
                        ui.label(RichText::new(s.open_as).size(12.0).color(skin().text_faint));
                    });
                }
            });
            ui.add_space(12.0);
            match self.load_tab {
                LoadTab::Local => changed |= self.local_tab(ui, t, s, cfg, st),
                LoadTab::Code => changed |= self.code_tab(ui, t, s, cfg),
                LoadTab::Ninja => changed |= self.ninja_tab(ui, t, s, cfg, lang),
            }
        });
        changed
    }

    fn local_tab(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, cfg: &mut AppConfig, st: &BuildState) -> bool {
        let mut changed = false;
        let list = &st.local;
        ui.horizontal(|ui| {
            ui.label(sb(s.local_title, 13.5).color(skin().text));
            if list.scanning {
                ui.add(egui::Spinner::new().size(12.0).color(accent()));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let resp = ui.add_enabled_ui(!self.offline && !list.scanning, |ui| {
                    icon_text_button(ui, Icon::Refresh, t.build_refresh, false)
                });
                if resp.inner.on_hover_text(s.local_refresh_tip).clicked() {
                    self.rescan(cfg);
                    // The selected build is read again too.
                    if let Some(p) = st.file.clone().filter(|_| st.source == Some(Source::LocalFile)) {
                        self.svc.import_file(p, st.viewing_other);
                    }
                }
                if ghost_button(ui, s.change_folder).clicked() {
                    self.dir_edit = match self.dir_edit {
                        Some(_) => None,
                        None => Some(cfg.build.pob_dir.clone()),
                    };
                }
            });
        });
        ui.label(RichText::new(s.local_hint).size(12.0).color(skin().text_faint));
        if let Some(dir) = &list.dir {
            ui.label(
                RichText::new(dir.display().to_string())
                    .size(12.0)
                    .monospace()
                    .color(skin().text_faint),
            );
        }
        if let Some(mut edit) = self.dir_edit.take() {
            ui.add_space(6.0);
            let mut keep = true;
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 160.0).max(200.0);
                let r = ui.add(
                    egui::TextEdit::singleline(&mut edit)
                        .hint_text(s.folder_hint)
                        .desired_width(w)
                        .margin(vec2(10.0, 6.0)),
                );
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                paste_menu(&r, t.btn_paste);
                if primary_button(ui, s.use_folder).clicked() || enter {
                    cfg.build.pob_dir = edit.trim().to_owned();
                    changed = true;
                    keep = false;
                }
                if ghost_button(ui, s.default_folder).clicked() {
                    cfg.build.pob_dir.clear();
                    changed = true;
                    keep = false;
                }
            });
            if keep {
                self.dir_edit = Some(edit);
            } else {
                self.rescan(cfg);
            }
        }
        ui.add_space(8.0);
        if let Some(e) = &list.error {
            ui.label(RichText::new(fmt1(s.local_error_fmt, e)).size(12.0).color(WARN));
            return changed;
        }
        if list.builds.is_empty() {
            if list.scanned {
                ui.label(RichText::new(s.local_empty).size(12.5).color(skin().text_dim));
            }
            return changed;
        }
        let shown = st.file.as_deref();
        Frame::new()
            .fill(skin().bg1)
            .stroke(Stroke::new(1.0, skin().border_soft))
            .corner_radius(CornerRadius::same(R_MD))
            .inner_margin(Margin::same(4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (i, b) in list.builds.iter().enumerate() {
                            let current = shown == Some(b.path.as_path());
                            if ui.push_id(i, |ui| local_row(ui, s, b, current)).inner.clicked() {
                                self.svc.import_file(b.path.clone(), self.temp());
                                self.load_open = false;
                            }
                        }
                    });
            });
        changed
    }

    fn code_tab(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, cfg: &mut AppConfig) -> bool {
        let mut changed = false;
        ui.label(sb(s.code_title, 13.5).color(skin().text));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let field_w = (ui.available_width() - 100.0).max(200.0);
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.code)
                    .hint_text(t.build_code_hint)
                    .desired_width(field_w)
                    .margin(vec2(10.0, 6.0)),
            );
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            // A pasted code / link imports right away.
            if r.changed()
                && valtrix_build::pob::classify(&self.code).is_some_and(|i| !matches!(i, Input::NinjaJson(_)))
            {
                let text = std::mem::take(&mut self.code);
                changed |= self.apply_text(&text, cfg, false);
            }
            paste_menu(&r, t.btn_paste);
            if primary_button(ui, t.build_import).clicked() || (enter && !self.code.trim().is_empty()) {
                let text = self.code.clone();
                if self.apply_text(&text, cfg, false) || self.input_error.is_none() {
                    self.code.clear();
                }
            }
        });
        ui.add_space(4.0);
        ui.label(RichText::new(s.code_help).size(12.0).color(skin().text_faint));
        if let Some(e) = self.input_error {
            ui.add_space(4.0);
            ui.label(RichText::new(e).size(12.0).color(DANGER));
        }
        ui.add_space(12.0);
        drop_zone(ui, s);
        changed
    }

    fn ninja_tab(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, cfg: &mut AppConfig, lang: Language) -> bool {
        let mut changed = false;
        ui.label(sb(t.build_ninja_caption, 13.5).color(skin().text));
        ui.label(RichText::new(s.ninja_hint).size(12.0).color(skin().text_faint));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.character)
                    .hint_text(t.build_character_hint)
                    .desired_width(260.0)
                    .margin(vec2(10.0, 6.0)),
            );
            if r.changed() {
                let text = self.character.clone();
                changed |= self.apply_text(&text, cfg, true);
            }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            paste_menu(&r, t.btn_paste);
            let can = self.profile().is_some() && !self.offline;
            let resp = ui.add_enabled_ui(can, |ui| icon_text_button(ui, Icon::Refresh, s.copy_code_flow, true));
            if resp.inner.on_hover_text(t.build_refresh_tip).clicked() || (enter && can) {
                self.start_watch();
            }
        });
        ui.add_space(6.0);
        if self.account.trim().is_empty() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(t.build_no_account).size(12.5).color(WARN));
                if ghost_button(ui, t.build_open_settings).clicked() {
                    self.go_settings = true;
                }
            });
        } else {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(fmt2(
                        t.build_account_line_fmt,
                        &self.account,
                        league_display(&self.league, lang),
                    ))
                    .size(12.0)
                    .color(skin().text_faint),
                );
                if let Some(url) = account_page_url(&self.account) {
                    ui.add_space(8.0);
                    if link(ui, t.build_char_list)
                        .on_hover_text(t.build_char_list_tip)
                        .clicked()
                    {
                        let _ = open::that(url);
                    }
                }
            });
        }
        if self.watching(WatchFor::Mine) || self.dev_waiting {
            ui.add_space(10.0);
            self.watch_panel(ui, t);
        } else if self.watch_timed_out {
            ui.add_space(8.0);
            ui.label(RichText::new(t.build_watch_timeout).size(12.0).color(WARN));
        }
        changed
    }

    /// Text typed / pasted into a field (or Ctrl+V on the page): a poe.ninja profile
    /// link fills account + character; a PoB code / link / XML / tree link / poe.ninja
    /// JSON is imported; anything else is a character name (character field only).
    fn apply_text(&mut self, text: &str, cfg: &mut AppConfig, character_field: bool) -> bool {
        let s = text.trim();
        if s.contains("poe.ninja/")
            && let Some(link) = parse_link(s)
        {
            self.account = account_display(&link.account);
            cfg.build.account = self.account.clone();
            if let Some(c) = link.character {
                self.character = c;
            } else if character_field {
                self.character = cfg.build.character.clone();
            }
            cfg.build.character = self.character.clone();
            self.input_error = None;
            return true;
        }
        if self.svc.import(s, None, self.temp()) {
            self.input_error = None;
            if character_field {
                // The field keeps the character name, not the code.
                self.character = cfg.build.character.clone();
            }
            self.load_open = false;
            return false;
        }
        if character_field {
            self.character = text.to_owned();
            cfg.build.character = s.to_owned();
            self.input_error = None;
            true
        } else {
            if !s.is_empty() {
                self.input_error = Some(tr(cfg.general.language).build_not_code);
            }
            false
        }
    }

    /// Ctrl+V outside text fields: a code / link / poe.ninja JSON is imported.
    fn handle_paste(&mut self, ui: &Ui, cfg: &mut AppConfig) -> bool {
        if ui.ctx().memory(|m| m.focused().is_some()) {
            return false;
        }
        let pasted = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Paste(s) => Some(s.clone()),
                _ => None,
            })
        });
        // The "Add build" panel is open: the pasted build (or its page) goes there.
        if self.add.open
            && let Some(text) = pasted
                .as_deref()
                .filter(|t| valtrix_build::pob::classify(t).is_some() || character_page(t).is_some())
        {
            self.paste_into_add(text);
            return false;
        }
        match pasted {
            Some(text) if valtrix_build::pob::classify(&text).is_some() || text.contains("poe.ninja/") => {
                self.apply_text(&text, cfg, false)
            }
            _ => false,
        }
    }

    /// A `.build` (in-game Build Planner) or `.xml` (Path of Building) file dropped on
    /// the window by the user. Only dropped files are read; no folder is scanned.
    fn handle_drop(&mut self, ui: &Ui) {
        let dropped: Vec<PathBuf> = ui.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_owned()).collect());
        for path in dropped {
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if matches!(ext.as_str(), "build" | "xml") {
                self.svc.import_file(path, self.temp());
                self.load_open = false;
                break;
            }
        }
    }

    /// Refresh (poe.ninja): opens the character's poe.ninja page and starts watching
    /// the clipboard for the Path of Building code the user copies there.
    fn start_watch(&mut self) {
        let Some(r) = self.profile() else {
            return;
        };
        self.watch_page(&r.page_url(), r.character, WatchFor::Mine);
    }

    fn watching(&self, target: WatchFor) -> bool {
        self.watch.as_ref().is_some_and(|w| w.target == target)
    }

    /// Opens a character's poe.ninja page, reads its code from the page and, in case the
    /// browser does not let it, watches the clipboard for the code.
    fn watch_page(&mut self, url: &str, name: String, target: WatchFor) {
        let _ = open::that(url);
        let now = Instant::now();
        self.watch_timed_out = false;
        let seq = clipboard_seq();
        let wanted = name.to_lowercase();
        let wake = self.ctx.clone();
        let page = PageWatch::start(
            Wanted {
                page: Box::new(move |url| character_page(url).is_some_and(|(_, n)| n.to_lowercase() == wanted)),
                field: "Path of Building",
                text: valtrix_build::pob::looks_like_code,
                button: (target == WatchFor::Mine).then_some(NINJA_REFRESH),
                timeout: WATCH_FOR,
            },
            move || wake.request_repaint(),
        );
        self.watch = Some(Watch {
            page,
            target,
            started: now,
            next_poll: now + WATCH_POLL,
            seq,
            baseline: if seq.is_some() {
                None
            } else {
                valtrix_platform::capture::read_clipboard_text().map(|s| text_hash(s.trim()))
            },
            name,
        });
    }

    /// While a watch runs: a new PoB code / link on the clipboard (different from the one
    /// at Refresh time) is imported and ends the watch; the poe.ninja tab it was copied
    /// from is closed when it is still in front, and Valtrix comes forward.
    fn poll_watch(&mut self, ctx: &egui::Context) {
        let Some(w) = self.watch.as_mut() else {
            return;
        };
        let now = Instant::now();
        if now.duration_since(w.started) >= WATCH_FOR {
            match w.target {
                WatchFor::Saved(id) => {
                    self.refresh_note = Some((id, Some(tr(self.lang).build_watch_timeout.to_owned()), now));
                }
                WatchFor::Mine | WatchFor::Add => self.watch_timed_out = true,
            }
            self.watch = None;
            return;
        }
        ctx.request_repaint_after(WATCH_POLL);
        if let Some(found) = w.page.take() {
            let (target, name) = (w.target, w.name.clone());
            if self.take_code(target, &name, found.text.trim()) {
                tracing::info!("code read from the poe.ninja page");
                self.watch = None;
                self.close_tab = Some((found.window, now));
                self.poll_close_tab(ctx);
            }
            return;
        }
        if now < w.next_poll {
            return;
        }
        w.next_poll = now + WATCH_POLL;
        let seq = clipboard_seq();
        if seq.is_some() && seq == w.seq {
            return;
        }
        w.seq = seq;
        let Some(text) = valtrix_platform::capture::read_clipboard_text() else {
            return;
        };
        let text = text.trim();
        if Some(text_hash(text)) == w.baseline {
            return;
        }
        let is_pob = matches!(
            valtrix_build::pob::classify(text),
            Some(Input::Code(_) | Input::Link(_) | Input::Xml(_))
        );
        if is_pob {
            let (target, name) = (w.target, w.name.clone());
            if self.take_code(target, &name, text) {
                self.watch = None;
                // Only a code copied in the browser in front: that tab is done with.
                self.close_tab = valtrix_platform::capture::copied_from_browser().map(|w| (w, now));
                if self.close_tab.is_none() {
                    tracing::info!("tab left open: the code was not copied in a browser window in front");
                }
                self.poll_close_tab(ctx);
            }
        }
    }

    /// Hands the code over to whoever waits for it; false when it is not a build.
    fn take_code(&mut self, target: WatchFor, name: &str, text: &str) -> bool {
        match target {
            WatchFor::Mine => {
                let ok = self.svc.import(text, Some(name), false);
                self.load_open &= !ok;
                ok
            }
            WatchFor::Saved(id) => match self.svc.resolve(text) {
                Some(ticket) => {
                    self.refreshing.insert(ticket, id);
                    self.refresh_note = None;
                    true
                }
                None => false,
            },
            WatchFor::Add => {
                self.add.open = true;
                self.paste_into_add(text);
                true
            }
        }
    }

    /// Closes the tab the code was copied in (waits a moment for Ctrl to be released after
    /// Ctrl+C) and brings Valtrix forward.
    fn poll_close_tab(&mut self, ctx: &egui::Context) {
        use valtrix_platform::capture::{CloseTab, close_tab};
        let Some((window, since)) = &self.close_tab else {
            return;
        };
        match close_tab(window) {
            CloseTab::KeysHeld if since.elapsed() < Duration::from_secs(2) => {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            CloseTab::Closed => ctx.send_viewport_cmd(egui::ViewportCommand::Focus),
            other => tracing::info!("tab left open: {other:?}"),
        }
        self.close_tab = None;
    }

    fn watch_panel(&mut self, ui: &mut Ui, t: &Tr) {
        let left = self
            .watch
            .as_ref()
            .map_or(WATCH_FOR, |w| WATCH_FOR.saturating_sub(w.started.elapsed()))
            .as_secs();
        Frame::new()
            .fill(accent().gamma_multiply(0.06))
            .stroke(Stroke::new(1.0, accent().gamma_multiply(0.3)))
            .corner_radius(CornerRadius::same(R_MD))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(14.0).color(accent()));
                    ui.label(sb(t.build_watch_title, 13.0).color(skin().text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_button(ui, t.build_cancel).clicked() {
                            self.watch = None;
                            self.dev_waiting = false;
                        }
                        ui.label(
                            RichText::new(format!("{}:{:02}", left / 60, left % 60))
                                .monospace()
                                .color(skin().text_dim),
                        );
                    });
                });
                ui.label(RichText::new(t.build_watch_hint).size(12.0).color(skin().text_dim));
            });
    }

    // -----------------------------------------------------------------------
    // Character
    // -----------------------------------------------------------------------

    fn character_view(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, lang: Language, ch: &Character) {
        // A newly shown character always opens on weapon set I.
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (&ch.name, &ch.class, ch.level, ch.weapon_set, ch.equipment.len()).hash(&mut h);
        ch.equipment.iter().for_each(|i| i.title().hash(&mut h));
        let key = h.finish();
        if key != self.weapon_set_for {
            self.weapon_set_for = key;
            self.weapon_set = self.dev_weapon_set.unwrap_or(1);
            self.supports_group = None;
            self.power.reset();
            self.loadout = None;
            self.loadout_ch = None;
        }
        // Another loadout of the build: its tree, items, skills and options, with the
        // sheet from the engine (the saved numbers belong to the saved loadout).
        let lists = self.loadouts_of(ch);
        let switched = self.loadout_character(ch, &lists);
        let waiting_sheet = self.loadout_ch.as_ref().is_some_and(|c| !c.3) && switched.is_some();
        let ch: &Character = switched.as_deref().unwrap_or(ch);
        // The build stage: on the tabs' row when both fit there, else on a row of its own.
        let active = lists.iter().position(|l| l.active).unwrap_or(0);
        let mut pick = self.loadout.unwrap_or(active);
        let options: Vec<(usize, String)> = lists.iter().enumerate().map(|(i, l)| (i, l.title.clone())).collect();
        let stage_inline = lists.len() > 1 && ch.pob_xml.is_some() && ui.available_width() >= 800.0;
        let stage = |ui: &mut Ui, pick: &mut usize, width: f32| {
            ui.label(RichText::new(s.loadout_label).size(12.5).color(skin().text_dim));
            let changed = dropdown(ui, "build-loadout", width, pick, &options)
                .on_hover_text(s.loadout_tip)
                .changed();
            if *pick != active {
                ui.label(RichText::new(s.loadout_other).size(12.0).color(WARN));
            }
            changed
        };
        let mut picked = false;
        if lists.len() > 1 && !stage_inline {
            ui.horizontal(|ui| picked = stage(ui, &mut pick, 260.0));
            ui.add_space(10.0);
        }
        // Every skill's damage for the shown weapon set, once the Path of Building
        // engine has calculated it.
        let (merged, calc) = self.engine.merged(ch, self.weapon_set);
        let ch: &Character = merged.as_deref().unwrap_or(ch);
        let xml = ch.pob_xml.clone();

        // Tabs: the engine's tabs only for Path of Building builds.
        if xml.is_some() {
            let tabs = [
                (CharTab::Character, s.tab_character),
                (CharTab::Defence, s.tab_defence),
                (CharTab::Passives, s.tab_passives),
                (CharTab::Supports, s.tab_supports),
                (CharTab::Conditions, s.tab_conditions),
            ];
            ui.horizontal(|ui| {
                segmented(ui, &mut self.char_tab, &tabs);
                let changes = self.engine.svc.config_changes(xml.as_deref().unwrap_or_default()).len();
                if changes > 0 {
                    ui.add_space(8.0);
                    ui.label(RichText::new(fmt1(s.cond_changed_fmt, changes)).size(12.0).color(WARN))
                        .on_hover_text(s.cond_changed_tip);
                }
                if self.engine.svc.busy() {
                    ui.add_space(8.0);
                    ui.add(egui::Spinner::new().size(13.0).color(accent()));
                    if !stage_inline {
                        ui.label(RichText::new(s.engine_working).size(12.0).color(skin().text_faint));
                    }
                }
                if stage_inline {
                    ui.add_space(16.0);
                    picked = stage(ui, &mut pick, 200.0);
                }
            });
            ui.add_space(12.0);
        } else {
            self.char_tab = CharTab::Character;
        }
        if picked || lists.len() > 1 && Some(pick) != self.loadout && pick != active {
            self.loadout = Some(pick);
            self.power.reset();
            self.supports_group = None;
        }

        match (self.char_tab, &xml) {
            (CharTab::Defence, Some(xml)) => {
                if let Some(node) = defence::show(ui, s, lang, &self.icons, &self.engine.svc, xml) {
                    self.power.plan = Some(node);
                    self.power.heat = power::Heat::Defence;
                    self.char_tab = CharTab::Passives;
                }
            }
            (CharTab::Passives, Some(xml)) => {
                power::show(ui, s, &self.icons, &self.engine.svc, xml, &mut self.power);
                ui.add_space(14.0);
                let overlay = self.power.overlay(s, &self.engine.svc, xml);
                self.tree.show_with(ui, s, &self.icons, ch, overlay.as_ref());
                if let Some(id) = self.tree.clicked.take() {
                    let allocated = ch.tree.as_ref().map_or(&[][..], |t| t.nodes.as_slice());
                    self.power.click(id, allocated);
                }
            }
            (CharTab::Supports, Some(xml)) => {
                supports::show(ui, s, &self.icons, &self.engine.svc, xml, ch, &mut self.supports_group)
            }
            (CharTab::Conditions, Some(xml)) => conditions::show(ui, s, lang, &self.engine.svc, xml),
            _ => self.character_tab(ui, t, s, lang, ch, calc, waiting_sheet),
        }
        ui.add_space(12.0);
        ui.label(RichText::new(s.data_note).size(12.0).italics().color(skin().text_faint));
    }

    /// Paper doll, character sheet, skills and the tree.
    #[allow(clippy::too_many_arguments)]
    fn character_tab(
        &mut self,
        ui: &mut Ui,
        t: &Tr,
        s: &Bt,
        lang: Language,
        ch: &Character,
        calc: engine::Status,
        waiting_sheet: bool,
    ) {
        // Where the sheet's numbers come from (Path of Building builds).
        let sources = ch
            .pob_xml
            .as_ref()
            .and_then(|xml| self.engine.svc.breakdown(xml).ready().cloned());
        let sources = sources.as_deref().map(Vec::as_slice);
        // Character screen: paper doll left, sheet right (stacked when narrow).
        let gap = 12.0;
        let avail = ui.available_width();
        let mut trade = self.trade_ctx(lang);
        trade.xml = ch.pob_xml.clone();
        if let Some(i) = self.dev_similar.take()
            && let Some(item) = ch.equipment.get(i)
        {
            trade.open(item);
        }
        if avail >= 760.0 {
            let doll_w = (avail * 0.52).clamp(380.0, 560.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.vertical(|ui| {
                    ui.set_width(doll_w);
                    let pair = Some(Pair::new("character-cards", 0));
                    doll::doll_card(ui, t, s, &self.icons, ch, &mut self.weapon_set, Some(&trade), pair);
                });
                ui.vertical(|ui| {
                    ui.set_width(avail - doll_w - gap);
                    let pair = Some(Pair::new("character-cards", 1));
                    sheet::sheet_card(ui, s, lang, ch, pair, sources, waiting_sheet);
                });
            });
        } else {
            doll::doll_card(ui, t, s, &self.icons, ch, &mut self.weapon_set, Some(&trade), None);
            ui.add_space(gap);
            sheet::sheet_card(ui, s, lang, ch, None, sources, waiting_sheet);
        }
        self.open_similar(&trade);
        if !ch.notes.is_empty() {
            ui.add_space(12.0);
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                let lines = ch.notes.lines().count();
                section(ui, "build-notes", s.notes_title, Some(lines.to_string()), false, |ui| {
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .id_salt("build-notes-scroll")
                        .max_height(360.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(&ch.notes).size(12.5).color(skin().text_dim))
                                    .wrap()
                                    .selectable(true),
                            );
                        });
                });
            });
        }
        self.dev_scroll(ui, "quests");
        quests::quests_card(ui, s, ch);
        ui.add_space(20.0);
        self.dev_scroll(ui, "skills");
        gems::skills_section(ui, t, s, lang, &self.icons, ch, self.weapon_set, calc);
        ui.add_space(20.0);
        self.dev_scroll(ui, "tree");
        self.tree.show(ui, s, &self.icons, ch);
    }

    /// The shown build's loadouts (empty: nothing to switch).
    fn loadouts_of(&mut self, ch: &Character) -> Arc<Vec<valtrix_build::pob::Loadout>> {
        let Some(xml) = &ch.pob_xml else {
            self.loadouts = None;
            return Arc::default();
        };
        let key = crate::engine::build_key(xml);
        match &self.loadouts {
            Some((k, l)) if *k == key => l.clone(),
            _ => {
                let l = Arc::new(valtrix_build::pob::loadouts(xml));
                self.loadouts = Some((key, l.clone()));
                l
            }
        }
    }

    /// `ch` with the picked loadout, when it is not the one the build was saved with.
    fn loadout_character(&mut self, ch: &Character, lists: &[valtrix_build::pob::Loadout]) -> Option<Arc<Character>> {
        let idx = self.loadout?;
        let (xml, lo) = (ch.pob_xml.as_ref()?, lists.get(idx)?);
        if lo.active {
            return None;
        }
        let addr = ch as *const Character as usize;
        if !self.loadout_ch.as_ref().is_some_and(|c| c.0 == addr && c.1 == idx) {
            let new_xml = valtrix_build::pob::with_loadout(xml, lo);
            let mut c = valtrix_build::pob::parse_xml(&new_xml).ok()?;
            c.name.clone_from(&ch.name);
            c.account.clone_from(&ch.account);
            c.league.clone_from(&ch.league);
            self.loadout_ch = Some((addr, idx, Arc::new(c), false));
        }
        let (_, _, c, filled) = self.loadout_ch.as_mut()?;
        if !*filled
            && let Some(xml) = c.pob_xml.clone()
            && let Some(sheet) = self.engine.svc.sheet(&xml).ready()
        {
            let mut full = (**c).clone();
            full.stats = valtrix_build::Stats::from_pairs(sheet.to_vec());
            *c = Arc::new(full);
            *filled = true;
        }
        Some(c.clone())
    }

    /// What a clickable item needs to open its "Find similar" popup.
    fn trade_ctx(&self, lang: Language) -> trade::TradeCtx {
        trade::TradeCtx {
            league: self.league.clone(),
            league_name: league_display(&self.league, lang),
            defaults: self.trade_defaults,
            picked: std::cell::RefCell::default(),
            xml: None,
        }
    }

    /// Opens the "Find similar" popup for the item clicked this frame, if any.
    fn open_similar(&mut self, trade: &trade::TradeCtx) {
        if let Some(item) = trade.picked.take() {
            self.similar = similar::Similar::new(&item, trade);
            if self.similar.is_none() {
                tracing::warn!("no trade search for item {:?}", item.title());
            }
        }
    }

    /// Developer screenshots: keeps `section` at the top of the view.
    fn dev_scroll(&self, ui: &mut Ui, section: &str) {
        if self.dev_focus.as_deref() == Some(section) {
            ui.scroll_to_cursor(Some(Align::TOP));
        }
    }
}

// ---------------------------------------------------------------------------
// Pieces
// ---------------------------------------------------------------------------

fn source_text(s: &Bt, st: &BuildState) -> String {
    let base = match st.source {
        Some(Source::PoeNinja) => "poe.ninja",
        Some(Source::LocalFile) => s.src_local,
        Some(Source::TreeLink) => s.src_tree,
        Some(Source::Planner) => s.src_planner,
        _ => s.src_code,
    };
    match &st.link {
        Some(l) => format!("{base} ({l})"),
        None => base.to_owned(),
    }
}

/// "Updated 3 days ago" — for a local file its modification time.
fn updated_text(t: &Tr, s: &Bt, st: &BuildState) -> Option<String> {
    if st.loading {
        return Some(t.build_loading.to_owned());
    }
    let age = st.imported_at?.elapsed().ok()?;
    Some(if age.as_secs() < 60 {
        s.updated_now.to_owned()
    } else {
        fmt1(s.updated_fmt, age_text(s, age.as_secs()))
    })
}

/// League slug or id → display name in the interface language (slug when unknown).
fn league_display(league: &str, lang: Language) -> String {
    let slug = league_slug(league);
    LEAGUES.iter().find(|l| league_slug(l.id) == slug).map_or_else(
        || league.to_owned(),
        |l| l.name(crate::i18n::data_lang(lang)).to_owned(),
    )
}

fn error_text(t: &Tr, s: &Bt, e: &ImportError) -> String {
    match e {
        ImportError::Invalid(m) => fmt1(t.build_err_invalid_fmt, m),
        ImportError::NotFound => t.build_err_link_notfound.to_owned(),
        ImportError::Http(status) => fmt1(t.build_err_http_fmt, status),
        ImportError::Network(m) => fmt1(t.build_err_network_fmt, m),
        ImportError::File(m) => fmt1(s.err_file_fmt, m),
    }
}

/// One Path of Building build in the local list.
fn local_row(ui: &mut Ui, s: &Bt, b: &LocalBuild, current: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    if current || h > 0.0 {
        p.rect_filled(
            rect,
            CornerRadius::same(R_SM),
            if current {
                accent().gamma_multiply(0.08 + 0.04 * h)
            } else {
                skin().bg3.gamma_multiply(h)
            },
        );
    }
    if current {
        let bar = Rect::from_min_size(
            pos2(rect.left() + 2.0, rect.top() + 10.0),
            vec2(2.5, rect.height() - 20.0),
        );
        gradient_rect(p, bar, 1, 1.0);
    }
    // File glyph.
    let icon = Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(16.0, 16.0));
    paint_icon(
        p,
        icon,
        Icon::Doc,
        lerp_color(skin().text_faint, accent_hi(), h.max(if current { 1.0 } else { 0.0 })),
    );
    let x = rect.left() + 40.0;
    let right_w = 170.0;
    let w = (rect.width() - 40.0 - right_w - 10.0).max(60.0);
    let mut title = b.name.clone();
    if !b.folder.is_empty() {
        title = format!("{}/{}", b.folder, b.name);
    }
    let title_g = truncated(ui, &title, semibold(13.0), skin().text, w);
    let mut sub = vec!["Path of Building".to_owned()];
    if !b.class.is_empty() {
        sub.push(if b.level > 0 {
            format!("{} {}", b.class, b.level)
        } else {
            b.class.clone()
        });
    }
    let sub_g = truncated(ui, &sub.join("  ·  "), FontId::proportional(12.0), skin().text_faint, w);
    let p = ui.painter();
    let top = rect.center().y - (title_g.size().y + sub_g.size().y) / 2.0;
    let th = title_g.size().y;
    p.galley(pos2(x, top), title_g, skin().text);
    p.galley(pos2(x, top + th), sub_g, skin().text_faint);
    let when = b
        .modified
        .and_then(|m| m.elapsed().ok())
        .map(|a| fmt1(s.modified_fmt, age_text(s, a.as_secs())))
        .unwrap_or_default();
    p.text(
        pos2(rect.right() - 12.0, rect.center().y),
        Align2::RIGHT_CENTER,
        if current { s.shown_now.to_owned() } else { when },
        FontId::proportional(12.0),
        if current { accent_hi() } else { skin().text_faint },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(b.path.display().to_string())
}

/// Dashed area that accepts dropped `.build` / `.xml` files (the whole page does).
fn drop_zone(ui: &mut Ui, s: &Bt) {
    let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
    let t = anim(ui.ctx(), ui.scope_id().with("drop"), hovering, 0.14);
    let p = ui.painter();
    p.rect_filled(
        rect,
        CornerRadius::same(R_MD),
        lerp_color(skin().bg1, accent().gamma_multiply(0.10), t),
    );
    let color = lerp_color(skin().border, accent(), t);
    dashed_rect(p, rect.shrink(0.5), color);
    paint_icon(
        p,
        Rect::from_center_size(pos2(rect.left() + 30.0, rect.center().y), vec2(20.0, 20.0)),
        Icon::Doc,
        lerp_color(skin().text_faint, accent_hi(), t),
    );
    p.text(
        pos2(rect.left() + 52.0, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        s.drop_title,
        semibold(13.0),
        lerp_color(skin().text, accent_hi(), t),
    );
    p.text(
        pos2(rect.left() + 52.0, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        s.drop_hint,
        FontId::proportional(12.0),
        skin().text_faint,
    );
}

fn dashed_rect(p: &egui::Painter, r: Rect, color: Color32) {
    let st = Stroke::new(1.0, color);
    let dash = 6.0;
    let gap = 4.0;
    let mut lines = Vec::new();
    for (a, b) in [
        (r.left_top(), r.right_top()),
        (r.right_top(), r.right_bottom()),
        (r.right_bottom(), r.left_bottom()),
        (r.left_bottom(), r.left_top()),
    ] {
        lines.extend(egui::Shape::dashed_line(&[a, b], st, dash, gap));
    }
    p.extend(lines);
}

fn loading_state(ui: &mut Ui) {
    let w = ui.available_width();
    skeleton(ui, w, 130.0);
    ui.add_space(14.0);
    ui.horizontal_top(|ui| {
        let third = (w - 28.0) / 3.0;
        for _ in 0..3 {
            ui.vertical(|ui| {
                for _ in 0..4 {
                    skeleton(ui, third, 46.0);
                    ui.add_space(6.0);
                }
            });
        }
    });
}

/// Round class emblem: gradient ring, class initial, level badge.
fn emblem(ui: &mut Ui, ch: &Character) {
    let (r, _) = ui.allocate_exact_size(vec2(76.0, 80.0), Sense::hover());
    let p = ui.painter();
    let c = r.center() - vec2(0.0, 4.0);
    glow(p, Rect::from_center_size(c, vec2(40.0, 40.0)), 20, accent(), 0.7);
    p.circle_filled(c, 32.0, skin().bg1);
    // Gradient ring: short segments from accent to accent2.
    let n = 48;
    for i in 0..n {
        let a0 = i as f32 / n as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let a1 = (i + 1) as f32 / n as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let k = (i as f32 / n as f32 * 2.0 - 1.0).abs();
        let col = lerp_color(accent2(), accent(), k);
        p.line_segment(
            [c + vec2(a0.cos(), a0.sin()) * 32.0, c + vec2(a1.cos(), a1.sin()) * 32.0],
            Stroke::new(2.0, col),
        );
    }
    let base = if ch.base_class.is_empty() {
        &ch.class
    } else {
        &ch.base_class
    };
    let initial: String = base
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    p.text(c, Align2::CENTER_CENTER, initial, semibold(26.0), skin().text);
    if ch.level > 0 {
        let g = p.layout_no_wrap(ch.level.to_string(), semibold(11.0), skin().bg0);
        let br = Rect::from_center_size(pos2(c.x, c.y + 32.0), vec2(g.size().x + 14.0, 18.0));
        p.rect_filled(br, CornerRadius::same(9), accent_hi());
        p.galley(br.center() - g.size() / 2.0, g, skin().bg0);
    }
}

/// Pill that never wraps its text (so wrapped rows break between pills only).
fn pill(
    ui: &mut Ui,
    text: &str,
    font: FontId,
    fg: Color32,
    fill: Color32,
    border: Color32,
    pad: egui::Vec2,
) -> egui::Response {
    let g = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    let (r, resp) = ui.allocate_exact_size(g.size() + pad * 2.0, Sense::hover());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    p.rect(
        r,
        CornerRadius::same(R_SM),
        lerp_color(fill, skin().bg3, h * 0.6),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    p.galley(r.min + pad, g, fg);
    resp
}

/// Accent text with a trailing "external" icon; click opens in the browser.
fn link(ui: &mut Ui, text: &str) -> egui::Response {
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(12.0), accent_hi());
    let (r, resp) = ui.allocate_exact_size(g.size() + vec2(18.0, 0.0), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let color = lerp_color(accent_hi(), skin().text, h);
    let p = ui.painter();
    let gh = g.size().y;
    p.galley(r.min, g, color);
    paint_icon(
        p,
        Rect::from_center_size(pos2(r.right() - 6.0, r.top() + gh / 2.0), vec2(10.0, 10.0)),
        Icon::External,
        color,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Section title used inside the tabs: caption + optional count on the right.
/// One of two cards shown side by side that should end at the same height.
#[derive(Clone, Copy)]
pub(super) struct Pair {
    id: egui::Id,
    slot: usize,
}

impl Pair {
    pub(super) fn new(name: &str, slot: usize) -> Self {
        Self {
            id: egui::Id::unique("equal-cards").with(name),
            slot: slot.min(1),
        }
    }
}

/// Call at the end of a card's content (`top`: where the content began): pads the
/// shorter card of the pair to the taller one's height, measured on the last frame.
pub(super) fn pad_to_pair(ui: &mut Ui, pair: Option<Pair>, top: f32) {
    let Some(pair) = pair else {
        return;
    };
    let natural = ui.min_rect().bottom() - top;
    let mut heights = ui.ctx().data(|d| d.get_temp::<[f32; 2]>(pair.id)).unwrap_or([0.0; 2]);
    if (heights[pair.slot] - natural).abs() > 0.5 {
        heights[pair.slot] = natural;
        ui.ctx().data_mut(|d| d.insert_temp(pair.id, heights));
        ui.ctx().request_repaint();
    }
    let target = heights[0].max(heights[1]);
    if target > natural + 0.5 {
        ui.expand_to_include_y(top + target);
    }
}

fn section_title(ui: &mut Ui, title: &str, right: Option<String>) {
    ui.horizontal(|ui| {
        caption(ui, title);
        if let Some(r) = right {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(r).size(12.0).color(skin().text_faint));
            });
        }
    });
}

/// Clipboard sequence number (Windows): lets the watch skip reading unchanged content.
fn clipboard_seq() -> Option<u32> {
    #[cfg(windows)]
    {
        clipboard_win::raw::seq_num().map(|n| n.get())
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn text_hash(text: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// `PassiveTree-0_4` / `0_4` → `0.4`.
fn tree_version(v: &str) -> String {
    v.trim_start_matches("PassiveTree-").replace('_', ".")
}

fn truncated(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.fonts_mut(|f| f.layout_job(job))
}

/// `8412` → `8,412` (en) / `8 412` (other languages: a space never reads as the
/// decimal point, which stays `.` everywhere).
pub(crate) fn group_int(v: f64, lang: Language) -> String {
    let n = v.round() as i64;
    let digits = n.unsigned_abs().to_string();
    let sep = if lang == Language::En { ',' } else { ' ' };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// `412880` → `412.9k`, `1234567` → `1.23M`.
pub(crate) fn compact(v: f64) -> String {
    if v >= 1_000_000.0 {
        format!("{:.2}M", v / 1_000_000.0)
    } else if v >= 1000.0 {
        format!("{:.1}k", v / 1000.0)
    } else {
        format!("{v:.0}")
    }
}

/// `12.34` → `12.3`, `12.0` → `12`.
fn num1(v: f64) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").map_or(s.clone(), str::to_owned)
}

fn age_text(s: &Bt, secs: u64) -> String {
    match secs {
        0..3600 => fmt1(s.minutes_fmt, (secs / 60).max(1)),
        3600..86_400 => fmt1(s.hours_fmt, secs / 3600),
        _ => fmt1(s.days_fmt, secs / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_formats() {
        assert_eq!(group_int(8412.0, Language::En), "8,412");
        assert_eq!(group_int(1_234_567.0, Language::Ru), "1 234 567");
        assert_eq!(group_int(75.0, Language::En), "75");
        assert_eq!(compact(412_880.0), "412.9k");
        assert_eq!(compact(1_234_567.0), "1.23M");
        assert_eq!(compact(950.0), "950");
        assert_eq!(num1(12.04), "12");
        assert_eq!(num1(12.34), "12.3");
    }

    /// Clicking a filled paper-doll slot opens that item's "Find similar" popup, whose
    /// button opens the trade site: the whole page is laid out the way the hub lays it
    /// out (panel + scroll area), the pointer hovers the slot long enough for the tooltip
    /// to appear, then clicks it.
    #[test]
    fn doll_click_opens_trade() {
        use egui::{Event, Modifiers, PointerButton, RawInput, Rect, pos2};

        let dir = std::env::temp_dir().join(format!("valtrix-doll-{}", std::process::id()));
        let paths = AppPaths {
            config_dir: dir.clone(),
            data_dir: dir.clone(),
            log_dir: dir.clone(),
            portable: false,
        };
        let mut cfg = AppConfig::default();
        let ctx = egui::Context::default();
        let mut page = BuildPage::new(&ctx, &paths, &cfg, crate::engine::EngineService::new(&ctx, false));
        page.dev_fixture(None);
        let screen = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1120.0, 4000.0));
        let mut time = 0.0;
        let mut frame = |page: &mut BuildPage, cfg: &mut AppConfig, events: Vec<Event>| {
            time += 1.0 / 60.0;
            doll::SLOTS.with_borrow_mut(Vec::clear);
            let out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(screen),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::CentralPanel::no_frame().show(ui, |ui| {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            page.show(ui, cfg);
                        });
                    });
                },
            );
            out.drop_without_applying_deltas();
            doll::SLOTS.with_borrow(Clone::clone)
        };
        let mut slots = Vec::new();
        for _ in 0..10 {
            slots = frame(&mut page, &mut cfg, Vec::new());
        }
        assert!(slots.len() >= 8, "doll not drawn: {slots:?}");
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        };
        for (i, (title, rect)) in slots.iter().enumerate() {
            let at = rect.center();
            // Hover until the tooltip is up, then press and release.
            for _ in 0..30 {
                frame(&mut page, &mut cfg, vec![Event::PointerMoved(at)]);
            }
            frame(&mut page, &mut cfg, vec![button(at, true)]);
            frame(&mut page, &mut cfg, vec![button(at, false)]);
            let popup = page.similar.as_ref();
            popup
                .unwrap_or_else(|| panic!("click on {title:?} did not open its popup"))
                .open();
            frame(&mut page, &mut cfg, Vec::new());
            assert!(page.similar.is_some(), "the popup of {title:?} closed by itself");
            // Escape closes it.
            let key = Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::default(),
            };
            frame(&mut page, &mut cfg, vec![key]);
            assert!(page.similar.is_none(), "Escape did not close the popup");
            assert_eq!(trade::OPENED.with_borrow(Vec::len), i + 1);
        }
        let urls = trade::OPENED.with_borrow(Clone::clone);
        assert!(
            urls.iter()
                .all(|u| u.starts_with("https://www.pathofexile.com/trade2/search/poe2/"))
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Hovering a damage number shows its tooltip within a quarter of a second, and only
    /// that one (the gem's tooltip stays on the gem).
    #[test]
    fn damage_tooltip_is_quick() {
        assert_eq!(tips_over(&gems::DPS_RECTS), 1);
    }

    /// The skill's name opens the gem tooltip, like its picture.
    #[test]
    fn skill_name_opens_gem_tooltip() {
        assert_eq!(tips_over(&gems::NAME_RECTS), 1);
    }

    /// A damage type chip does not open the gem tooltip over its own hint.
    #[test]
    fn damage_type_keeps_gem_tooltip_closed() {
        assert_eq!(tips_over(&gems::CHIP_RECTS), 0);
    }

    /// Tooltips open a quarter of a second after pointing at the first of `rects`.
    fn tips_over(rects_of: &'static std::thread::LocalKey<std::cell::RefCell<Vec<Rect>>>) -> usize {
        let dir = std::env::temp_dir().join(format!(
            "valtrix-tips-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let paths = AppPaths {
            config_dir: dir.clone(),
            data_dir: dir.clone(),
            log_dir: dir.clone(),
            portable: false,
        };
        let mut cfg = AppConfig::default();
        let ctx = egui::Context::default();
        let mut page = BuildPage::new(&ctx, &paths, &cfg, crate::engine::EngineService::new(&ctx, false));
        page.dev_fixture(None);
        let mut time = 0.0;
        let mut frame = |events: Vec<egui::Event>| {
            time += 1.0 / 60.0;
            rects_of.with_borrow_mut(Vec::clear);
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1120.0, 4000.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::no_frame().show(ui, |ui| {
                    page.show(ui, &mut cfg);
                });
            });
            out.drop_without_applying_deltas();
            rects_of.with_borrow(Clone::clone)
        };
        let mut rects = Vec::new();
        for _ in 0..10 {
            rects = frame(Vec::new());
        }
        let at = rects.first().expect("nothing drawn").center();
        for _ in 0..15 {
            frame(vec![egui::Event::PointerMoved(at)]);
        }
        let tips = ctx.memory(|m| {
            m.areas()
                .visible_layer_ids()
                .iter()
                .filter(|l| l.order == egui::Order::Tooltip)
                .count()
        });
        let _ = std::fs::remove_dir_all(dir);
        tips
    }

    #[test]
    fn fixtures_parse() {
        assert!(valtrix_build::parse_character(DEV_NINJA).is_ok());
        let pob = valtrix_build::pob::parse_code(DEV_POB).expect("bundled PoB code");
        assert!(!pob.equipment.is_empty());
        assert_eq!(tree_version("PassiveTree-0_4"), "0.4");
        assert_eq!(tree_version("0_4"), "0.4");
    }

    /// Cards are 200 px wide here: "My build", then the four saved ones in the next places.
    #[test]
    fn library_cards_are_dragged_into_another_order() {
        use egui::{Event, PointerButton, pos2};
        let dir = std::env::temp_dir().join(format!("valtrix-drag-{}", std::process::id()));
        let paths = AppPaths {
            config_dir: dir.clone(),
            data_dir: dir.clone(),
            log_dir: dir.clone(),
            portable: true,
        };
        let cfg = AppConfig::default();
        let ctx = egui::Context::default();
        let mut page = BuildPage::new(&ctx, &paths, &cfg, crate::engine::EngineService::new(&ctx, false));
        page.dev_library(None);
        let st = BuildState::default();
        let mut time = 0.0;
        let mut frame = |page: &mut BuildPage, events: Vec<Event>| {
            time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 600.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let out = ctx.run_ui(input, |ui| {
                page.library_strip(ui, tr(Language::En), bt(Language::En), &st)
            });
            out.drop_without_applying_deltas();
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let order = |p: &BuildPage| p.library.builds.iter().map(|b| b.id).collect::<Vec<_>>();
        let start = order(&page);
        // Five cards and "Add build" in one row of five 232 px columns.
        let (first, third) = (pos2(340.0, 55.0), pos2(820.0, 60.0));
        for _ in 0..3 {
            frame(&mut page, vec![Event::PointerMoved(first)]);
        }

        frame(&mut page, vec![button(first, true)]);
        frame(&mut page, vec![Event::PointerMoved(pos2(400.0, 58.0))]);
        frame(&mut page, vec![Event::PointerMoved(third)]);
        frame(&mut page, vec![Event::PointerMoved(third)]);
        assert_eq!(order(&page), [start[1], start[2], start[0], start[3]], "while dragging");
        frame(&mut page, vec![button(third, false)]);
        frame(&mut page, vec![]);
        assert!(page.drag.is_none());
        assert_eq!(order(&page), [start[1], start[2], start[0], start[3]]);
        assert!(page.view == library::PageView::Single, "a drag is not a click");

        // Esc puts the card back.
        let now = order(&page);
        frame(&mut page, vec![Event::PointerMoved(first)]);
        frame(&mut page, vec![button(first, true)]);
        frame(&mut page, vec![Event::PointerMoved(pos2(400.0, 58.0))]);
        frame(&mut page, vec![Event::PointerMoved(third)]);
        assert_ne!(order(&page), now);
        let esc = Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        frame(&mut page, vec![esc]);
        assert_eq!(order(&page), now);
        frame(&mut page, vec![button(third, false)]);

        // A plain click still opens the build.
        frame(&mut page, vec![Event::PointerMoved(first)]);
        frame(&mut page, vec![button(first, true)]);
        frame(&mut page, vec![button(first, false)]);
        assert!(page.view == library::PageView::Saved(now[0]));
        let _ = std::fs::remove_dir_all(dir);
    }
}
