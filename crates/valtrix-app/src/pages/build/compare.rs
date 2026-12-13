// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! A selected saved build: "Compare | View build". The view is the build's own one-page
//! layout (doll, sheet, skills, tree). The comparison brings build A (the user's by
//! default, or any saved build) toward B (the selected card; swap in one click) — a
//! header with both builds and an overall "how close" ring with per-area meters, a
//! prioritised checklist of next steps next to the key numbers, the skills gem by gem
//! with both builds' damage, damage types and weapon sets, the gear slot by slot (mods
//! B's item has that A's lacks; a B item opens its "Find similar" popup) and the passive tree
//! with the nodes to take and to refund. The diff itself is `valtrix_build::compare`.

use std::collections::HashSet;
use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, CornerRadius, FontId, Frame, Margin, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use valtrix_build::compare::{
    Comparison, GemDiff, GemState, NextStep, Priority, SkillDiff, SlotDiff, StatDelta, StatKey, Step,
};
use valtrix_build::damage::skill_elements;
use valtrix_build::data::{gems, passive_tree};
use valtrix_build::library::{SavedBuild, default_name};
use valtrix_build::{BuildState, Character, Item, Rarity, SkillGroup};

use super::gains::{self, StepGain};
use super::library::{CardIcon, PageView, SavedMode, Side, card_icon, skill_tile};
use super::strings::Bt;
use super::tree::{refund_color, take_color};
use super::*;
use crate::game_text as gt;
use crate::icons::Icons;

/// Steps shown before "Show all".
const STEPS_SHOWN: usize = 8;
/// Height of an item in the gear rows.
const TILE_H: f32 = 58.0;

/// The comparison of the shown pair, kept until either build changes.
pub(super) struct CmpCache {
    key: (usize, usize),
    cmp: Arc<Comparison>,
    /// Per gear row: templates of the target item's key mods.
    key_mods: Vec<HashSet<String>>,
}

/// Wording of a comparison: "you / target" when A is the user's build, else "A / B".
pub(super) struct Words {
    kicker_a: &'static str,
    kicker_b: &'static str,
    col_a: &'static str,
    col_b: &'static str,
    not_in_a: &'static str,
    only_a: &'static str,
    lg_extra: &'static str,
    add_skill_d: &'static str,
    steps_none: &'static str,
    steps_tip: &'static str,
    ascendancy_d: &'static str,
    a_fmt: &'static str,
}

impl Words {
    fn new(s: &Bt, a: Side, b: Side) -> Self {
        let mine = a == Side::Mine;
        Self {
            kicker_a: if mine { s.cmp_yours } else { s.cmp_build_a },
            kicker_b: match (mine, b) {
                (true, _) => s.cmp_target,
                (false, Side::Mine) => s.cmp_yours,
                (false, _) => s.cmp_build_b,
            },
            col_a: if mine { s.col_you } else { s.col_a },
            col_b: if mine { s.col_target } else { s.col_b },
            not_in_a: if mine { s.not_in_yours } else { s.not_in_a },
            only_a: if mine { s.only_yours } else { s.only_a },
            lg_extra: if mine { s.lg_extra } else { s.lg_extra_b },
            add_skill_d: if mine { s.st_add_skill_d } else { s.st_add_skill_a_d },
            steps_none: if mine { s.steps_none } else { s.steps_none_a },
            steps_tip: if mine { s.steps_tip } else { s.steps_pair_tip },
            ascendancy_d: if mine { s.st_ascendancy_d } else { s.st_ascendancy_a_d },
            a_fmt: if mine { s.yours_fmt } else { s.a_fmt },
        }
    }
}

/// Where the ticks of a pair are kept: the saved build ticks are stored in, and the
/// prefix of their ids (none for "my build → saved build", as before).
fn tick_store(a: Side, b: Side) -> Option<(u64, String)> {
    match (a, b) {
        (Side::Mine, Side::Saved(b)) => Some((b, String::new())),
        (Side::Saved(a), Side::Saved(b)) => Some((b, format!("from{a}:"))),
        (Side::Saved(a), Side::Mine) => Some((a, "tomine:".to_owned())),
        (Side::Mine, Side::Mine) => None,
    }
}

impl BuildPage {
    /// The saved build `id`, decoded once.
    fn library_build(&mut self, id: u64) -> Option<Result<Arc<Character>, String>> {
        if !self.parsed.contains_key(&id) {
            let text = self.library.get(id)?.text.clone();
            let r = valtrix_build::parse_text(&text)
                .map(Arc::new)
                .map_err(|e| format!("{e:?}"));
            self.parsed.insert(id, r);
        }
        self.parsed.get(&id).cloned()
    }

    /// The compared pair while saved build `id` is selected: (A, B).
    pub(super) fn pair(&self, id: u64) -> (Side, Side) {
        if self.swapped {
            (Side::Saved(id), self.pair_a)
        } else {
            (self.pair_a, Side::Saved(id))
        }
    }

    /// The mode shown: a comparison with the user's build needs one.
    pub(super) fn effective_mode(&self, st: &BuildState) -> SavedMode {
        if let PageView::Saved(id) = self.view
            && self.saved_mode == SavedMode::Compare
            && st.mine.is_none()
            && !st.loading
        {
            let (a, b) = self.pair(id);
            if a == Side::Mine || b == Side::Mine {
                return SavedMode::View;
            }
        }
        self.saved_mode
    }

    /// Selects saved build `id`: its own page, or B of the comparison being shown.
    pub(super) fn select_saved(&mut self, id: u64) {
        if self.view == PageView::Single {
            self.saved_mode = SavedMode::View;
        }
        self.view = PageView::Saved(id);
        self.load_open = false;
        self.swapped = false;
        if self.pair_a == Side::Saved(id) {
            self.pair_a = Side::Mine;
        }
    }

    fn side_build(&mut self, st: &BuildState, side: Side) -> Option<Result<Arc<Character>, String>> {
        match side {
            Side::Mine => st.mine.as_ref().map(|m| Ok(m.data.clone())),
            Side::Saved(id) => self.library_build(id),
        }
    }

    fn side_name(&self, s: &Bt, st: &BuildState, side: Side) -> String {
        match side {
            Side::Mine => match &st.mine {
                Some(m) if !m.data.name.is_empty() => m.data.name.clone(),
                Some(m) => default_name(&m.data),
                None => s.my_build_opt.to_owned(),
            },
            Side::Saved(id) => self.library.get(id).map(|b| b.name.clone()).unwrap_or_default(),
        }
    }

    fn comparison(&mut self, a: &Arc<Character>, b: &Arc<Character>) -> (Arc<Comparison>, Vec<HashSet<String>>) {
        let key = (Arc::as_ptr(a) as usize, Arc::as_ptr(b) as usize);
        if self.cmp.as_ref().is_none_or(|c| c.key != key) {
            let cmp = Arc::new(Comparison::new(a, b));
            let key_mods = cmp
                .gear
                .iter()
                .map(|g| {
                    g.target
                        .as_ref()
                        .filter(|t| t.rarity != Rarity::Unique)
                        .map(|t| trade::key_mod_templates(t, &self.trade_defaults).into_iter().collect())
                        .unwrap_or_default()
                })
                .collect();
            self.cmp = Some(CmpCache { key, cmp, key_mods });
        }
        let c = self.cmp.as_ref().expect("cached");
        (c.cmp.clone(), c.key_mods.clone())
    }

    // -----------------------------------------------------------------------
    // Mode switch and the pair
    // -----------------------------------------------------------------------

    /// Over a comparison: back to the build's own page, Refresh, and the two compared
    /// builds (A toward B) over the two halves of the header. The build's own page has
    /// its buttons in its header ([`Self::saved_header`]).
    pub(super) fn saved_bar(&mut self, ui: &mut Ui, s: &Bt, st: &BuildState, id: u64) {
        if self.effective_mode(st) != SavedMode::Compare {
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if ghost_button(ui, &format!("‹  {}", s.saved_view)).clicked() {
                self.saved_mode = SavedMode::View;
            }
            self.saved_refresh_button(ui, s, id);
        });
        ui.add_space(6.0);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 30.0),
            Layout::left_to_right(Align::Center),
            |ui| self.pair_pickers(ui, s, st, id),
        );
        ui.add_space(12.0);
    }

    /// "Compare" on a build's own page: with the user's build, else with another saved one.
    fn start_compare(&mut self, st: &BuildState, id: u64) {
        self.pair_a = if st.mine.is_some() {
            Side::Mine
        } else if let Some(other) = self.library.builds.iter().find(|b| b.id != id) {
            Side::Saved(other.id)
        } else {
            return;
        };
        self.swapped = false;
        self.saved_mode = SavedMode::Compare;
    }

    /// "Refresh": reads the saved build again from its link (pobb.in, pastebin, …); for a
    /// poe.ninja page it opens the page and waits for the code the user copies there.
    /// Without a link it opens the edit panel on the link field.
    fn saved_refresh_button(&mut self, ui: &mut Ui, s: &Bt, id: u64) {
        let Some(b) = self.library.get(id) else {
            return;
        };
        let page = b.link.as_deref().and_then(character_page);
        let link = b.link.clone().filter(|l| valtrix_build::pob::detect_link(l).is_some());
        let busy = self.refreshing.values().any(|v| *v == id);
        if busy {
            ui.add(egui::Spinner::new().size(14.0).color(accent()));
            ui.label(RichText::new(s.refresh_running).size(12.0).color(skin().text_dim));
            return;
        }
        let resp = icon_text_button(ui, Icon::Refresh, s.refresh_saved, false);
        let from = match (&link, &page) {
            (Some(l), _) => Some(fmt1(s.refresh_tip_fmt, l)),
            (None, Some((_, name))) => Some(fmt1(s.refresh_page_tip_fmt, name)),
            (None, None) => None,
        };
        let tip = match (from, b.refreshed) {
            (None, _) => s.refresh_no_link_tip.to_owned(),
            (Some(from), 0) => from,
            (Some(from), t) => format!(
                "{from}\n{}",
                fmt1(
                    s.refresh_last_fmt,
                    age_text(
                        s,
                        SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.as_secs())
                            .saturating_sub(t),
                    ),
                )
            ),
        };
        if resp.on_hover_text(tip).clicked() {
            if let Some(l) = link {
                if !self.offline
                    && let Some(ticket) = self.svc.resolve(&l)
                {
                    self.refreshing.insert(ticket, id);
                    self.refresh_note = None;
                }
            } else if let Some((url, name)) = page {
                self.refresh_note = None;
                self.watch_page(&url, name, WatchFor::Saved(id));
            } else {
                self.edit_link(id);
            }
        }
        // The result of the last refresh, for a few seconds.
        if let Some((nid, err, at)) = &self.refresh_note
            && *nid == id
            && at.elapsed() < Duration::from_secs(6)
        {
            ui.add_space(6.0);
            match err {
                None => ui.label(RichText::new(s.refresh_done).size(12.0).color(OK)),
                Some(e) => ui
                    .label(RichText::new(s.refresh_failed).size(12.0).color(DANGER))
                    .on_hover_text(e.as_str()),
            };
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
    }

    /// Options of a side's picker: the selected card's side lists saved builds, the other
    /// side the user's build and saved builds (never the build on the opposite side).
    fn side_options(&self, s: &Bt, st: &BuildState, card_side: bool, other: Side) -> Vec<(Side, String)> {
        let mut out = Vec::new();
        if !card_side && st.mine.is_some() {
            let name = self.side_name(s, st, Side::Mine);
            out.push((Side::Mine, format!("{} · {name}", s.my_build_opt)));
        }
        for b in &self.library.builds {
            let side = Side::Saved(b.id);
            if side != other {
                out.push((side, b.name.clone()));
            }
        }
        out
    }

    /// Applies a picker change: the card's side selects another card, the other side
    /// changes `pair_a`.
    fn pick_side(&mut self, card_side: bool, value: Side) {
        if card_side {
            if let Side::Saved(id) = value {
                self.view = PageView::Saved(id);
            }
        } else {
            self.pair_a = value;
        }
    }

    /// A, swap, B over the full width.
    fn pair_pickers(&mut self, ui: &mut Ui, s: &Bt, st: &BuildState, id: u64) {
        let (a, b) = self.pair(id);
        ui.spacing_mut().item_spacing.x = 6.0;
        let w = ((ui.available_width() - 30.0 - 2.0 * 20.0 - 4.0 * 6.0) / 2.0).max(120.0);
        mark_slot(ui, "A", s.pair_a_tip);
        let mut va = a;
        let opts_a = self.side_options(s, st, self.swapped, b);
        if dropdown(ui, "pair-a", w, &mut va, &opts_a).changed() {
            self.pick_side(self.swapped, va);
        }
        if swap_button(ui, s.pair_swap_tip).clicked() {
            self.swapped = !self.swapped;
        }
        let mut vb = b;
        let opts_b = self.side_options(s, st, !self.swapped, a);
        if dropdown(ui, "pair-b", w, &mut vb, &opts_b).changed() {
            self.pick_side(!self.swapped, vb);
        }
        mark_slot(ui, "B", s.pair_b_tip);
    }

    // -----------------------------------------------------------------------
    // A saved build on its own page
    // -----------------------------------------------------------------------

    pub(super) fn saved_view(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, lang: Language, st: &BuildState, id: u64) {
        let Some(entry) = self.library.get(id).cloned() else {
            self.view = PageView::Single;
            return;
        };
        let ch = match self.library_build(id) {
            Some(Ok(ch)) => ch,
            Some(Err(e)) => {
                banner(ui, DANGER, &entry.name, &fmt1(s.parse_failed_fmt, e));
                return;
            }
            None => return,
        };
        // No build of one's own yet (and the load card is not already asking for one).
        if st.mine.is_none() && !st.loading && !self.load_open {
            self.no_mine(ui, s);
            ui.add_space(12.0);
        }
        self.saved_header(ui, t, s, st, &entry, &ch);
        ui.add_space(12.0);
        self.character_view(ui, t, s, lang, &ch);
    }

    /// Compare, "use as my build", Refresh (drawn right to left); returns the clicks on
    /// the first two.
    fn saved_buttons(&mut self, ui: &mut Ui, s: &Bt, st: &BuildState, id: u64) -> (bool, bool) {
        ui.spacing_mut().item_spacing.x = 8.0;
        let can_compare = st.mine.is_some() || self.library.builds.len() >= 2;
        let label = if st.mine.is_some() {
            s.saved_compare_mine
        } else {
            s.saved_compare
        };
        let compare = ui
            .add_enabled_ui(can_compare, |ui| primary_button(ui, label))
            .inner
            .on_disabled_hover_text(s.saved_no_mine_tip)
            .clicked();
        let use_mine = ghost_button(ui, s.use_as_mine)
            .on_hover_text(s.use_as_mine_tip)
            .clicked();
        self.saved_refresh_button(ui, s, id);
        (compare, use_mine)
    }

    fn saved_header(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, st: &BuildState, b: &SavedBuild, ch: &Character) {
        let mut use_mine = false;
        let mut compare = false;
        // Narrow windows: the buttons go under the name.
        let narrow = ui.available_width() < 800.0;
        hero_card(ui, accent2(), |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
                skill_tile(
                    ui,
                    r,
                    &self.icons,
                    valtrix_build::compare::main_skill_name(ch),
                    &ch.class.chars().next().map(String::from).unwrap_or_default(),
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.horizontal(|ui| {
                        caption(ui, s.saved_kicker);
                        if let Some(l) = &b.link {
                            ui.label(RichText::new(library::link_text(l)).size(12.0).color(skin().text_faint));
                        }
                    });
                    let w = ui.available_width() - if narrow { 0.0 } else { 400.0 };
                    let name = truncated(ui, &b.name, semibold(22.0), skin().text, w);
                    ui.label(egui::WidgetText::Galley(name)).on_hover_text(&b.name);
                    let mut line = Vec::new();
                    if !ch.class.is_empty() {
                        line.push(ch.class.clone());
                    }
                    if ch.level > 0 {
                        line.push(fmt1(t.build_level_fmt, ch.level));
                    }
                    if let Some(sk) = valtrix_build::compare::main_skill_name(ch) {
                        line.push(sk.to_owned());
                    }
                    ui.label(sb(line.join("  ·  "), 13.0).color(accent_hi()));
                    if !b.note.is_empty() {
                        ui.label(RichText::new(&b.note).size(12.0).color(skin().text_dim));
                    }
                });
                if !narrow {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        (compare, use_mine) = self.saved_buttons(ui, s, st, b.id);
                    });
                }
            });
            if narrow {
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 30.0),
                    Layout::right_to_left(Align::Center),
                    |ui| (compare, use_mine) = self.saved_buttons(ui, s, st, b.id),
                );
            }
        });
        if compare {
            self.start_compare(st, b.id);
        }
        if use_mine && self.svc.import(&b.text, None, false) {
            self.view = PageView::Single;
            self.pair_a = Side::Mine;
            self.swapped = false;
        }
    }

    // -----------------------------------------------------------------------
    // Comparison
    // -----------------------------------------------------------------------

    pub(super) fn compare_view(&mut self, ui: &mut Ui, t: &Tr, s: &Bt, lang: Language, st: &BuildState, id: u64) {
        if self.library.get(id).is_none() {
            self.view = PageView::Single;
            return;
        }
        let (a, b) = self.pair(id);
        let mut chars = Vec::new();
        for side in [a, b] {
            match self.side_build(st, side) {
                Some(Ok(ch)) => chars.push(ch),
                Some(Err(e)) => {
                    banner(ui, DANGER, &self.side_name(s, st, side), &fmt1(s.parse_failed_fmt, e));
                    return;
                }
                None if side == Side::Mine => {
                    self.no_mine(ui, s);
                    return;
                }
                None => {
                    // The other side was removed: back to the user's build.
                    self.pair_a = Side::Mine;
                    self.swapped = false;
                    return;
                }
            }
        }
        let (mine, target) = (chars[0].clone(), chars[1].clone());
        let words = Words::new(s, a, b);
        let names = (self.side_name(s, st, a), self.side_name(s, st, b));
        let (cmp, key_mods) = self.comparison(&mine, &target);
        let numbers = engine_numbers(&self.engine.svc, &cmp, &mine, &target);
        // What each step gives build A, from the engine (a Path of Building build only).
        let gains = match &mine.pob_xml {
            Some(xml) => gains::all(&self.engine.svc, xml, &cmp),
            None => vec![StepGain::None; cmp.steps.len()],
        };
        self.compare_header(ui, t, s, &mine, &target, &names, &words, &cmp);
        ui.add_space(14.0);

        // Next steps next to the key numbers (stacked when narrow).
        let ticks = tick_store(a, b);
        let gap = 12.0;
        let avail = ui.available_width();
        if avail >= 760.0 {
            let left = ((avail - gap) * 0.58).floor();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.vertical(|ui| {
                    ui.set_width(left);
                    self.dev_scroll(ui, "steps");
                    self.steps_card(
                        ui,
                        t,
                        s,
                        lang,
                        &cmp,
                        &gains,
                        ticks.as_ref(),
                        &words,
                        Some(Pair::new("cmp-top", 0)),
                    );
                });
                ui.vertical(|ui| {
                    ui.set_width(avail - left - gap);
                    numbers_card(
                        ui,
                        s,
                        lang,
                        &cmp,
                        &numbers,
                        &mine,
                        &target,
                        &words,
                        Some(Pair::new("cmp-top", 1)),
                    );
                });
            });
        } else {
            self.dev_scroll(ui, "steps");
            self.steps_card(ui, t, s, lang, &cmp, &gains, ticks.as_ref(), &words, None);
            ui.add_space(gap);
            numbers_card(ui, s, lang, &cmp, &numbers, &mine, &target, &words, None);
        }
        ui.add_space(20.0);
        self.dev_scroll(ui, "skills");
        skills_section(ui, t, s, lang, &self.icons, &cmp, &mine, &target, &words);
        ui.add_space(20.0);
        self.dev_scroll(ui, "gear");
        let trade = self.trade_ctx(lang);
        gear_section(
            ui,
            t,
            s,
            &self.icons,
            &cmp,
            &key_mods,
            &trade,
            &words,
            &mut self.gear_everything,
        );
        self.open_similar(&trade);
        ui.add_space(20.0);
        self.dev_scroll(ui, "tree");
        self.cmp_tree
            .show_compare(ui, s, &self.icons, &mine, &target, &cmp.tree);
        ui.add_space(12.0);
        ui.label(RichText::new(s.cmp_note).size(12.0).italics().color(skin().text_faint));
    }

    fn no_mine(&mut self, ui: &mut Ui, s: &Bt) {
        hero_card(ui, accent(), |ui| {
            ui.set_width(ui.available_width());
            ui.label(sb(s.cmp_no_mine_title, 17.0).color(skin().text));
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(s.cmp_no_mine).size(12.5).color(skin().text_dim)).wrap());
            ui.add_space(10.0);
            if primary_button(ui, s.cmp_pick_mine).clicked() {
                self.load_open = true;
                self.load_mode = LoadMode::Mine;
                self.load_tab = LoadTab::Local;
            }
        });
    }

    // -----------------------------------------------------------------------
    // Header
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn compare_header(
        &mut self,
        ui: &mut Ui,
        t: &Tr,
        s: &Bt,
        mine: &Character,
        target: &Character,
        names: &(String, String),
        words: &Words,
        cmp: &Comparison,
    ) {
        hero_card(ui, accent2(), |ui| {
            ui.set_width(ui.available_width());
            let w = ui.available_width();
            let ring = 132.0;
            let side = ((w - ring - 24.0) / 2.0).max(120.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.vertical(|ui| {
                    ui.set_width(side);
                    side_block(ui, t, &self.icons, words.kicker_a, &names.0, mine, accent(), false);
                });
                ui.vertical(|ui| {
                    ui.set_width(ring);
                    match_ring(ui, ring, cmp.scores.overall, s.cmp_match);
                });
                ui.vertical(|ui| {
                    ui.set_width(side);
                    ui.with_layout(Layout::top_down(Align::Max), |ui| {
                        side_block(ui, t, &self.icons, words.kicker_b, &names.1, target, accent2(), true);
                    });
                });
            });
            ui.add_space(12.0);
            // Per-area meters.
            let sc = cmp.scores;
            let mut areas = vec![
                (s.cmp_skills, sc.skills),
                (s.cmp_gear, sc.gear),
                (s.cmp_stats, sc.stats),
            ];
            if cmp.tree.both {
                areas.insert(1, (s.cmp_tree, sc.tree));
            }
            let gap = 14.0;
            let mw = (w - gap * (areas.len() as f32 - 1.0)) / areas.len() as f32;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (label, v) in areas {
                    meter(ui, label, v, mw);
                }
            });
            if !cmp.tree.same_class {
                ui.add_space(8.0);
                let class = |c: &Character| {
                    if c.base_class.is_empty() {
                        c.class.clone()
                    } else {
                        c.base_class.clone()
                    }
                };
                ui.label(
                    RichText::new(fmt2(s.cmp_class_diff_fmt, class(mine), class(target)))
                        .size(12.0)
                        .color(WARN),
                );
            }
        });
    }

    // -----------------------------------------------------------------------
    // Next steps
    // -----------------------------------------------------------------------

    /// `ticks`: the saved build the ticks are kept in and their id prefix.
    #[allow(clippy::too_many_arguments)]
    fn steps_card(
        &mut self,
        ui: &mut Ui,
        t: &Tr,
        s: &Bt,
        lang: Language,
        cmp: &Comparison,
        gains: &[StepGain],
        ticks: Option<&(u64, String)>,
        words: &Words,
        pair: Option<Pair>,
    ) {
        let entry = ticks.and_then(|(id, _)| self.library.get(*id).cloned());
        let prefix = ticks.map_or("", |(_, p)| p.as_str());
        let is_done = |step: &str| entry.as_ref().is_some_and(|e| e.is_done(&format!("{prefix}{step}")));
        let total = cmp.steps.len();
        let done = cmp.steps.iter().filter(|st| is_done(&st.id)).count();
        let mut toggle: Option<(String, bool)> = None;
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            let top = ui.cursor().top();
            ui.horizontal(|ui| {
                caption(ui, s.steps_title);
                if total > 0 {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(fmt2(s.steps_done_fmt, done, total))
                                .size(12.0)
                                .color(skin().text_faint),
                        )
                        .on_hover_text(words.steps_tip);
                    });
                }
            });
            if total == 0 {
                ui.add_space(8.0);
                ui.label(RichText::new(words.steps_none).size(12.5).color(OK));
                pad_to_pair(ui, pair, top);
                return;
            }
            ui.add_space(6.0);
            progress_bar(ui, done as f32 / total as f32, 4.0);
            ui.add_space(8.0);
            // By what a step gives once the engine has measured them all; the comparison's
            // own order until then (the list is not shuffled while it is read).
            let measured = gains::order(cmp, gains);
            if measured.is_none() && gains.contains(&StepGain::Waiting) {
                ui.label(RichText::new(s.steps_measuring).size(11.5).color(skin().text_faint));
                ui.add_space(4.0);
            }
            let by_gain = measured.unwrap_or_else(|| (0..cmp.steps.len()).collect());
            // Open steps first, ticked ones at the end.
            let mut order: Vec<usize> = by_gain
                .iter()
                .copied()
                .filter(|i| !is_done(&cmp.steps[*i].id))
                .collect();
            order.extend(by_gain.iter().copied().filter(|i| is_done(&cmp.steps[*i].id)));
            let shown = if self.all_steps {
                order.len()
            } else {
                STEPS_SHOWN.min(order.len())
            };
            ui.spacing_mut().item_spacing.y = 2.0;
            for &i in &order[..shown] {
                let st = &cmp.steps[i];
                let d = is_done(&st.id);
                if step_row(ui, t, s, lang, &self.icons, cmp, st, gains[i], d, words) && entry.is_some() {
                    toggle = Some((format!("{prefix}{}", st.id), !d));
                }
            }
            if order.len() > STEPS_SHOWN {
                ui.add_space(6.0);
                let label = if self.all_steps {
                    s.steps_show_less.to_owned()
                } else {
                    fmt1(s.steps_show_all_fmt, order.len())
                };
                if ghost_button(ui, &label).clicked() {
                    self.all_steps = !self.all_steps;
                }
            }
            pad_to_pair(ui, pair, top);
        });
        if let (Some((step, on)), Some((id, _))) = (toggle, ticks) {
            self.library.set_done(*id, &step, on);
        }
    }
}

/// An "A" / "B" mark with its meaning on hover.
fn mark_slot(ui: &mut Ui, mark: &str, tip: &str) {
    let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
    super::library::pair_mark(ui.painter(), r.center(), mark);
    resp.on_hover_text(tip);
}

/// Square button with the swap arrows.
fn swap_button(ui: &mut Ui, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(R_MD),
        lerp_color(skin().bg2, accent().gamma_multiply(0.18), h),
        Stroke::new(1.0, lerp_color(skin().border_soft, accent().gamma_multiply(0.7), h)),
        StrokeKind::Inside,
    );
    card_icon(
        p,
        rect.shrink(8.0),
        CardIcon::Swap,
        lerp_color(skin().text_dim, accent_hi(), h),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip)
}

/// One build in the header: caption, name, class · level · main skill.
#[allow(clippy::too_many_arguments)]
fn side_block(
    ui: &mut Ui,
    t: &Tr,
    icons: &Icons,
    kicker: &str,
    name: &str,
    ch: &Character,
    tint: Color32,
    right: bool,
) {
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.label(
        sb(kicker.to_uppercase(), 11.0)
            .color(lerp_color(skin().text_faint, tint, 0.7))
            .extra_letter_spacing(1.0),
    );
    let w = ui.available_width();
    let name_g = truncated(ui, name, semibold(19.0), skin().text, w);
    ui.label(egui::WidgetText::Galley(name_g));
    let mut line = Vec::new();
    if !ch.class.is_empty() {
        line.push(ch.class.clone());
    }
    if ch.level > 0 {
        line.push(fmt1(t.build_level_fmt, ch.level));
    }
    ui.label(sb(line.join("  ·  "), 13.0).color(accent_hi()));
    if let Some(skill) = valtrix_build::compare::main_skill_name(ch) {
        let layout = if right {
            Layout::right_to_left(Align::Center)
        } else {
            Layout::left_to_right(Align::Center)
        };
        ui.allocate_ui_with_layout(vec2(w, 26.0), layout, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            skill_tile(ui, r, icons, Some(skill), "");
            ui.label(RichText::new(skill).size(12.5).color(skin().text_dim));
        });
    }
}

/// The overall match as a ring that fills from the top (accent → accent2).
fn match_ring(ui: &mut Ui, size: f32, value: f32, label: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let id = ui.scope_id().with(("match-ring", (value * 1000.0) as i32));
    let v = value.clamp(0.0, 1.0) * grow_in(ui, id, 0.7);
    let p = ui.painter();
    let c = r.center();
    let rad = size / 2.0 - 10.0;
    if !flat() {
        glow(
            p,
            Rect::from_center_size(c, vec2(rad, rad)),
            (rad / 2.0) as u8,
            accent2(),
            0.35,
        );
    }
    p.circle_stroke(c, rad, Stroke::new(8.0, skin().bg4));
    let n = 96;
    let lit = (n as f32 * v).round() as usize;
    let tau = std::f32::consts::TAU;
    for i in 0..lit {
        let a0 = i as f32 / n as f32 * tau - std::f32::consts::FRAC_PI_2;
        let a1 = (i + 1) as f32 / n as f32 * tau - std::f32::consts::FRAC_PI_2 + 0.01;
        let col = lerp_color(accent(), accent2(), i as f32 / n as f32);
        p.line_segment(
            [c + vec2(a0.cos(), a0.sin()) * rad, c + vec2(a1.cos(), a1.sin()) * rad],
            Stroke::new(8.0, col),
        );
    }
    let pct = format!("{}%", (value * 100.0).round() as i32);
    p.text(
        c - vec2(0.0, 7.0),
        Align2::CENTER_CENTER,
        pct,
        semibold(26.0),
        skin().text,
    );
    p.text(
        c + vec2(0.0, 16.0),
        Align2::CENTER_CENTER,
        label.to_uppercase(),
        semibold(11.0),
        skin().text_faint,
    );
}

/// Label, percentage and a thin bar.
fn meter(ui: &mut Ui, label: &str, v: f32, w: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
    let p = ui.painter();
    p.text(
        pos2(r.left(), r.top() + 7.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        skin().text_dim,
    );
    p.text(
        pos2(r.right(), r.top() + 7.0),
        Align2::RIGHT_CENTER,
        format!("{}%", (v * 100.0).round() as i32),
        semibold(12.5),
        lerp_color(score_color(v), skin().text, 0.3),
    );
    let bar = Rect::from_min_size(pos2(r.left(), r.bottom() - 6.0), vec2(w, 5.0));
    let id = ui.scope_id().with(("meter", label));
    let k = grow_in(ui, id, 0.6);
    let p = ui.painter();
    p.rect_filled(bar, CornerRadius::same(2), skin().bg4);
    let mut fill = bar;
    fill.set_width(bar.width() * (v * k).clamp(0.0, 1.0));
    p.rect_filled(fill, CornerRadius::same(2), score_color(v).gamma_multiply(0.85));
}

fn progress_bar(ui: &mut Ui, v: f32, h: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    paint_bar(ui.painter(), r, v);
}

fn paint_bar(p: &egui::Painter, r: Rect, v: f32) {
    let radius = (r.height() / 2.0) as u8;
    p.rect_filled(r, CornerRadius::same(radius), skin().bg4);
    if v > 0.0 {
        let mut fill = r;
        fill.set_width((r.width() * v.clamp(0.0, 1.0)).max(r.height()));
        gradient_rect(p, fill, radius, 0.9);
    }
}

// ---------------------------------------------------------------------------
// Steps
// ---------------------------------------------------------------------------

/// What a step row shows on its left.
enum StepPic<'a> {
    Gem(&'a str),
    Item(&'a Item),
    Node(u32),
    Dot(Color32),
}

fn stat_label(s: &Bt, key: StatKey) -> &'static str {
    match key {
        StatKey::Life => s.life,
        StatKey::EnergyShield => s.energy_shield,
        StatKey::Mana => s.mana,
        StatKey::Spirit => s.spirit,
        StatKey::Ehp => s.ehp_short,
        StatKey::Armour => s.armour,
        StatKey::Evasion => s.evasion,
        StatKey::FireRes => s.fire,
        StatKey::ColdRes => s.cold,
        StatKey::LightningRes => s.lightning,
        StatKey::ChaosRes => s.chaos,
        StatKey::Dps => s.main_dps,
        StatKey::Str => s.strength,
        StatKey::Dex => s.dexterity,
        StatKey::Int => s.intelligence,
    }
}

fn stat_color(key: StatKey) -> Color32 {
    match key {
        StatKey::Life => LIFE,
        StatKey::EnergyShield => ES,
        StatKey::Mana => MANA,
        StatKey::Spirit => SPIRIT,
        StatKey::Ehp | StatKey::Dps => accent_hi(),
        StatKey::Armour => ARMOUR,
        StatKey::Evasion => EVASION,
        StatKey::FireRes => FIRE,
        StatKey::ColdRes => COLD,
        StatKey::LightningRes => LIGHTNING,
        StatKey::ChaosRes => CHAOS,
        StatKey::Str => STR,
        StatKey::Dex => DEX,
        StatKey::Int => INT,
    }
}

fn stat_value(key: StatKey, v: f64, lang: Language) -> String {
    match key {
        k if k.is_resist() => format!("{}%", num1(v)),
        StatKey::Dps => compact(v),
        _ => group_int(v, lang),
    }
}

fn node_name(id: u32) -> String {
    let tree = passive_tree();
    tree.node(id)
        .map_or_else(|| id.to_string(), |n| gt::passive(tree.name(n)).to_owned())
}

/// Title, detail and picture of a step.
fn step_text<'a>(
    t: &Tr,
    s: &Bt,
    lang: Language,
    cmp: &'a Comparison,
    step: &'a Step,
    words: &Words,
) -> (String, String, StepPic<'a>) {
    let slot_item = |slot: &str| cmp.gear.iter().find(|g| g.slot == slot).and_then(|g| g.target.as_ref());
    match step {
        Step::Ascendancy { target } => (
            fmt1(s.st_ascendancy_fmt, target),
            words.ascendancy_d.to_owned(),
            StepPic::Dot(SPIRIT),
        ),
        Step::Resist { key, mine, target } => (
            fmt1(s.st_resist_fmt, stat_label(s, *key)),
            fmt2(
                s.st_now_target_fmt,
                stat_value(*key, *mine, lang),
                stat_value(*key, *target, lang),
            ),
            StepPic::Dot(stat_color(*key)),
        ),
        Step::Stat { key, mine, target } => (
            fmt1(s.st_stat_fmt, stat_label(s, *key)),
            fmt2(
                s.st_now_target_fmt,
                stat_value(*key, *mine, lang),
                stat_value(*key, *target, lang),
            ),
            StepPic::Dot(stat_color(*key)),
        ),
        Step::AddSkill { skill, main } => (
            fmt1(s.st_add_skill_fmt, gt::gem(skill)),
            if *main { s.st_add_main_d } else { words.add_skill_d }.to_owned(),
            StepPic::Gem(skill),
        ),
        Step::AddSupport { skill, support, .. } => (
            fmt1(s.st_add_support_fmt, gt::gem(support)),
            fmt1(s.st_support_for_fmt, gt::gem(skill)),
            StepPic::Gem(support),
        ),
        Step::RemoveSupport { skill, support } => (
            fmt1(s.st_remove_support_fmt, gt::gem(support)),
            fmt1(s.st_remove_support_d_fmt, gt::gem(skill)),
            StepPic::Gem(support),
        ),
        Step::GemLevel { gem, mine, target } => (
            fmt2(&fmt1(s.st_gem_level_fmt, gt::gem(gem)), mine, target),
            s.st_gem_level_d.to_owned(),
            StepPic::Gem(gem),
        ),
        Step::GemQuality { gem, mine, target } => (
            fmt2(
                &fmt1(s.st_gem_quality_fmt, gt::gem(gem)),
                format!("{mine}%"),
                format!("{target}%"),
            ),
            s.st_gem_quality_d.to_owned(),
            StepPic::Gem(gem),
        ),
        Step::WeaponSets { skill, sets } => (
            fmt1(
                &s.st_weapon_sets_fmt.replacen("{}", gt::gem(skill), 1),
                gems::sets_text(valtrix_build::WeaponSets::new(
                    sets.contains(&1),
                    sets.contains(&2),
                    sets.contains(&3),
                )),
            ),
            s.st_weapon_sets_d.to_owned(),
            StepPic::Gem(skill),
        ),
        Step::Keystone { node, take } => (
            fmt1(
                if *take {
                    s.st_take_keystone_fmt
                } else {
                    s.st_refund_keystone_fmt
                },
                node_name(*node),
            ),
            passive_tree()
                .node(*node)
                .and_then(|n| passive_tree().stats(n).first().map(|l| gt::stat(l).into_owned()))
                .unwrap_or_default(),
            StepPic::Node(*node),
        ),
        Step::Notable { node, take, ascendancy } => (
            fmt1(if *take { s.st_take_fmt } else { s.st_refund_fmt }, node_name(*node)),
            if *ascendancy {
                s.st_asc_notable_d
            } else {
                s.st_notable_d
            }
            .to_owned(),
            StepPic::Node(*node),
        ),
        Step::Passives { take, refund } => (
            fmt2(s.st_passives_fmt, take, refund),
            s.st_passives_d.to_owned(),
            StepPic::Dot(take_color()),
        ),
        Step::Unique { slot, name } => (
            fmt1(s.st_unique_fmt, gt::name(name)),
            fmt1(s.st_unique_d_fmt, gear::slot_label(s, slot)),
            slot_item(slot).map_or(StepPic::Dot(RARITY_UNIQUE), StepPic::Item),
        ),
        Step::Gear { slot, missing, score } => (
            fmt1(s.st_gear_fmt, gear::slot_label(s, slot)),
            fmt2(s.st_gear_d_fmt, (score * 100.0).round() as i32, missing),
            slot_item(slot).map_or(StepPic::Dot(RARITY_RARE), StepPic::Item),
        ),
        Step::Level { mine, target } => (
            fmt2(s.st_level_fmt, mine, target),
            {
                let _ = t;
                s.st_level_d.to_owned()
            },
            StepPic::Dot(accent_hi()),
        ),
    }
}

fn priority_style(s: &Bt, p: Priority) -> (&'static str, Color32) {
    match p {
        Priority::High => (s.prio_high, WARN),
        Priority::Medium => (s.prio_medium, accent_hi()),
        Priority::Low => (s.prio_low, skin().text_faint),
    }
}

/// One checklist row; returns `true` when clicked (tick / untick).
#[allow(clippy::too_many_arguments)]
fn step_row(
    ui: &mut Ui,
    t: &Tr,
    s: &Bt,
    lang: Language,
    icons: &Icons,
    cmp: &Comparison,
    st: &NextStep,
    gain: StepGain,
    done: bool,
    words: &Words,
) -> bool {
    let (title, detail, pic) = step_text(t, s, lang, cmp, &st.step, words);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp.clicked();
    }
    let id = ui.scope_id().with(("step", &st.id));
    let h = anim(ui.ctx(), id.with("h"), resp.hovered(), 0.12);
    let d = anim(ui.ctx(), id.with("done"), done, 0.2);
    let (prio, pcol) = priority_style(s, gains::priority(st.priority, gain));
    // A measured step tells what it gives instead of the priority's word.
    let (prio, label_col) = match gain {
        StepGain::Ready(g) => {
            let (lead, _) = g.lead();
            let color = match lead {
                v if v.abs() < 0.5 => skin().text_faint,
                v if v > 0.0 => OK,
                _ => DANGER,
            };
            (gains::label(&g, s.power_ehp), color)
        }
        StepGain::Waiting => ("…".to_owned(), skin().text_faint),
        StepGain::None => (prio.to_uppercase(), pcol),
    };
    let p = ui.painter();
    if h > 0.0 {
        p.rect_filled(rect, CornerRadius::same(R_SM), skin().bg3.gamma_multiply(h * 0.8));
    }
    // Priority bar.
    let bar = Rect::from_min_size(
        pos2(rect.left() + 1.0, rect.top() + 9.0),
        vec2(2.5, rect.height() - 18.0),
    );
    p.rect_filled(bar, CornerRadius::same(1), pcol.gamma_multiply(1.0 - 0.6 * d));
    // Check circle.
    let cc = pos2(rect.left() + 19.0, rect.center().y);
    p.circle(
        cc,
        8.5,
        lerp_color(skin().bg1, OK.gamma_multiply(0.25), d),
        Stroke::new(1.2, lerp_color(lerp_color(skin().border, accent(), h), OK, d)),
    );
    if d > 0.01 {
        card_icon(
            p,
            Rect::from_center_size(cc, vec2(10.0, 10.0)),
            CardIcon::Check,
            OK.gamma_multiply(d),
        );
    }
    // Picture.
    let pic_r = Rect::from_center_size(pos2(rect.left() + 48.0, rect.center().y), vec2(28.0, 28.0));
    let fade = 1.0 - 0.5 * d;
    match pic {
        StepPic::Gem(name) => {
            let gem = valtrix_build::Gem {
                name: name.to_owned(),
                gem_id: String::new(),
                skill_id: String::new(),
                level: None,
                quality: None,
                support: false,
                icon: None,
            };
            let info = gems().find("", "", name);
            gems::gem_picture(ui, pic_r, icons, &gem, info, false);
        }
        StepPic::Item(item) => item_pic(ui, pic_r, icons, item),
        StepPic::Node(node) => {
            if !super::tree::node_art(ui, pic_r.expand(4.0), icons, node) {
                node_glyph(ui.painter(), pic_r, node);
            }
        }
        StepPic::Dot(c) => {
            let p = ui.painter();
            p.circle_filled(pic_r.center(), 9.0, c.gamma_multiply(0.15));
            p.circle_filled(pic_r.center(), 4.5, c);
        }
    }
    if d > 0.01 {
        // Dim the picture of a ticked step.
        ui.painter().rect_filled(
            pic_r.expand(1.0),
            CornerRadius::same(R_SM),
            skin().bg2.gamma_multiply(0.5 * d),
        );
    }
    let x = rect.left() + 70.0;
    let prio_g = ui
        .painter()
        .layout_no_wrap(prio, semibold(11.0), label_col.gamma_multiply(fade));
    let tw = (rect.right() - 12.0 - prio_g.size().x - 10.0 - x).max(60.0);
    let title_c = lerp_color(skin().text, skin().text_faint, d);
    let mut job = LayoutJob::single_section(
        title,
        TextFormat {
            font_id: semibold(12.5),
            color: title_c,
            strikethrough: if done {
                Stroke::new(1.0, skin().text_faint)
            } else {
                Stroke::NONE
            },
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(tw);
    let title_g = ui.fonts_mut(|f| f.layout_job(job));
    let detail_g = truncated(ui, &detail, FontId::proportional(12.0), skin().text_faint, tw);
    let total = title_g.size().y + detail_g.size().y;
    let y = rect.center().y - total / 2.0;
    let th = title_g.size().y;
    let p = ui.painter();
    p.galley(pos2(x, y), title_g, title_c);
    p.galley(pos2(x, y + th), detail_g, skin().text_faint);
    p.galley(
        pos2(
            rect.right() - 10.0 - prio_g.size().x,
            rect.center().y - prio_g.size().y / 2.0,
        ),
        prio_g,
        label_col,
    );
    let clicked = resp.clicked();
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if let StepGain::Ready(g) = gain {
        resp.on_hover_text(fmt2(s.steps_gain_tip_fmt, gains::percent(g.dps), gains::percent(g.ehp)));
    }
    clicked
}

/// A passive node as a small styled glyph (keystone octagon, notable ring).
fn node_glyph(p: &egui::Painter, r: Rect, node: u32) {
    let tree = passive_tree();
    let kind = tree.node(node).map(|n| (n.kind, n.ascendancy > 0));
    let c = r.center();
    let col = match kind {
        Some((valtrix_build::data::NodeKind::Keystone, _)) => accent2(),
        Some((_, true)) => SPIRIT,
        _ => accent_hi(),
    };
    p.circle_filled(c, 11.0, col.gamma_multiply(0.12));
    match kind {
        Some((valtrix_build::data::NodeKind::Keystone, _)) => {
            let pts: Vec<_> = (0..8)
                .map(|i| {
                    let a = std::f32::consts::PI / 8.0 + std::f32::consts::TAU * i as f32 / 8.0;
                    c + vec2(a.cos(), a.sin()) * 9.0
                })
                .collect();
            p.add(egui::Shape::convex_polygon(
                pts,
                col.gamma_multiply(0.35),
                Stroke::new(1.4, col),
            ));
        }
        _ => {
            p.circle(c, 7.0, col.gamma_multiply(0.3), Stroke::new(1.4, col));
            p.circle_stroke(c, 9.5, Stroke::new(0.8, col.gamma_multiply(0.6)));
        }
    }
}

/// An item's picture fitted into `r` (rarity-tinted tile).
fn item_pic(ui: &Ui, r: Rect, icons: &Icons, item: &Item) {
    let color = gear::rarity(item.rarity);
    let p = ui.painter();
    p.rect(
        r,
        CornerRadius::same(R_SM),
        lerp_color(skin().bg0, color, 0.06),
        Stroke::new(1.0, color.gamma_multiply(0.35)),
        StrokeKind::Inside,
    );
    match icons.first(ui.ctx(), &gear::item_keys(item)) {
        Some(tex) => {
            let fit = doll::fit_rect(
                r.shrink(3.0),
                ui.ctx().tex_manager().read().meta(tex).map(|m| m.resolution),
            );
            p.image(
                tex,
                fit,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        None => doll::silhouette(p, r.shrink(4.0), &item.slot, color.gamma_multiply(0.9), true),
    }
}

// ---------------------------------------------------------------------------
// Key numbers
// ---------------------------------------------------------------------------

/// Both builds' key numbers from the embedded engine: one Path of Building version for
/// both sides (an export carries the numbers of whatever version and options made it).
enum EngineNumbers {
    /// Not two Path of Building builds, or the engine failed: the exports' numbers.
    Off,
    Running,
    Ready(Vec<StatDelta>),
}

fn engine_numbers(
    svc: &crate::engine::EngineService,
    cmp: &Comparison,
    mine: &Character,
    target: &Character,
) -> EngineNumbers {
    use crate::engine::Poll;
    let (Some(a), Some(b)) = (&mine.pob_xml, &target.pob_xml) else {
        return EngineNumbers::Off;
    };
    match (svc.defence(a), svc.defence(b)) {
        (Poll::Ready(da), Poll::Ready(db)) => EngineNumbers::Ready(
            cmp.stats
                .iter()
                .map(|d| StatDelta {
                    key: d.key,
                    mine: engine_value(&da.stats, d.key).or(d.mine),
                    target: engine_value(&db.stats, d.key).or(d.target),
                })
                .collect(),
        ),
        (Poll::Failed(_), _) | (_, Poll::Failed(_)) => EngineNumbers::Off,
        _ => EngineNumbers::Running,
    }
}

/// The engine's number for a key. The main skill's damage stays the comparison's own
/// (the skill cards below show every skill's engine damage; the build-wide calculation
/// may pick another main skill than the export did).
fn engine_value(st: &valtrix_pobcalc::Stats, key: StatKey) -> Option<f64> {
    let v = match key {
        StatKey::Life => st.life,
        StatKey::EnergyShield => st.es,
        StatKey::Mana => st.mana,
        StatKey::Spirit => st.spirit,
        StatKey::Ehp => st.ehp,
        StatKey::Armour => st.armour,
        StatKey::Evasion => st.evasion,
        StatKey::FireRes => st.fire,
        StatKey::ColdRes => st.cold,
        StatKey::LightningRes => st.lightning,
        StatKey::ChaosRes => st.chaos,
        StatKey::Dps => return None,
        StatKey::Str => st.str,
        StatKey::Dex => st.dex,
        StatKey::Int => st.int,
    };
    v.is_finite().then_some(v)
}

#[allow(clippy::too_many_arguments)]
fn numbers_card(
    ui: &mut Ui,
    s: &Bt,
    lang: Language,
    cmp: &Comparison,
    numbers: &EngineNumbers,
    mine: &Character,
    target: &Character,
    words: &Words,
    pair: Option<Pair>,
) {
    let stats = match numbers {
        EngineNumbers::Ready(stats) => stats.as_slice(),
        _ => cmp.stats.as_slice(),
    };
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        let top = ui.cursor().top();
        let w = ui.available_width();
        let (col_m, col_t, col_d) = (64.0, 64.0, 66.0);
        ui.horizontal(|ui| {
            caption(ui, s.key_numbers);
            if matches!(numbers, EngineNumbers::Running) {
                ui.add(egui::Spinner::new().size(11.0).color(accent()))
                    .on_hover_text(s.cmp_engine_running);
            }
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
            let p = ui.painter();
            let right = r.right();
            for (x, text) in [
                (right - col_d - col_t - col_m + col_m, words.col_a),
                (right - col_d, words.col_b),
            ] {
                p.text(
                    pos2(x - 4.0, r.center().y),
                    Align2::RIGHT_CENTER,
                    text.to_uppercase(),
                    semibold(11.0),
                    skin().text_faint,
                );
            }
        });
        if matches!(numbers, EngineNumbers::Ready(_)) {
            ui.add_space(2.0);
            ui.label(RichText::new(s.cmp_engine_badge).size(11.0).color(accent_hi()))
                .on_hover_text(s.cmp_engine_tip);
        }
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut last_group = 0;
        for d in stats {
            // Thin gaps between pools, resistances, damage and attributes.
            let group = match d.key {
                k if k.is_resist() => 2,
                StatKey::Dps => 3,
                StatKey::Str | StatKey::Dex | StatKey::Int => 4,
                StatKey::Ehp | StatKey::Armour | StatKey::Evasion => 1,
                _ => 0,
            };
            if group != last_group {
                ui.add_space(6.0);
                last_group = group;
            }
            stat_row(ui, s, lang, d, w, (col_m, col_t, col_d), mine, target);
        }
        pad_to_pair(ui, pair, top);
    });
}

#[allow(clippy::too_many_arguments)]
fn stat_row(
    ui: &mut Ui,
    s: &Bt,
    lang: Language,
    d: &StatDelta,
    w: f32,
    cols: (f32, f32, f32),
    mine: &Character,
    target: &Character,
) {
    let (col_m, col_t, col_d) = cols;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 27.0), Sense::hover());
    let p = ui.painter();
    let color = stat_color(d.key);
    p.circle_filled(pos2(rect.left() + 3.0, rect.center().y), 2.6, color);
    let label_w = rect.width() - col_m - col_t - col_d - 16.0;
    let lg = truncated(
        ui,
        stat_label(s, d.key),
        FontId::proportional(12.0),
        skin().text_dim,
        label_w,
    );
    let p = ui.painter();
    p.galley(
        pos2(rect.left() + 11.0, rect.center().y - lg.size().y / 2.0),
        lg,
        skin().text_dim,
    );
    let fmt = |v: Option<f64>| v.map_or_else(|| "—".to_owned(), |v| stat_value(d.key, v, lang));
    let x_d = rect.right();
    let x_t = x_d - col_d;
    let x_m = x_t - col_t;
    p.text(
        pos2(x_m - 4.0, rect.center().y),
        Align2::RIGHT_CENTER,
        fmt(d.mine),
        semibold(12.5),
        lerp_color(color, skin().text, 0.4),
    );
    p.text(
        pos2(x_t - 4.0, rect.center().y),
        Align2::RIGHT_CENTER,
        fmt(d.target),
        FontId::proportional(12.0),
        skin().text_faint,
    );
    // Delta pill: green ahead / at the target, red behind.
    if let Some(delta) = d.delta() {
        let tiny = match d.key {
            k if k.is_resist() => delta.abs() < 0.5,
            _ => d.target.is_some_and(|t| (delta / t.abs().max(1.0)).abs() < 0.005),
        };
        let (text, c) = if tiny {
            ("=".to_owned(), skin().text_faint)
        } else {
            let sign = if delta > 0.0 { "+" } else { "−" };
            let v = match d.key {
                k if k.is_resist() => format!("{}%", num1(delta.abs())),
                StatKey::Dps => compact(delta.abs()),
                _ => group_int(delta.abs(), lang),
            };
            // Over the resistance cap, being behind the target does not matter.
            let capped = d.key.is_resist()
                && d.key != StatKey::ChaosRes
                && d.mine.is_some_and(|m| m >= valtrix_build::compare::RES_CAP);
            let c = if delta > 0.0 || capped { OK } else { DANGER };
            (format!("{sign}{v}"), c)
        };
        let g = p.layout_no_wrap(text, semibold(11.0), c);
        let pill = Rect::from_min_size(
            pos2(x_d - g.size().x - 14.0, rect.center().y - 9.0),
            vec2(g.size().x + 12.0, 18.0),
        );
        p.rect_filled(pill, CornerRadius::same(9), c.gamma_multiply(0.12));
        p.galley(pill.center() - g.size() / 2.0, g, c);
    }
    // How far toward the target, only where it is not reached yet.
    if let Some(prog) = d.progress().filter(|v| *v < 0.995) {
        let base = Rect::from_min_max(
            pos2(rect.left() + 11.0, rect.bottom() - 2.5),
            pos2(x_m - 4.0, rect.bottom() - 0.5),
        );
        p.rect_filled(base, CornerRadius::same(1), skin().bg4);
        let mut fill = base;
        fill.set_width(base.width() * prog as f32);
        p.rect_filled(fill, CornerRadius::same(1), color.gamma_multiply(0.8));
    }
    if d.key == StatKey::Dps {
        let (a, b) = (
            valtrix_build::compare::main_skill_name(mine).unwrap_or("—"),
            valtrix_build::compare::main_skill_name(target).unwrap_or("—"),
        );
        if a != b {
            resp.on_hover_text(format!("{a} / {b}"));
        }
    }
}

// ---------------------------------------------------------------------------
// Skills
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn skills_section(
    ui: &mut Ui,
    t: &Tr,
    s: &Bt,
    lang: Language,
    icons: &Icons,
    cmp: &Comparison,
    a: &Character,
    b: &Character,
    words: &Words,
) {
    let to_add: usize = cmp
        .skills
        .iter()
        .filter(|k| k.mine.is_some())
        .map(|k| k.missing().count())
        .sum();
    section_title(ui, s.cmp_skills_title, Some(fmt1(s.supports_to_add_fmt, to_add)));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        for (label, color) in [
            (s.lg_both, skin().text_dim),
            (s.lg_add, take_color()),
            (words.lg_extra, refund_color()),
        ] {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(2), color);
                ui.label(RichText::new(label).size(12.0).color(skin().text_faint));
            });
        }
        ui.label(RichText::new(s.cmp_dmg_hint).size(12.0).color(skin().text_faint))
            .on_hover_text(s.el_hint);
    });
    ui.add_space(8.0);
    // Weapon set badges once either build uses its second set.
    let uses_sets = |ch: &Character| {
        ch.equipment.iter().any(|i| i.slot == "Weapon2" || i.slot == "Offhand2")
            || ch.skills.iter().any(|g| !g.weapon_sets.all_of(2))
    };
    let sets = uses_sets(a) || uses_sets(b);
    let gap = 12.0;
    let cols = if ui.available_width() > 760.0 { 2 } else { 1 };
    let w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
    let ctx = SkillCtx {
        a,
        b,
        words,
        sets,
        lang,
    };
    // Rows of `cols` cards in order, the cards of a row equally tall.
    ui.spacing_mut().item_spacing.y = gap;
    for (r, row) in cmp.skills.chunks(cols).enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (slot, k) in row.iter().enumerate() {
                let pair = (row.len() > 1).then(|| Pair::new(&format!("cmp-skill-row-{r}"), slot));
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.push_id(("cmp-skill", r * cols + slot), |ui| {
                        skill_card(ui, t, s, icons, k, &ctx, pair)
                    });
                });
            }
        });
    }
}

/// What every skill card of a comparison needs.
struct SkillCtx<'a> {
    a: &'a Character,
    b: &'a Character,
    words: &'a Words,
    /// Show weapon set badges.
    sets: bool,
    lang: Language,
}

fn skill_card(ui: &mut Ui, t: &Tr, s: &Bt, icons: &Icons, k: &SkillDiff, cx: &SkillCtx<'_>, pair: Option<Pair>) {
    let (take, refund) = (take_color(), refund_color());
    let ga = k.mine.and_then(|i| cx.a.skills.get(i));
    let gb = k.target.and_then(|i| cx.b.skills.get(i));
    let border = if k.target.is_none() {
        refund.gamma_multiply(0.35)
    } else if k.mine.is_none() {
        take.gamma_multiply(0.5)
    } else if k.main {
        accent().gamma_multiply(0.5)
    } else {
        skin().border_soft
    };
    Frame::new()
        .fill(skin().bg2)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(R_LG))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let card_top = ui.cursor().top();
            ui.spacing_mut().item_spacing.y = 6.0;
            let head = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let gem = k.active.target.as_ref().or(k.active.mine.as_ref());
                let info = gem.and_then(|g| gems().find(&g.gem_id, &g.skill_id, &g.name));
                let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                if let Some(g) = gem {
                    gems::gem_picture(ui, r, icons, g, info, k.main);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(sb(gt::gem(&k.name), 14.5).color(if k.target.is_none() {
                            skin().text_dim
                        } else {
                            skin().text
                        }));
                        if k.main {
                            chip(ui, s.main_skill, accent_hi(), accent().gamma_multiply(0.18));
                        }
                        if k.mine.is_none() {
                            chip(ui, cx.words.not_in_a, take, take.gamma_multiply(0.14));
                        } else if k.target.is_none() {
                            chip(ui, cx.words.only_a, refund, refund.gamma_multiply(0.12));
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        level_quality(ui, t, &k.active);
                    });
                });
                gem.map(|g| (g.clone(), info))
            });
            if let Some((g, info)) = head.inner {
                gems::gem_tooltip(ui, s, icons, &g, info, &head.response);
            }
            if cx.sets {
                // Badge pinned to the card's top-right corner: B's sets, or A › B when
                // they differ.
                let (r, full) = (head.response.rect, ui.max_rect());
                let mut top = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_min_max(
                            pos2(full.left(), r.top()),
                            pos2(full.right(), r.top() + 20.0),
                        ))
                        .layout(Layout::right_to_left(Align::Min)),
                );
                top.spacing_mut().item_spacing.x = 4.0;
                set_badges(&mut top, s, k, cx.words);
            }
            ui.add_space(8.0);
            damage_rows(ui, s, cx, ga, gb);
            if !k.supports.is_empty() {
                ui.add_space(8.0);
                let gap = 6.0;
                let cols = if ui.available_width() >= 300.0 { 2 } else { 1 };
                let w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
                // What to add first, then what both have, then what the target lacks.
                let mut order: Vec<&GemDiff> = k.supports.iter().collect();
                order.sort_by_key(|g| match g.state {
                    GemState::Missing => 0,
                    GemState::Shared => 1,
                    GemState::Extra => 2,
                });
                ui.spacing_mut().item_spacing.y = gap;
                for (r, row) in order.chunks(cols).enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (c, g) in row.iter().enumerate() {
                            gem_chip(ui, t, s, icons, g, r * cols + c, w);
                        }
                    });
                }
            }
            pad_to_pair(ui, pair, card_top);
        });
}

/// The skill's weapon sets: B's (or A's for a skill only A has); "A › B" in the warning
/// colour when the two builds use it on different sets. Drawn right to left.
fn set_badges(ui: &mut Ui, s: &Bt, k: &SkillDiff, words: &Words) {
    match (k.sets_mine, k.sets_target) {
        (Some(m), Some(tg)) if k.sets_differ() => {
            let r1 = gems::sets_badge_tinted(ui, s, tg, None, accent2());
            ui.label(RichText::new("›").size(12.0).color(WARN));
            let r2 = gems::sets_badge_tinted(ui, s, m, None, WARN);
            let tip = fmt2(s.ws_diff_fmt, gems::sets_text(m), gems::sets_text(tg));
            let _ = words;
            r1.union(r2).on_hover_text(tip);
        }
        (_, Some(v)) | (Some(v), None) => {
            gems::sets_badge(ui, s, v, None);
        }
        (None, None) => {}
    }
}

/// Damage of both builds' versions of the skill: total, Path of Building's split, and
/// the damage types (from tags / ailments / build mods; no per-element numbers exist).
fn damage_rows(ui: &mut Ui, s: &Bt, cx: &SkillCtx<'_>, ga: Option<&SkillGroup>, gb: Option<&SkillGroup>) {
    let rows = [("A", cx.a, ga), ("B", cx.b, gb)];
    let any = rows
        .iter()
        .any(|(_, ch, g)| g.is_some_and(|g| gems::total_dps(g).is_some() || !skill_elements(ch, g).is_empty()));
    if !any {
        return;
    }
    let ta = ga.and_then(gems::total_dps);
    let tb = gb.and_then(gems::total_dps);
    Frame::new()
        .fill(skin().bg1)
        .corner_radius(CornerRadius::same(R_MD))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            for (mark, ch, g) in rows {
                let Some(g) = g else {
                    continue;
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    super::library::pair_mark(ui.painter(), r.center(), mark);
                    let total = gems::total_dps(g);
                    let tint = if mark == "A" {
                        accent_hi()
                    } else {
                        lerp_color(accent2(), skin().text, 0.3)
                    };
                    let total_r = ui.add_sized(
                        vec2(58.0, 18.0),
                        egui::Label::new(
                            sb(total.map_or_else(|| "—".to_owned(), compact), 13.0).color(if total.is_some() {
                                tint
                            } else {
                                skin().text_faint
                            }),
                        ),
                    );
                    if let Some(v) = total {
                        total_r.on_hover_text(format!("{} DPS", group_int(v, cx.lang)));
                    }
                    // A against B: how far behind / ahead.
                    if mark == "A"
                        && let (Some(x), Some(y)) = (ta, tb)
                        && y > 0.0
                    {
                        let k = x / y;
                        let c = if k >= 0.995 { OK } else { DANGER };
                        let text = format!("{}%", (k * 100.0).round() as i64);
                        pill(
                            ui,
                            &text,
                            semibold(11.0),
                            c,
                            c.gamma_multiply(0.12),
                            Color32::TRANSPARENT,
                            vec2(6.0, 1.5),
                        )
                        .on_hover_text(cx.words.col_b);
                    }
                    let els = skill_elements(ch, g);
                    // Room for the damage-type chips on the right: their measured width from
                    // the last frame (chip padding and icons vary by language), else an estimate.
                    let chips_id = ui.scope_id().with(("dmg-chips", mark));
                    let measured = ui.ctx().data(|d| d.get_temp::<f32>(chips_id));
                    let estimate: f32 = els
                        .iter()
                        .map(|e| {
                            ui.painter()
                                .layout_no_wrap(
                                    gems::element_name(s, e.element).to_owned(),
                                    semibold(11.0),
                                    skin().text,
                                )
                                .size()
                                .x
                                + 34.0
                        })
                        .sum();
                    let chips_w = measured.unwrap_or(0.0).max(estimate);
                    if let Some((parts, _, note)) = gems::damage_parts(s, g)
                        && parts.len() > 1
                    {
                        let text = parts
                            .iter()
                            .map(|p| format!("{} {}", p.label, compact(p.value)))
                            .collect::<Vec<_>>()
                            .join("  ·  ");
                        let w = (ui.available_width() - chips_w - 14.0).max(20.0);
                        let g = truncated(ui, &text, FontId::proportional(11.0), skin().text_faint, w);
                        ui.label(egui::WidgetText::Galley(g))
                            .on_hover_text(format!("{text}\n{note}"));
                    }
                    if !els.is_empty() {
                        let chips = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let mut left = f32::INFINITY;
                            let right = ui.max_rect().right();
                            for tag in els.iter().rev() {
                                left = left.min(gems::element_chip(ui, s, *tag).rect.left());
                            }
                            right - left
                        });
                        let w = chips.inner;
                        if w.is_finite() && measured.is_none_or(|m| (m - w).abs() > 0.5) {
                            ui.ctx().data_mut(|d| d.insert_temp(chips_id, w));
                            ui.ctx().request_repaint();
                        }
                    }
                });
                // The two totals on one scale.
                if let (Some(x), Some(y)) = (ta, tb)
                    && x.max(y) > 0.0
                {
                    let (v, tint) = if mark == "A" { (x, accent()) } else { (y, accent2()) };
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r, CornerRadius::same(2), skin().bg3);
                    let mut fill = r;
                    fill.set_width((r.width() * (v / x.max(y)) as f32).max(4.0));
                    p.rect_filled(fill, CornerRadius::same(2), tint.gamma_multiply(0.85));
                }
            }
        });
}

/// `lvl 20 → 21 · 0% → 20%` for the active gem (only the parts that differ are
/// highlighted).
fn level_quality(ui: &mut Ui, t: &Tr, g: &GemDiff) {
    let lvl = |v: Option<u32>| v.map_or_else(|| "—".to_owned(), |l| fmt1(t.build_gem_level_fmt, l));
    let (m, tg) = (g.mine.as_ref(), g.target.as_ref());
    match (m, tg) {
        (Some(m), Some(tg)) => {
            if let Some((a, b)) = g.level_behind() {
                ui.label(
                    RichText::new(format!("{} › {}", lvl(Some(a)), b))
                        .size(12.0)
                        .color(WARN),
                );
            } else {
                ui.label(RichText::new(lvl(m.level)).size(12.0).color(skin().text_faint));
            }
            if let Some((a, b)) = g.quality_behind() {
                ui.label(RichText::new(format!("{a}% › {b}%")).size(12.0).color(WARN));
            } else if let Some(q) = m.quality.or(tg.quality) {
                ui.label(RichText::new(format!("{q}%")).size(12.0).color(skin().text_faint));
            }
        }
        (None, Some(tg)) => {
            ui.label(RichText::new(lvl(tg.level)).size(12.0).color(skin().text_faint));
        }
        (Some(m), None) => {
            ui.label(RichText::new(lvl(m.level)).size(12.0).color(skin().text_faint));
        }
        (None, None) => {}
    }
}

/// A support gem chip coloured by its state (in both / to add / not in target).
fn gem_chip(ui: &mut Ui, t: &Tr, s: &Bt, icons: &Icons, g: &GemDiff, i: usize, width: f32) {
    let gem = g.target.as_ref().or(g.mine.as_ref());
    let Some(gem) = gem else {
        return;
    };
    let info = gems().find(&gem.gem_id, &gem.skill_id, &gem.name);
    let (fg, fill, border, prefix) = match g.state {
        GemState::Shared => (skin().text, skin().bg1, skin().border_soft, ""),
        GemState::Missing => {
            let c = take_color();
            (
                lerp_color(c, skin().text, 0.35),
                c.gamma_multiply(0.10),
                c.gamma_multiply(0.55),
                "+ ",
            )
        }
        GemState::Extra => (
            skin().text_faint,
            Color32::TRANSPARENT,
            refund_color().gamma_multiply(0.35),
            "",
        ),
    };
    let behind = g.level_behind();
    let lvl = match behind {
        Some((a, b)) => format!("{a} › {b}"),
        None => gem.level.map(|l| fmt1(t.build_gem_level_fmt, l)).unwrap_or_default(),
    };
    let name = format!("{prefix}{}", gt::gem(&gem.name));
    let lg = ui.painter().layout_no_wrap(
        lvl,
        FontId::proportional(11.0),
        if behind.is_some() { WARN } else { skin().text_faint },
    );
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    let resp = ui
        .interact(rect, ui.make_persistent_id(("cmp-gem", i)), Sense::hover())
        .union(resp);
    if ui.is_rect_visible(rect) {
        let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        let p = ui.painter();
        p.rect(
            rect,
            CornerRadius::same(R_SM),
            lerp_color(fill, skin().bg3, h * 0.6),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let ir = Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), vec2(18.0, 18.0));
        gems::gem_picture(ui, ir, icons, gem, info, false);
        let x = ir.right() + 6.0;
        let name_w = (rect.right() - 9.0 - lg.size().x - 6.0 - x).max(30.0);
        let ng = truncated(ui, &name, semibold(12.0), fg, name_w);
        let p = ui.painter();
        let ny = rect.center().y - ng.size().y / 2.0;
        let nw = ng.size().x;
        p.galley(pos2(x, ny), ng, fg);
        if g.state == GemState::Extra {
            // Struck through: the target does without it.
            p.line_segment(
                [pos2(x, rect.center().y + 0.5), pos2(x + nw, rect.center().y + 0.5)],
                Stroke::new(1.0, refund_color().gamma_multiply(0.7)),
            );
        }
        let lc = if behind.is_some() { WARN } else { skin().text_faint };
        p.galley(
            pos2(rect.right() - 9.0 - lg.size().x, rect.center().y - lg.size().y / 2.0),
            lg,
            lc,
        );
    }
    gems::gem_tooltip(ui, s, icons, gem, info, &resp);
}

// ---------------------------------------------------------------------------
// Gear
// ---------------------------------------------------------------------------

/// Missing mods listed per slot before "+ N more" (the "To do" view).
const MISSING_SHOWN: usize = 6;

/// How a target mod stands on the user's item.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ModMark {
    /// The user's item does not have it.
    Missing,
    /// It has it with a lower roll.
    Raise,
    /// It has it.
    Have,
}

impl ModMark {
    fn color(self) -> Color32 {
        match self {
            Self::Missing => skin().text_faint,
            Self::Raise => WARN,
            Self::Have => OK,
        }
    }
}

/// The mark's dot: hollow for a missing mod, filled otherwise.
fn mark_dot(p: &egui::Painter, c: egui::Pos2, mark: ModMark) {
    match mark {
        ModMark::Missing => {
            p.circle_stroke(c, 3.4, Stroke::new(1.4, mark.color()));
        }
        _ => {
            p.circle_filled(c, 3.8, mark.color());
        }
    }
}

/// A line with one number (`26% increased Attack Speed`, `+32% to Fire Resistance`) as
/// the number with its sign and `%`, and the rest: `("26%", "increased Attack Speed")`.
/// `None` for a line without a number or with several.
fn split_value(text: &str) -> Option<(String, String)> {
    let bytes = text.as_bytes();
    let start = bytes.iter().position(u8::is_ascii_digit)?;
    let mut end = start;
    while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.') {
        end += 1;
    }
    if bytes[end..].iter().any(u8::is_ascii_digit) {
        return None;
    }
    let mut from = start;
    if from > 0 && matches!(bytes[from - 1], b'+' | b'-') {
        from -= 1;
    }
    let mut to = end;
    if bytes.get(to) == Some(&b'%') {
        to += 1;
    }
    let rest = format!("{} {}", text[..from].trim(), text[to..].trim());
    let rest = rest.trim();
    (!rest.is_empty()).then(|| (text[from..to].to_owned(), rest.to_owned()))
}

#[allow(clippy::too_many_arguments)]
fn gear_section(
    ui: &mut Ui,
    t: &Tr,
    s: &Bt,
    icons: &Icons,
    cmp: &Comparison,
    key_mods: &[HashSet<String>],
    trade: &trade::TradeCtx,
    words: &Words,
    everything: &mut bool,
) {
    // Title, how close the gear is, and what is listed.
    ui.horizontal(|ui| {
        caption(ui, s.cmp_gear_title);
        ui.add_space(8.0);
        let (bar, _) = ui.allocate_exact_size(vec2(120.0, 14.0), Sense::hover());
        let track = Rect::from_center_size(bar.center(), vec2(120.0, 5.0));
        let p = ui.painter();
        p.rect_filled(track, CornerRadius::same(3), skin().bg3);
        let mut fill = track;
        fill.set_width(track.width() * cmp.scores.gear.clamp(0.0, 1.0));
        p.rect_filled(fill, CornerRadius::same(3), accent());
        let pct = (cmp.scores.gear * 100.0).round() as i32;
        ui.label(
            RichText::new(fmt1(s.gear_of_target_fmt, pct))
                .size(12.0)
                .color(skin().text_dim),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            segmented(ui, everything, &[(false, s.gear_todo), (true, s.gear_everything)]);
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        for (mark, label) in [
            (ModMark::Missing, s.lg_mod_missing),
            (ModMark::Raise, s.lg_mod_raise),
            (ModMark::Have, s.lg_mod_have),
        ] {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (r, _) = ui.allocate_exact_size(vec2(9.0, 14.0), Sense::hover());
                mark_dot(ui.painter(), r.center(), mark);
                ui.label(RichText::new(label).size(12.0).color(skin().text_faint));
            });
        }
    });
    ui.add_space(8.0);
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut first = true;
        let divider = |ui: &mut Ui| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 13.0), Sense::hover());
            ui.painter().line_segment(
                [pos2(r.left(), r.center().y), pos2(r.right(), r.center().y)],
                Stroke::new(1.0, skin().border_soft.gamma_multiply(0.7)),
            );
        };
        // The same unique on both sides: one line at the end instead of a row each.
        let mut same: Vec<&SlotDiff> = Vec::new();
        for (i, g) in cmp.gear.iter().enumerate() {
            // A swap weapon only the user carries is not worth a row.
            if g.target.is_none() && matches!(g.slot.as_str(), "Weapon2" | "Offhand2") {
                continue;
            }
            if g.same_unique {
                same.push(g);
                continue;
            }
            if !first {
                divider(ui);
            }
            first = false;
            let empty = HashSet::new();
            ui.push_id(("cmp-slot", i), |ui| {
                let keys = key_mods.get(i).unwrap_or(&empty);
                slot_row(ui, t, s, icons, g, keys, trade, words, *everything);
            });
        }
        if !same.is_empty() {
            if !first {
                divider(ui);
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 2.0);
                let (r, _) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
                let c = r.center();
                ui.painter().line(
                    vec![c + vec2(-4.5, 0.0), c + vec2(-1.5, 3.5), c + vec2(4.5, -3.5)],
                    Stroke::new(1.8, OK),
                );
                ui.label(
                    RichText::new(format!("{}:", s.same_unique))
                        .size(12.5)
                        .color(skin().text_faint),
                );
                for (n, g) in same.iter().enumerate() {
                    if let Some(item) = &g.target {
                        let name = crate::game_text::item_line(item.title());
                        let resp = ui.label(sb(name, 12.5).color(gear::rarity(item.rarity)));
                        gear::item_tooltip(ui, t, s, icons, item, &resp, None);
                        let mut slot = format!("({})", gear::slot_label(s, &g.slot));
                        if n + 1 < same.len() {
                            slot.push_str("  ·");
                        }
                        ui.label(RichText::new(slot).size(12.0).color(skin().text_faint));
                    }
                }
            });
            ui.add_space(2.0);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn slot_row(
    ui: &mut Ui,
    t: &Tr,
    s: &Bt,
    icons: &Icons,
    g: &SlotDiff,
    key_mods: &HashSet<String>,
    trade: &trade::TradeCtx,
    words: &Words,
    everything: bool,
) {
    let w = ui.available_width();
    let label_w = 118.0;
    let arrow_w = 28.0;
    let find_g = ui
        .painter()
        .layout_no_wrap(s.find_on_trade.to_owned(), FontId::proportional(12.0), skin().text_dim);
    // The button goes when the row is too narrow for it.
    let find_w = if g.target.is_some() && w > 620.0 {
        find_g.size().x + 36.0
    } else {
        0.0
    };
    let tile_w = ((w - label_w - arrow_w - find_w) / 2.0).floor();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        // Slot and how close the user's item is.
        let (r, _) = ui.allocate_exact_size(vec2(label_w, TILE_H), Sense::hover());
        let p = ui.painter();
        p.text(
            pos2(r.left(), r.center().y - 9.0),
            Align2::LEFT_CENTER,
            gear::slot_label(s, &g.slot),
            semibold(12.5),
            skin().text,
        );
        if g.target.is_some() {
            let c = score_color(g.score);
            let track = Rect::from_min_size(pos2(r.left(), r.center().y + 8.0), vec2(54.0, 4.0));
            p.rect_filled(track, CornerRadius::same(2), skin().bg3);
            let mut fill = track;
            fill.set_width(track.width() * g.score.clamp(0.0, 1.0));
            p.rect_filled(fill, CornerRadius::same(2), c);
            p.text(
                pos2(track.right() + 7.0, track.center().y),
                Align2::LEFT_CENTER,
                format!("{}%", (g.score * 100.0).round() as i32),
                semibold(11.0),
                lerp_color(c, skin().text_faint, 0.35),
            );
        }
        item_tile(ui, t, s, icons, g.mine.as_ref(), tile_w, None, &g.slot);
        let (ar, _) = ui.allocate_exact_size(vec2(arrow_w, TILE_H), Sense::hover());
        card_icon(
            ui.painter(),
            Rect::from_center_size(ar.center(), vec2(12.0, 12.0)),
            CardIcon::Arrow,
            skin().text_faint,
        );
        item_tile(ui, t, s, icons, g.target.as_ref(), tile_w, Some(trade), &g.slot);
        if find_w > 0.0
            && let Some(item) = &g.target
        {
            let (cell, _) = ui.allocate_exact_size(vec2(find_w, TILE_H), Sense::hover());
            let br = Rect::from_center_size(cell.center() + vec2(3.0, 0.0), vec2(find_w - 6.0, 26.0));
            let resp = ui.interact(br, ui.make_persistent_id("find-on-trade"), Sense::click());
            let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
            let p = ui.painter();
            p.rect(
                br,
                CornerRadius::same(R_SM),
                lerp_color(skin().bg2, skin().bg3, h),
                Stroke::new(1.0, lerp_color(skin().border, accent().gamma_multiply(0.7), h)),
                StrokeKind::Inside,
            );
            paint_icon(
                p,
                Rect::from_center_size(pos2(br.left() + 13.0, br.center().y), vec2(10.0, 10.0)),
                Icon::External,
                accent_hi(),
            );
            let color = lerp_color(skin().text_dim, skin().text, h);
            p.galley(
                pos2(br.left() + 24.0, br.center().y - find_g.size().y / 2.0),
                find_g,
                color,
            );
            if resp.clicked() {
                trade.open(item);
            }
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(s.gear_hint);
        }
    });
    if g.target.is_some() {
        slot_mods(ui, s, g, key_mods, words, label_w + 10.0, everything);
    }
    ui.add_space(2.0);
}

/// The target item's mods against the user's: what is missing (key mods first), what
/// has a lower roll and, in the "Everything" view, what is there already.
fn slot_mods(
    ui: &mut Ui,
    s: &Bt,
    g: &SlotDiff,
    key_mods: &HashSet<String>,
    words: &Words,
    indent: f32,
    everything: bool,
) {
    if g.missing.is_empty() && g.lower.is_empty() && g.have.is_empty() {
        return;
    }
    let mut missing: Vec<_> = g.missing.iter().collect();
    missing.sort_by_key(|m| !key_mods.contains(&m.template));
    let shown = if everything {
        missing.len()
    } else {
        missing.len().min(MISSING_SHOWN)
    };
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        // Narrow: the list takes the whole width.
        let indent = if ui.available_width() > 560.0 { indent } else { 0.0 };
        ui.add_space(indent);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let gap = 22.0;
            let cols = if ui.available_width() > 520.0 { 2 } else { 1 };
            let col_w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
            let group = |ui: &mut Ui, title: String| {
                ui.add_space(5.0);
                ui.label(sb(title.to_uppercase(), 10.5).color(skin().text_faint));
                ui.add_space(1.0);
            };
            let grid = |ui: &mut Ui, mark: ModMark, mods: &[&valtrix_build::compare::ModDiff]| {
                for (n, pair) in mods.chunks(cols).enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (k, m) in pair.iter().enumerate() {
                            ui.push_id((mark as u8, n, k), |ui| {
                                mod_line(ui, s, words, m, mark, key_mods.contains(&m.template), col_w);
                            });
                        }
                    });
                }
            };
            let note = |ui: &mut Ui, text: String| {
                ui.add_space(2.0);
                ui.label(RichText::new(text).size(11.5).color(skin().text_faint));
            };
            if !missing.is_empty() {
                group(ui, fmt1(s.gear_grp_missing_fmt, missing.len()));
                grid(ui, ModMark::Missing, &missing[..shown]);
                if shown < missing.len() {
                    note(ui, fmt1(s.gear_more_missing_fmt, missing.len() - shown));
                }
            }
            if !g.lower.is_empty() {
                group(ui, fmt1(s.gear_grp_raise_fmt, g.lower.len()));
                grid(ui, ModMark::Raise, &g.lower.iter().collect::<Vec<_>>());
            }
            if !g.have.is_empty() {
                if everything {
                    group(ui, fmt1(s.gear_grp_have_fmt, g.have.len()));
                    grid(ui, ModMark::Have, &g.have.iter().collect::<Vec<_>>());
                } else {
                    note(ui, fmt1(s.gear_more_have_fmt, g.have.len()));
                }
            }
        });
    });
}

/// One mod of the list: its mark, the text and, for a lower roll, the user's value and
/// the target's.
fn mod_line(ui: &mut Ui, s: &Bt, words: &Words, m: &valtrix_build::compare::ModDiff, mark: ModMark, key: bool, w: f32) {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 21.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    mark_dot(ui.painter(), pos2(rect.left() + 5.0, rect.center().y), mark);
    // A lower roll with one number: "increased Attack Speed   12% → 26%".
    let values = (mark == ModMark::Raise)
        .then(|| {
            let (target, label) = split_value(&m.text)?;
            let (mine, mine_label) = split_value(m.mine_text.as_deref()?)?;
            (mine_label == label).then_some((label, mine, target))
        })
        .flatten();
    let (text, font, color) = match mark {
        ModMark::Missing if key => (m.text.clone(), semibold(12.5), skin().text),
        ModMark::Missing => (m.text.clone(), FontId::proportional(12.5), skin().text_dim),
        ModMark::Raise => (
            values.as_ref().map_or_else(|| m.text.clone(), |v| v.0.clone()),
            FontId::proportional(12.5),
            skin().text,
        ),
        ModMark::Have => (m.text.clone(), FontId::proportional(12.5), skin().text_faint),
    };
    let x = rect.left() + 16.0;
    let mut right = rect.right();
    if let Some((_, mine, target)) = &values {
        let p = ui.painter();
        let tg = p.layout_no_wrap(target.clone(), semibold(12.0), WARN);
        let mg = p.layout_no_wrap(format!("{mine} → "), FontId::proportional(12.0), skin().text_faint);
        right -= tg.size().x;
        p.galley(pos2(right, rect.center().y - tg.size().y / 2.0), tg, WARN);
        right -= mg.size().x;
        p.galley(pos2(right, rect.center().y - mg.size().y / 2.0), mg, skin().text_faint);
        right -= 10.0;
    }
    let room = (right - x).max(40.0);
    let full = ui.painter().layout_no_wrap(text.clone(), font.clone(), color);
    let cut = full.size().x > room;
    let galley = if cut {
        truncated(ui, &text, font, color, room)
    } else {
        full
    };
    ui.painter()
        .galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, color);
    let mut tip = Vec::new();
    if cut || values.is_some() {
        tip.push(m.text.clone());
    }
    if mark == ModMark::Raise
        && let Some(mine) = &m.mine_text
    {
        tip.push(format!("{}: {}", s.lower_rolls, fmt1(words.a_fmt, mine)));
    }
    if key && mark == ModMark::Missing {
        tip.push(s.key_mod.to_owned());
    }
    if !tip.is_empty() {
        resp.on_hover_text(tip.join("\n"));
    }
}

/// An item as a compact tile: picture, name in its rarity colour, base. Hover shows
/// the game-style tooltip; with `trade` a click opens the "Find similar" popup.
#[allow(clippy::too_many_arguments)]
fn item_tile(
    ui: &mut Ui,
    t: &Tr,
    s: &Bt,
    icons: &Icons,
    item: Option<&Item>,
    w: f32,
    trade: Option<&trade::TradeCtx>,
    slot: &str,
) {
    let sense = if trade.is_some() && item.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, TILE_H), sense);
    let Some(item) = item else {
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            let pic = Rect::from_min_size(
                pos2(rect.left() + 6.0, rect.top() + 5.0),
                vec2(TILE_H - 10.0, TILE_H - 10.0),
            );
            doll::silhouette(p, pic.shrink(4.0), slot, skin().text_faint.gamma_multiply(0.35), false);
            p.text(
                pos2(pic.right() + 10.0, rect.center().y),
                Align2::LEFT_CENTER,
                s.empty_slot,
                FontId::proportional(12.0),
                skin().text_faint,
            );
        }
        return;
    };
    if ui.is_rect_visible(rect) {
        let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        let color = gear::rarity(item.rarity);
        let p = ui.painter();
        if h > 0.0 {
            p.rect_filled(rect, CornerRadius::same(R_MD), skin().bg3.gamma_multiply(h * 0.7));
            if trade.is_some() && !flat() {
                glow(p, rect.shrink(6.0), R_MD, color, 0.25 * h);
            }
        }
        let pic = Rect::from_min_size(
            pos2(rect.left() + 6.0, rect.top() + 5.0),
            vec2(TILE_H - 10.0, TILE_H - 10.0),
        );
        item_pic(ui, pic, icons, item);
        let x = pic.right() + 10.0;
        let tw = (rect.right() - 6.0 - x).max(40.0);
        let g1 = truncated(
            ui,
            &crate::game_text::item_line(item.title()),
            semibold(12.5),
            color,
            tw,
        );
        let base = item.subtitle().unwrap_or(&item.type_line);
        let g2 = (base != item.title()).then(|| {
            let base = crate::game_text::item_line(base);
            truncated(ui, &base, FontId::proportional(11.0), skin().text_faint, tw)
        });
        let total = g1.size().y + g2.as_ref().map_or(0.0, |g| g.size().y);
        let y = rect.center().y - total / 2.0;
        let h1 = g1.size().y;
        let p = ui.painter();
        p.galley(pos2(x, y), g1, color);
        if let Some(g2) = g2 {
            p.galley(pos2(x, y + h1), g2, skin().text_faint);
        }
    }
    match trade {
        Some(tc) => {
            if resp.clicked() {
                tc.open(item);
            }
            gear::item_tooltip(ui, t, s, icons, item, &resp, Some(&tc.league_name));
            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        None => gear::item_tooltip(ui, t, s, icons, item, &resp, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_number_lines_split() {
        let v = |t: &str| split_value(t);
        assert_eq!(
            v("26% increased Attack Speed"),
            Some(("26%".into(), "increased Attack Speed".into()))
        );
        assert_eq!(
            v("+32% to Fire Resistance"),
            Some(("+32%".into(), "to Fire Resistance".into()))
        );
        assert_eq!(
            v("+122 to maximum Life"),
            Some(("+122".into(), "to maximum Life".into()))
        );
        assert_eq!(v("Adds 5 to 10 Fire Damage"), None);
        assert_eq!(v("Charms cannot be Used"), None);
    }
}
