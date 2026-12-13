// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Build library strip: "My build" first, then the saved builds as compact cards
//! (main skill picture, class, level, date added), then "Add build". Clicking a saved
//! build selects it: compared with the user's (or any other saved build), or viewed on
//! its own page — the mode is remembered across cards. In a comparison the two builds
//! carry A / B marks. Saved builds are dragged into any order. The pencil opens the edit panel (name, note, "use as my build",
//! open on its own, delete), the cross removes it with an undo bar.
//!
//! Adding: a pasted PoB code / pobb.in / pastebin link is read right away (a link is
//! downloaded once, see `valtrix-build`), a preview shows what it is, and the build is
//! saved with the user's name or `class · skill · level`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use valtrix_build::library::{SavedBuild, default_name, fingerprint};
use valtrix_build::{BuildState, Character, ImportError, Input, Source};

use super::strings::Bt;
use super::*;
use crate::icons::{Icons, gem_keys};

/// How long the "removed — Undo" bar stays.
const UNDO_FOR: Duration = Duration::from_secs(10);
const CARD_H: f32 = 52.0;
const CARD_MIN_W: f32 = 196.0;
/// The main skill picture on a card.
const CARD_PIC: f32 = 32.0;

/// What the page shows below the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PageView {
    /// One build (the user's, or one opened on its own).
    Single,
    /// A saved build is selected ([`SavedMode`] says how it is shown).
    Saved(u64),
}

/// How a selected saved build is shown (kept while switching between cards).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum SavedMode {
    /// Compared: A (the user's build by default) toward B.
    Compare,
    /// Its own one-page view: doll, sheet, skills, tree.
    #[default]
    View,
}

/// One side of a comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub(super) enum Side {
    #[default]
    Mine,
    Saved(u64),
}

type ResolvedBuild = Result<(String, Option<String>, Arc<Character>), ImportError>;

/// The "Add build" panel.
#[derive(Default)]
pub(super) struct AddForm {
    pub(super) open: bool,
    pub(super) code: String,
    pub(super) name: String,
    pub(super) note: String,
    /// Ticket and text of the build being read.
    pending: Option<(u64, String)>,
    /// The last read build and the text it was read from.
    preview: Option<(String, ResolvedBuild)>,
    /// The poe.ninja page the code is copied from: the saved build's link.
    page: Option<String>,
    /// Save as soon as the pending build is read.
    add_when_ready: bool,
    error: Option<&'static str>,
}

/// The edit panel of a saved build.
pub(super) struct EditForm {
    pub(super) id: u64,
    name: String,
    note: String,
    link: String,
    /// The link field asks for the keyboard (Refresh without a link).
    focus_link: bool,
    /// The link was not understood.
    bad_link: bool,
}

impl EditForm {
    pub(super) fn new(b: &SavedBuild) -> Self {
        Self {
            id: b.id,
            name: b.name.clone(),
            note: b.note.clone(),
            link: b.link.clone().unwrap_or_default(),
            focus_link: false,
            bad_link: false,
        }
    }
}

/// A typed link as it is stored: a build-site link or a poe.ninja character page.
fn stored_link(text: &str) -> Option<String> {
    valtrix_build::pob::detect_link(text)
        .map(|l| l.display())
        .or_else(|| character_page(text).map(|(url, _)| url))
}

/// A stored link for display (`pobb.in/abc`, `poe.ninja · Name`).
pub(super) fn link_text(link: &str) -> String {
    character_page(link).map_or_else(|| link.to_owned(), |(_, name)| format!("poe.ninja · {name}"))
}

/// A removed build, kept for "Undo".
pub(super) struct Undo {
    index: usize,
    build: SavedBuild,
    at: Instant,
}

enum Action {
    Mine,
    Select(u64),
    Edit(u64),
    Delete(u64),
    /// A card was picked up, this far from its top left corner.
    Drag(u64, egui::Vec2),
    ToggleAdd,
}

/// A card on its way to another place; the others make room as it passes.
pub(super) struct Drag {
    id: u64,
    /// Where it was: Esc puts it back.
    from: usize,
    grab: egui::Vec2,
}

/// What a card shows.
struct Look<'a> {
    kicker: Option<&'a str>,
    title: &'a str,
    line2: String,
    skill: Option<&'a str>,
    initial: String,
    badge: Option<&'a str>,
    /// A / B mark of a comparison (on the picture's corner).
    mark: Option<&'static str>,
    selected: bool,
    tint: Color32,
    /// Hover actions (edit, delete) with their tooltips.
    actions: Option<(&'a str, &'a str)>,
}

/// Card response: the card itself, and the hover actions (edit, delete).
struct CardResp {
    resp: egui::Response,
    edit: bool,
    delete: bool,
}

impl BuildPage {
    /// Library header, cards and the add / edit / undo panels.
    pub(super) fn library_strip(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, st: &BuildState) {
        self.poll_resolved();
        let mine_fp = self.mine_fingerprint(st);
        ui.horizontal(|ui| {
            caption(ui, s.lib_title);
            if !self.library.builds.is_empty() {
                ui.label(
                    RichText::new(self.library.builds.len().to_string())
                        .size(12.0)
                        .color(skin().text_faint),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(s.lib_hint).size(12.0).color(skin().text_faint));
            });
        });
        ui.add_space(8.0);

        let gap = 10.0;
        let avail = ui.available_width();
        let cols = (((avail + gap) / (CARD_MIN_W + gap)).floor() as usize).max(1);
        let w = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
        // Cells: my build, the saved builds, "Add build".
        let n = self.library.builds.len() + 2;
        let mut action = None;
        let pointer = ui.ctx().pointer_latest_pos();
        let dragged = self.drag.as_ref().map(|d| d.id);
        // The place of another card the dragged one is over.
        let mut over = None;
        for row in 0..n.div_ceil(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for i in row * cols..((row + 1) * cols).min(n) {
                    let a = if i == 0 {
                        self.mine_card(ui, t, s, st, w)
                    } else if i == n - 1 {
                        add_card(ui, s, w, self.add.open).then_some(Action::ToggleAdd)
                    } else if dragged == Some(self.library.builds[i - 1].id) {
                        // Its place stays visible; the card itself follows the mouse.
                        ui.scope(|ui| {
                            ui.multiply_opacity(0.3);
                            self.entry_card(ui, t, s, st, &mine_fp, i - 1, w);
                        });
                        None
                    } else {
                        let r = Rect::from_min_size(ui.cursor().min, vec2(w, CARD_H));
                        if pointer.is_some_and(|p| r.contains(p)) {
                            over = Some(i - 1);
                        }
                        self.entry_card(ui, t, s, st, &mine_fp, i - 1, w)
                    };
                    if a.is_some() {
                        action = a;
                    }
                }
            });
            ui.add_space(gap - ui.spacing().item_spacing.y);
        }
        self.drag_card(ui, t, s, st, &mine_fp, w, over);
        if self.library.builds.is_empty() && !self.add.open {
            ui.label(RichText::new(s.lib_empty).size(12.0).color(skin().text_faint));
        }
        match action {
            Some(Action::Mine) => {
                if self.view == PageView::Single && st.mine.is_none() {
                    self.open_load(LoadMode::Mine);
                } else {
                    self.view = PageView::Single;
                    if st.viewing_other {
                        self.svc.back_to_saved();
                    }
                    if st.mine.is_none() {
                        self.load_open = true;
                        self.load_mode = LoadMode::Mine;
                    }
                }
            }
            Some(Action::Select(id)) => self.select_saved(id),
            Some(Action::Edit(id)) => {
                self.add.open = false;
                self.edit = match &self.edit {
                    Some(e) if e.id == id => None,
                    _ => self.library.get(id).map(EditForm::new),
                };
            }
            Some(Action::Delete(id)) => self.delete(id),
            Some(Action::Drag(id, grab)) => {
                let from = self.library.builds.iter().position(|b| b.id == id);
                self.drag = from.map(|from| Drag { id, from, grab });
            }
            Some(Action::ToggleAdd) => {
                self.add.open = !self.add.open;
                self.edit = None;
            }
            None => {}
        }

        // Panels under the cards (fade and settle in).
        let add_t = anim(ui.ctx(), ui.scope_id().with("lib-add"), self.add.open, 0.18);
        if add_t > 0.001 {
            ui.add_space(4.0);
            fade_in(ui, add_t, |ui| self.add_panel(ui, t, s));
            ui.add_space(6.0);
        }
        if self.edit.is_some() {
            ui.add_space(4.0);
            let t_edit = grow_in(
                ui,
                ui.scope_id().with(("lib-edit", self.edit.as_ref().map_or(0, |e| e.id))),
                0.2,
            );
            fade_in(ui, t_edit, |ui| self.edit_panel(ui, t, s, st));
            ui.add_space(6.0);
        }
        self.undo_bar(ui, s);
    }

    /// The card being dragged: follows the mouse, takes the place of the card it is
    /// over, and the order is saved when the button is released.
    #[allow(clippy::too_many_arguments)]
    fn drag_card(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, st: &BuildState, mine_fp: &str, w: f32, over: Option<usize>) {
        let Some(Drag { id, from, grab }) = self.drag else {
            return;
        };
        let (down, esc, pointer) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                i.key_pressed(egui::Key::Escape),
                i.pointer.latest_pos(),
            )
        });
        if esc {
            self.library.move_to(id, from);
            self.drag = None;
            return;
        }
        let at = self.library.builds.iter().position(|b| b.id == id);
        let (true, Some(at)) = (down, at) else {
            if at.is_some_and(|at| at != from) {
                self.library.save_order();
            }
            self.drag = None;
            return;
        };
        let Some(p) = pointer else {
            return;
        };
        let at = match over {
            Some(to) => {
                self.library.move_to(id, to);
                to
            }
            None => at,
        };
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        egui::Area::new(egui::Id::unique("lib-drag"))
            .order(egui::Order::Tooltip)
            .fixed_pos(p - grab)
            .constrain(false)
            .interactable(false)
            .show(ui.ctx(), |ui| {
                self.entry_card(ui, t, s, st, mine_fp, at, w);
            });
        ui.ctx().request_repaint();
    }

    /// Fingerprint of the user's build (cached per build).
    fn mine_fingerprint(&mut self, st: &BuildState) -> String {
        let Some(m) = &st.mine else {
            return String::new();
        };
        let key = Arc::as_ptr(&m.data) as usize;
        if self.mine_fp.as_ref().map(|(k, _)| *k) != Some(key) {
            self.mine_fp = Some((key, fingerprint(&m.data)));
        }
        self.mine_fp.as_ref().map(|(_, f)| f.clone()).unwrap_or_default()
    }

    fn mine_card(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, st: &BuildState, w: f32) -> Option<Action> {
        let selected = self.view == PageView::Single && !st.viewing_other;
        let mark = self.pair_mark(st, Side::Mine);
        let mut tip = s.my_build_tip.to_owned();
        let r = match &st.mine {
            Some(m) => {
                let ch = &m.data;
                let title = if ch.name.is_empty() {
                    default_name(ch)
                } else {
                    ch.name.clone()
                };
                let src = match m.source {
                    Source::LocalFile => s.src_local,
                    Source::Planner => s.src_planner,
                    Source::TreeLink => s.src_tree,
                    Source::PoeNinja => "poe.ninja",
                    Source::PathOfBuilding => s.src_code,
                };
                tip = format!("{tip}\n{src}");
                let look = Look {
                    kicker: Some(s.my_build),
                    title: &title,
                    line2: class_level(&ch.class, ch.level, t.build_gem_level_fmt),
                    skill: valtrix_build::compare::main_skill_name(ch),
                    initial: initial(if ch.base_class.is_empty() {
                        &ch.class
                    } else {
                        &ch.base_class
                    }),
                    badge: None,
                    mark,
                    selected,
                    tint: accent(),
                    actions: None,
                };
                build_card(ui, &self.icons, &look, w, "lib-mine")
            }
            None => {
                let look = Look {
                    kicker: Some(s.my_build),
                    title: s.my_build_none,
                    line2: s.my_build_pick.to_owned(),
                    skill: None,
                    initial: "?".into(),
                    badge: None,
                    mark: None,
                    selected,
                    tint: accent(),
                    actions: None,
                };
                build_card(ui, &self.icons, &look, w, "lib-mine")
            }
        };
        r.resp.on_hover_text(tip).clicked().then_some(Action::Mine)
    }

    #[allow(clippy::too_many_arguments)]
    fn entry_card(
        &mut self,
        ui: &mut Ui,
        t: &Tr,
        s: &Bt,
        st: &BuildState,
        mine_fp: &str,
        i: usize,
        w: f32,
    ) -> Option<Action> {
        let mark = self.pair_mark(st, Side::Saved(self.library.builds[i].id));
        let b = &self.library.builds[i];
        let selected = self.view == PageView::Saved(b.id);
        let added = b
            .added_at()
            .elapsed()
            .ok()
            .map(|a| {
                if a.as_secs() < 60 {
                    s.added_now.to_owned()
                } else {
                    fmt1(s.added_fmt, age_text(s, a.as_secs()))
                }
            })
            .unwrap_or_default();
        let line2 = class_level(&b.class, b.level, t.build_gem_level_fmt);
        // The picture stands for the main skill; its name is in the tooltip.
        let mut about = b.name.clone();
        if !b.main_skill.is_empty() {
            about = format!("{about}\n{}", crate::game_text::gem(&b.main_skill));
        }
        let look = Look {
            kicker: None,
            title: &b.name,
            line2,
            skill: (!b.main_skill.is_empty()).then_some(b.main_skill.as_str()),
            initial: initial(&b.class),
            badge: (!mine_fp.is_empty() && b.fingerprint == mine_fp).then_some(s.mine_badge),
            mark,
            selected,
            tint: accent2(),
            actions: Some((s.edit_tip, s.delete_tip)),
        };
        let id = b.id;
        let note = b.note.clone();
        let link = b.link.clone();
        let r = build_card(ui, &self.icons, &look, w, ("lib-card", id));
        if r.edit {
            return Some(Action::Edit(id));
        }
        if r.delete {
            return Some(Action::Delete(id));
        }
        let resp = r.resp;
        if resp.drag_started_by(egui::PointerButton::Primary) {
            let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(resp.rect.min);
            return Some(Action::Drag(id, start - resp.rect.min));
        }
        let clicked = resp.clicked();
        let mut tip = vec![about];
        if let Some(l) = link {
            tip.push(l);
        }
        if !added.is_empty() {
            tip.push(added);
        }
        if !note.is_empty() {
            tip.push(note);
        }
        tip.push(s.lib_drag_tip.to_owned());
        if self.drag.is_none() {
            resp.on_hover_text(tip.join("\n"));
        }
        clicked.then_some(Action::Select(id))
    }

    /// "A" / "B" when `side` is one of the two compared builds.
    fn pair_mark(&self, st: &BuildState, side: Side) -> Option<&'static str> {
        let PageView::Saved(id) = self.view else {
            return None;
        };
        if self.effective_mode(st) != SavedMode::Compare {
            return None;
        }
        let (a, b) = self.pair(id);
        if side == a {
            Some("A")
        } else if side == b {
            Some("B")
        } else {
            None
        }
    }

    /// Opens the edit panel with the keyboard in the link field.
    pub(super) fn edit_link(&mut self, id: u64) {
        self.add.open = false;
        self.edit = self.library.get(id).map(|b| EditForm {
            focus_link: true,
            ..EditForm::new(b)
        });
    }

    fn delete(&mut self, id: u64) {
        if let Some((index, build)) = self.library.remove(id) {
            self.undo = Some(Undo {
                index,
                build,
                at: Instant::now(),
            });
            self.parsed.remove(&id);
            if self.view == PageView::Saved(id) {
                self.view = PageView::Single;
            }
            if self.pair_a == Side::Saved(id) {
                self.pair_a = Side::Mine;
                self.swapped = false;
            }
            if self.edit.as_ref().is_some_and(|e| e.id == id) {
                self.edit = None;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Add
    // -----------------------------------------------------------------------

    /// Collects finished reads for the add panel.
    fn poll_resolved(&mut self) {
        for r in self.svc.take_resolved() {
            if let Some(id) = self.refreshing.remove(&r.ticket) {
                let error = match r.result {
                    Ok((text, link, ch)) => {
                        self.library.refresh(id, &ch, &text, link);
                        self.parsed.insert(id, Ok(ch));
                        tracing::info!("saved build refreshed from its link");
                        None
                    }
                    Err(e) => Some(error_text(tr(self.lang), bt(self.lang), &e)),
                };
                self.refresh_note = Some((id, error, Instant::now()));
                continue;
            }
            let Some((ticket, text)) = &self.add.pending else {
                continue;
            };
            if *ticket != r.ticket {
                continue;
            }
            let text = text.clone();
            self.add.pending = None;
            self.add.preview = Some((text, r.result));
            if std::mem::take(&mut self.add.add_when_ready) {
                self.commit_add();
            }
        }
    }

    /// Reads the code field when it holds a build (each text once).
    fn read_code(&mut self) {
        let code = self.add.code.trim().to_owned();
        self.add.error = None;
        if code.is_empty() {
            self.add.preview = None;
            self.add.pending = None;
            return;
        }
        let same = |t: &str| t == code;
        if self.add.pending.as_ref().is_some_and(|(_, t)| same(t))
            || self.add.preview.as_ref().is_some_and(|(t, _)| same(t))
        {
            return;
        }
        match valtrix_build::pob::classify(&code) {
            Some(_) if self.offline => {
                // Developer screenshots: parse locally, never download.
                let r = valtrix_build::parse_text(&code).map(|ch| (code.clone(), None, Arc::new(ch)));
                self.add.preview = Some((code, r));
            }
            Some(_) => {
                if let Some(ticket) = self.svc.resolve(&code) {
                    self.add.pending = Some((ticket, code));
                    self.add.preview = None;
                }
            }
            None => {
                self.add.preview = None;
                self.add.pending = None;
                self.add.page = character_page(&code).map(|(url, _)| url);
            }
        }
    }

    /// Saves the previewed build (or waits for it to be read).
    fn commit_add(&mut self) {
        self.read_code();
        if self.add.pending.is_some() {
            self.add.add_when_ready = true;
            return;
        }
        match self.add.preview.take() {
            Some((text, Ok((stored, link, ch)))) => {
                let link = link.or(self.add.page.take());
                let id = self.library.add(&ch, &stored, link, &self.add.name, &self.add.note);
                self.parsed.insert(id, Ok(ch));
                tracing::info!("build added to the library ({} saved)", self.library.builds.len());
                debug_assert!(!text.is_empty());
                self.add = AddForm::default();
                self.select_saved(id);
            }
            Some(other) => self.add.preview = Some(other),
            None => {
                if !self.add.code.trim().is_empty() {
                    self.add.error = Some(self.not_build_text());
                }
            }
        }
    }

    fn not_build_text(&self) -> &'static str {
        bt(self.lang).add_not_build
    }

    /// Text pasted with nothing focused while the add panel is open.
    pub(super) fn paste_into_add(&mut self, text: &str) {
        self.add.code = text.trim().to_owned();
        self.read_code();
    }

    fn add_panel(&mut self, ui: &mut Ui, t: &Tr, s: &Bt) {
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(sb(s.add_title, 15.0).color(skin().text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, false).on_hover_text(s.cancel).clicked() {
                        self.add.open = false;
                    }
                });
            });
            ui.add_space(8.0);
            let mut submit = false;
            ui.horizontal(|ui| {
                let field_w = ui.available_width().max(200.0);
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.add.code)
                        .hint_text(s.add_code_hint)
                        .desired_width(field_w)
                        .margin(vec2(10.0, 7.0)),
                );
                if r.changed() {
                    self.read_code();
                }
                submit |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                paste_menu(&r, t.btn_paste);
            });
            ui.add_space(6.0);
            self.preview_line(ui, t, s);
            ui.add_space(10.0);
            let preview_ch = match &self.add.preview {
                Some((_, Ok((_, _, ch)))) => Some(ch.clone()),
                _ => None,
            };
            let ready = preview_ch.is_some() || self.add.pending.is_some();
            ui.horizontal(|ui| {
                let gap = 8.0;
                let btn_w = 190.0;
                let field_w = ((ui.available_width() - btn_w - gap * 2.0) / 2.0).max(140.0);
                let name_hint = preview_ch
                    .as_deref()
                    .map_or_else(|| s.name_label.to_owned(), default_name);
                ui.vertical(|ui| {
                    ui.set_width(field_w);
                    ui.label(RichText::new(s.name_label).size(12.0).color(skin().text_faint));
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.add.name)
                            .hint_text(name_hint)
                            .desired_width(field_w)
                            .margin(vec2(10.0, 6.0)),
                    );
                    submit |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
                ui.vertical(|ui| {
                    ui.set_width(field_w);
                    ui.label(RichText::new(s.note_label).size(12.0).color(skin().text_faint));
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.add.note)
                            .hint_text(s.note_hint)
                            .desired_width(field_w)
                            .margin(vec2(10.0, 6.0)),
                    );
                    submit |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
                ui.vertical(|ui| {
                    ui.add_space(18.0);
                    let resp = ui.add_enabled_ui(ready, |ui| primary_button(ui, s.add_save)).inner;
                    if resp.clicked() {
                        submit = true;
                    }
                });
            });
            if submit && (ready || !self.add.code.trim().is_empty()) {
                self.commit_add();
            }
        });
    }

    /// "Reading…", the build that was read, or why it was not.
    fn preview_line(&mut self, ui: &mut Ui, t: &Tr, s: &Bt) {
        if self.watching(WatchFor::Add) {
            self.watch_panel(ui, t);
            return;
        }
        // A poe.ninja page: the code is copied there, the page stays the build's link.
        if let Some((url, name)) = character_page(&self.add.code) {
            ui.horizontal(|ui| {
                if icon_text_button(ui, Icon::External, s.add_page_open, true).clicked() {
                    self.watch_page(&url, name.clone(), WatchFor::Add);
                }
                ui.label(
                    RichText::new(fmt1(s.add_page_fmt, &name))
                        .size(12.0)
                        .color(skin().text_dim),
                );
            });
            return;
        }
        if let Some((_, text)) = &self.add.pending {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(13.0).color(accent()));
                let link = matches!(valtrix_build::pob::classify(text), Some(Input::Link(_)));
                ui.label(
                    RichText::new(if link { s.downloading } else { s.reading })
                        .size(12.0)
                        .color(skin().text_dim),
                );
            });
            return;
        }
        if let Some(e) = self.add.error {
            ui.label(RichText::new(e).size(12.0).color(DANGER));
            return;
        }
        match &self.add.preview {
            Some((_, Ok((_, link, ch)))) => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                    skill_tile(
                        ui,
                        r,
                        &self.icons,
                        valtrix_build::compare::main_skill_name(ch),
                        &initial(&ch.class),
                    );
                    let mut parts = Vec::new();
                    if !ch.class.is_empty() {
                        parts.push(ch.class.clone());
                    }
                    if let Some(sk) = valtrix_build::compare::main_skill_name(ch) {
                        parts.push(crate::game_text::gem(sk).to_owned());
                    }
                    if ch.level > 0 {
                        parts.push(fmt1(t.build_level_fmt, ch.level));
                    }
                    ui.label(sb(parts.join("  ·  "), 13.0).color(accent_hi()));
                    if let Some(l) = link.as_ref().or(self.add.page.as_ref()) {
                        ui.label(RichText::new(link_text(l)).size(12.0).color(skin().text_faint));
                    }
                });
            }
            Some((_, Err(e))) => {
                ui.label(RichText::new(error_text(t, s, e)).size(12.0).color(DANGER));
            }
            None => {
                ui.label(RichText::new(s.add_build_hint).size(12.0).color(skin().text_faint));
            }
        }
    }

    // -----------------------------------------------------------------------
    // Edit
    // -----------------------------------------------------------------------

    fn edit_panel(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, st: &BuildState) {
        let Some(id) = self.edit.as_ref().map(|e| e.id) else {
            return;
        };
        let Some(b) = self.library.get(id).cloned() else {
            self.edit = None;
            return;
        };
        let mut close = false;
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                caption(ui, s.edit_title);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, false).on_hover_text(s.cancel).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);
            let Some(form) = self.edit.as_mut() else {
                return;
            };
            let mut save = false;
            ui.horizontal(|ui| {
                let gap = 8.0;
                let w = ((ui.available_width() - gap) / 2.0).max(140.0);
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.label(RichText::new(s.name_label).size(12.0).color(skin().text_faint));
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut form.name)
                            .desired_width(w)
                            .margin(vec2(10.0, 6.0)),
                    );
                    save |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.label(RichText::new(s.note_label).size(12.0).color(skin().text_faint));
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut form.note)
                            .hint_text(s.note_hint)
                            .desired_width(w)
                            .margin(vec2(10.0, 6.0)),
                    );
                    save |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
            });
            ui.add_space(6.0);
            ui.label(RichText::new(s.link_label).size(12.0).color(skin().text_faint));
            let r = ui.add(
                egui::TextEdit::singleline(&mut form.link)
                    .hint_text(s.link_hint)
                    .desired_width(ui.available_width())
                    .margin(vec2(10.0, 6.0)),
            );
            paste_menu(&r, t.btn_paste);
            if std::mem::take(&mut form.focus_link) {
                r.request_focus();
                r.scroll_to_me(Some(Align::Center));
            }
            if r.changed() {
                form.bad_link = false;
            }
            save |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if form.bad_link {
                ui.label(RichText::new(s.link_bad).size(12.0).color(DANGER));
            }
            ui.add_space(10.0);
            let mut action = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if primary_button(ui, s.save).clicked() {
                    save = true;
                }
                if ghost_button(ui, s.use_as_mine)
                    .on_hover_text(s.use_as_mine_tip)
                    .clicked()
                {
                    action = Some(0);
                }
                if ghost_button(ui, s.open_alone).clicked() {
                    action = Some(1);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if danger_button(ui, s.delete).clicked() {
                        action = Some(2);
                    }
                });
            });
            if save {
                let link = stored_link(&form.link);
                if link.is_none() && !form.link.trim().is_empty() {
                    form.bad_link = true;
                } else {
                    let (name, note) = (form.name.clone(), form.note.clone());
                    self.library.edit(id, &name, &note);
                    self.library.set_link(id, link);
                    close = true;
                }
            }
            match action {
                Some(0) => {
                    // The saved build becomes the user's own (replaces the saved character).
                    if self.svc.import(&b.text, None, false) {
                        self.view = PageView::Single;
                        self.pair_a = Side::Mine;
                        self.swapped = false;
                        close = true;
                    }
                }
                Some(1) => {
                    if self.svc.import(&b.text, None, st.has_saved) {
                        self.view = PageView::Single;
                        close = true;
                    }
                }
                Some(2) => {
                    self.delete(id);
                    close = true;
                }
                _ => {}
            }
        });
        if close {
            self.edit = None;
        }
    }

    fn undo_bar(&mut self, ui: &mut Ui, s: &Bt) {
        let Some(u) = &self.undo else {
            return;
        };
        let age = u.at.elapsed();
        if age >= UNDO_FOR {
            self.undo = None;
            return;
        }
        ui.ctx().request_repaint_after(Duration::from_millis(200));
        // Fades in quickly and out over the last second.
        let left = (UNDO_FOR - age).as_secs_f32();
        let alpha = (age.as_secs_f32() / 0.2).min(1.0) * left.min(1.0);
        let name = u.build.name.clone();
        let mut restore = false;
        ui.add_space(2.0);
        fade_in(ui, alpha, |ui| {
            Frame::new()
                .fill(accent().gamma_multiply(0.07))
                .stroke(Stroke::new(1.0, accent().gamma_multiply(0.25)))
                .corner_radius(CornerRadius::same(R_MD))
                .inner_margin(Margin::symmetric(14, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(fmt1(s.removed_fmt, &name)).size(12.5).color(skin().text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ghost_button(ui, s.undo).clicked() {
                                restore = true;
                            }
                        });
                    });
                });
        });
        ui.add_space(6.0);
        if restore && let Some(u) = self.undo.take() {
            self.library.restore(u.index, u.build);
        }
    }
}

/// Fades `add` in by `t` (0..1) with a short upward settle.
fn fade_in(ui: &mut Ui, t: f32, add: impl FnOnce(&mut Ui)) {
    ui.scope(|ui| {
        ui.multiply_opacity(t.clamp(0.0, 1.0));
        let shift = (1.0 - t) * 6.0;
        if shift > 0.05 {
            ui.add_space(shift);
        }
        add(ui);
    });
}

/// `Infernalist · lvl 91`.
fn class_level(class: &str, level: u32, level_fmt: &str) -> String {
    match (class.is_empty(), level) {
        (true, 0) => String::new(),
        (true, l) => fmt1(level_fmt, l),
        (false, 0) => class.to_owned(),
        (false, l) => format!("{class}  ·  {}", fmt1(level_fmt, l)),
    }
}

fn initial(s: &str) -> String {
    s.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default()
}

/// The main skill's gem picture in a rounded tile (or the class initial).
pub(crate) fn skill_tile(ui: &Ui, r: Rect, icons: &Icons, skill: Option<&str>, initial: &str) {
    let p = ui.painter();
    p.rect(
        r,
        CornerRadius::same(R_MD),
        skin().bg1,
        Stroke::new(1.0, skin().border_soft),
        StrokeKind::Inside,
    );
    match skill.and_then(|sk| icons.first(ui.ctx(), &gem_keys(sk))) {
        Some(tex) => {
            p.image(
                tex,
                r.shrink(r.width() * 0.1),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        None => {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                initial,
                semibold(r.height() * 0.42),
                skin().text_dim,
            );
        }
    }
}

/// A library card: picture, title, two lines; hover actions on saved builds.
fn build_card(
    ui: &mut Ui,
    icons: &Icons,
    look: &Look<'_>,
    w: f32,
    id: impl std::hash::Hash + std::fmt::Debug,
) -> CardResp {
    // Saved builds (the cards with actions) can be dragged to another place.
    let sense = if look.actions.is_some() {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, CARD_H), sense);
    let id = ui.scope_id().with(id);
    let over = ui.rect_contains_pointer(rect);
    let h = anim(ui.ctx(), id.with("h"), over, 0.14);
    let sel = anim(ui.ctx(), id.with("sel"), look.selected, 0.2);
    let mut out = CardResp {
        resp,
        edit: false,
        delete: false,
    };
    if !ui.is_rect_visible(rect) {
        return out;
    }
    // Hover actions (registered after the card, so they sit on top of it).
    let btn = 22.0;
    let edit_r = Rect::from_min_size(
        pos2(rect.right() - 8.0 - btn * 2.0 - 2.0, rect.top() + 6.0),
        vec2(btn, btn),
    );
    let del_r = Rect::from_min_size(pos2(rect.right() - 8.0 - btn, rect.top() + 6.0), vec2(btn, btn));
    let (mut edit_h, mut del_h) = (0.0, 0.0);
    if let Some((edit_tip, delete_tip)) = look.actions.filter(|_| h > 0.01) {
        let e = ui.interact(edit_r, id.with("edit"), Sense::click());
        let d = ui.interact(del_r, id.with("del"), Sense::click());
        edit_h = anim(ui.ctx(), id.with("eh"), e.hovered(), 0.1);
        del_h = anim(ui.ctx(), id.with("dh"), d.hovered(), 0.1);
        out.edit = e.clicked();
        out.delete = d.clicked();
        e.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(edit_tip);
        d.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(delete_tip);
    }
    let p = ui.painter();
    let tint = look.tint;
    if sel > 0.0 && !flat() {
        glow(p, rect.shrink(2.0), R_LG, tint, 0.35 * sel);
    }
    p.rect(
        rect,
        CornerRadius::same(R_LG),
        lerp_color(lerp_color(skin().bg2, skin().bg3, h * 0.5), tint, 0.06 * sel),
        Stroke::new(
            1.0,
            lerp_color(
                lerp_color(skin().border_soft, skin().border, h),
                tint.gamma_multiply(0.75),
                sel,
            ),
        ),
        StrokeKind::Inside,
    );
    if sel > 0.0 {
        // A short lit bar on the left edge marks the selection.
        let bar = Rect::from_min_size(
            pos2(rect.left() + 1.5, rect.top() + 12.0),
            vec2(2.5, rect.height() - 24.0),
        );
        p.rect_filled(bar, CornerRadius::same(1), tint.gamma_multiply(sel));
    }
    let tile = Rect::from_min_size(
        pos2(rect.left() + 10.0, rect.center().y - CARD_PIC / 2.0),
        vec2(CARD_PIC, CARD_PIC),
    );
    skill_tile(ui, tile, icons, look.skill, &look.initial);
    if let Some(m) = look.mark {
        pair_mark(ui.painter(), pos2(tile.left() + 1.0, tile.bottom() - 1.0), m);
    }
    let x = tile.right() + 10.0;
    let actions_w = if look.actions.is_some() { btn * 2.0 + 12.0 } else { 0.0 };
    let badge_w = look.badge.map_or(0.0, |b| {
        ui.painter()
            .layout_no_wrap(b.to_owned(), semibold(11.0), skin().text)
            .size()
            .x
            + 14.0
    });
    let text_w = (rect.right() - 10.0 - x).max(40.0);
    let mut lines: Vec<(Arc<egui::Galley>, Color32)> = Vec::new();
    if let Some(k) = look.kicker {
        let c = lerp_color(skin().text_faint, tint, 0.6 + 0.4 * sel);
        lines.push((truncated(ui, &k.to_uppercase(), semibold(11.0), c, text_w), c));
    }
    // The title leaves room for the badge and, on hover, the actions.
    let title_w = (text_w - badge_w - actions_w * h).max(40.0);
    lines.push((
        truncated(ui, look.title, semibold(13.0), skin().text, title_w),
        skin().text,
    ));
    if !look.line2.is_empty() {
        let c = lerp_color(skin().text_dim, accent_hi(), 0.35 * sel);
        lines.push((truncated(ui, &look.line2, FontId::proportional(12.0), c, text_w), c));
    }
    let total: f32 = lines.iter().map(|(g, _)| g.size().y).sum::<f32>() + lines.len() as f32 - 1.0;
    let mut y = rect.center().y - total / 2.0;
    let p = ui.painter();
    let mut title_end = x;
    for (i, (g, c)) in lines.into_iter().enumerate() {
        let gh = g.size().y;
        let is_title = i == usize::from(look.kicker.is_some());
        if is_title {
            title_end = x + g.size().x;
        }
        p.galley(pos2(x, y), g, c);
        if is_title && let Some(b) = look.badge {
            let bg = p.layout_no_wrap(b.to_owned(), semibold(11.0), accent_hi());
            let br = Rect::from_min_size(
                pos2(title_end + 6.0, y + gh / 2.0 - 8.0),
                vec2(bg.size().x + 10.0, 16.0),
            );
            p.rect(
                br,
                CornerRadius::same(8),
                accent().gamma_multiply(0.16),
                Stroke::new(1.0, accent().gamma_multiply(0.45)),
                StrokeKind::Inside,
            );
            p.galley(br.center() - bg.size() / 2.0, bg, accent_hi());
        }
        y += gh + 1.0;
    }
    if look.actions.is_some() && h > 0.01 {
        let p = ui.painter();
        for (r, icon, hh, danger) in [
            (edit_r, CardIcon::Pencil, edit_h, false),
            (del_r, CardIcon::Cross, del_h, true),
        ] {
            let base = skin().bg3.gamma_multiply(h);
            let hot = if danger { DANGER } else { accent() };
            p.rect_filled(
                r,
                CornerRadius::same(R_SM),
                lerp_color(base, hot.gamma_multiply(0.22), hh),
            );
            let c = lerp_color(skin().text_faint, if danger { DANGER } else { accent_hi() }, hh).gamma_multiply(h);
            card_icon(p, r.shrink(6.0), icon, c);
        }
    }
    out.resp = out.resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    out
}

/// A round "A" / "B" mark centred on `c` (A in the accent, B in the second accent).
pub(super) fn pair_mark(p: &egui::Painter, c: egui::Pos2, mark: &str) {
    let tint = if mark == "A" { accent() } else { accent2() };
    p.circle(c, 9.0, lerp_color(skin().bg1, tint, 0.85), Stroke::new(1.5, skin().bg2));
    let g = p.layout_no_wrap(mark.to_owned(), semibold(11.0), skin().bg0);
    p.galley(c - g.size() / 2.0, g, skin().bg0);
}

/// The dashed "Add build" card.
fn add_card(ui: &mut Ui, s: &Bt, w: f32, open: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, CARD_H), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered() || open, 0.14);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(
            rect,
            CornerRadius::same(R_LG),
            lerp_color(skin().bg1, accent().gamma_multiply(0.08), h),
        );
        dashed_rect(p, rect.shrink(0.5), lerp_color(skin().border, accent(), h));
        let c = pos2(rect.left() + 26.0, rect.center().y);
        p.circle(
            c,
            12.0,
            lerp_color(skin().bg2, accent().gamma_multiply(0.15), h),
            Stroke::new(1.0, lerp_color(skin().border, accent(), h)),
        );
        let col = lerp_color(skin().text_dim, accent_hi(), h);
        card_icon(p, Rect::from_center_size(c, vec2(12.0, 12.0)), CardIcon::Plus, col);
        let x = rect.left() + 48.0;
        let tw = rect.right() - 10.0 - x;
        let g1 = truncated(
            ui,
            s.add_build,
            semibold(13.0),
            lerp_color(skin().text, accent_hi(), h),
            tw,
        );
        let g2 = truncated(ui, s.add_build_hint, FontId::proportional(11.0), skin().text_faint, tw);
        let total = g1.size().y + g2.size().y + 1.0;
        let y = rect.center().y - total / 2.0;
        let gh = g1.size().y;
        let p = ui.painter();
        p.galley(pos2(x, y), g1, skin().text);
        p.galley(pos2(x, y + gh + 1.0), g2, skin().text_faint);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Ghost button in the danger colour (delete).
fn danger_button(ui: &mut Ui, text: &str) -> egui::Response {
    let g = ui.painter().layout_no_wrap(text.to_owned(), semibold(13.0), DANGER);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 28.0, 30.0), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.14);
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(R_MD),
        lerp_color(skin().bg3, DANGER.gamma_multiply(0.18), h),
        Stroke::new(1.0, lerp_color(skin().border, DANGER.gamma_multiply(0.7), h)),
        StrokeKind::Inside,
    );
    p.galley(rect.center() - g.size() / 2.0, g, DANGER);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Small line icons of the library and comparison views.
#[derive(Clone, Copy)]
pub(super) enum CardIcon {
    Pencil,
    Cross,
    Plus,
    Check,
    Arrow,
    Swap,
}

pub(super) fn card_icon(p: &egui::Painter, r: Rect, icon: CardIcon, color: Color32) {
    let c = r.center();
    let s = r.width().min(r.height()) / 2.0;
    let pt = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let st = Stroke::new(1.5, color);
    match icon {
        CardIcon::Pencil => {
            p.line_segment([pt(-0.7, 0.7), pt(0.45, -0.45)], Stroke::new(2.2, color));
            p.line_segment([pt(0.55, -0.55), pt(0.8, -0.8)], Stroke::new(2.2, color));
            p.line_segment([pt(-0.85, 0.85), pt(-0.6, 0.85)], st);
        }
        CardIcon::Cross => {
            p.line_segment([pt(-0.6, -0.6), pt(0.6, 0.6)], st);
            p.line_segment([pt(-0.6, 0.6), pt(0.6, -0.6)], st);
        }
        CardIcon::Plus => {
            p.line_segment([pt(0.0, -0.9), pt(0.0, 0.9)], Stroke::new(1.8, color));
            p.line_segment([pt(-0.9, 0.0), pt(0.9, 0.0)], Stroke::new(1.8, color));
        }
        CardIcon::Check => {
            p.add(egui::Shape::line(
                vec![pt(-0.7, 0.05), pt(-0.2, 0.55), pt(0.75, -0.55)],
                Stroke::new(1.8, color),
            ));
        }
        CardIcon::Arrow => {
            p.line_segment([pt(-0.8, 0.0), pt(0.8, 0.0)], st);
            p.add(egui::Shape::line(vec![pt(0.3, -0.5), pt(0.8, 0.0), pt(0.3, 0.5)], st));
        }
        CardIcon::Swap => {
            // Two opposite arrows, one above the other.
            p.line_segment([pt(-0.8, -0.4), pt(0.8, -0.4)], st);
            p.add(egui::Shape::line(vec![pt(0.4, -0.8), pt(0.8, -0.4), pt(0.4, 0.0)], st));
            p.line_segment([pt(-0.8, 0.4), pt(0.8, 0.4)], st);
            p.add(egui::Shape::line(vec![pt(-0.4, 0.0), pt(-0.8, 0.4), pt(-0.4, 0.8)], st));
        }
    }
}
