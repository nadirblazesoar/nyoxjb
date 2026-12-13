// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Passive tree: the whole tree from the bundled Path of Building data with the
//! allocated path lit in the accent colour (zoom with the wheel, drag to move,
//! double-click to fit), the ascendancy in an inset, names and stats on hover, the
//! attributes picked on attribute passives, and the allocated keystones / notables.
//!
//! Nodes large enough on screen use the game's node art (Path of Building's sprite
//! sheets in the bundled icon pack); smaller ones, or all when the art is missing,
//! are styled shapes (notable = ringed, keystone = octagon, attribute passives in the
//! chosen attribute's colour).

use std::collections::{HashMap, HashSet};

use egui::{
    Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2,
    vec2,
};
use valtrix_build::data::{Node, NodeKind, PassiveTree, SpriteRect, passive_tree};
use valtrix_build::{Attribute, Character};

use super::strings::Bt;
use super::*;
use crate::game_text as gt;
use crate::icons::{IconKey, Icons, Sheet};

/// Allocated attribute passives by chosen attribute, plus those without a choice.
#[derive(Default)]
struct AttrTotals {
    str: u32,
    dex: u32,
    int: u32,
    unassigned: u32,
}

fn attr_totals(tree: &PassiveTree, alloc: &[u32], choice: &HashMap<u32, Attribute>) -> AttrTotals {
    let mut t = AttrTotals::default();
    for id in alloc {
        let Some(n) = tree.node(*id).filter(|n| n.kind == NodeKind::Attribute) else {
            continue;
        };
        let amount = u32::from(n.attribute_amount.max(1));
        match choice.get(id) {
            Some(Attribute::Strength) => t.str += amount,
            Some(Attribute::Dexterity) => t.dex += amount,
            Some(Attribute::Intelligence) => t.int += amount,
            None => t.unassigned += amount,
        }
    }
    t
}

fn attr_color(a: Attribute) -> Color32 {
    match a {
        Attribute::Strength => STR,
        Attribute::Dexterity => DEX,
        Attribute::Intelligence => INT,
    }
}

/// Path of Building's tree art, when its sheets are in the icon folder.
struct Art<'a> {
    icons: egui::TextureId,
    frames: egui::TextureId,
    tree: &'a PassiveTree,
}

impl Art<'_> {
    fn icon_uv(&self, i: u16) -> Option<Rect> {
        let sheet = &self.tree.sprites.icons;
        sheet.rects.get(i as usize).map(|r| uv(r, sheet.size))
    }

    fn frame_uv(&self, name: &str) -> Option<Rect> {
        let sheet = &self.tree.sprites.frames;
        sheet.named.get(name).map(|r| uv(r, sheet.size))
    }
}

fn uv(r: &SpriteRect, size: [u32; 2]) -> Rect {
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    Rect::from_min_max(
        pos2(r[0] as f32 / w, r[1] as f32 / h),
        pos2((r[0] + r[2]) as f32 / w, (r[1] + r[3]) as f32 / h),
    )
}

/// What the Passives tab draws over the tree.
#[derive(Default)]
pub(super) struct TreeOverlay {
    /// Unallocated node → heat (0..1): how much it adds.
    pub(super) heat: HashMap<u32, f32>,
    pub(super) heat_color: Color32,
    /// Node → a line for its tooltip ("+4.2% damage · +1.0% EHP").
    pub(super) notes: HashMap<u32, String>,
    /// A path to show as planned (dashed, in the "take" colour).
    pub(super) plan: Option<HashSet<u32>>,
    /// "What if": every allocated passive after the changes (taken and refunded ones
    /// are drawn in their colours).
    pub(super) what_if: Option<HashSet<u32>>,
}

/// View state of the tree canvas.
#[derive(Default)]
pub(super) struct TreeView {
    /// Screen pixels per tree unit (0 = not fitted yet).
    zoom: f32,
    /// Tree point at the canvas centre.
    center: Vec2,
    /// Build the view was fitted for (refit when another build is shown).
    fitted_for: Option<(usize, u32)>,
    fit_request: bool,
    /// Developer screenshots: zoom factor applied after fitting.
    pub(super) dev_zoom: f32,
    /// The passive clicked this frame.
    pub(super) clicked: Option<u32>,
}

/// "3 skill groups · 13 items · 22 notable passives".
pub(super) fn summary_line(s: &Bt, ch: &Character) -> String {
    let mut parts = Vec::new();
    if !ch.skills.is_empty() {
        parts.push(count(s.n_skill_group_one, s.n_skill_groups_fmt, ch.skills.len()));
    }
    let items = ch.equipment.len() + ch.flasks.len() + ch.jewels.len();
    if items > 0 {
        parts.push(count(s.n_item_one, s.n_items_fmt, items));
    }
    match &ch.tree {
        Some(spec) if !spec.nodes.is_empty() => {
            let sum = passive_tree().summarize(&spec.nodes);
            if sum.unknown < spec.nodes.len() {
                // Ascendancy notables count too.
                let n = sum.notables.len() + sum.ascendancy_notables.len();
                parts.push(count(s.n_notable_one, s.n_notables_fmt, n));
                if !sum.keystones.is_empty() {
                    parts.push(count(s.n_keystone_one, s.n_keystones_fmt, sum.keystones.len()));
                }
            } else {
                parts.push(fmt1(s.n_passives_fmt, spec.nodes.len()));
            }
        }
        _ if ch.passives > 0 => parts.push(fmt1(s.n_passives_fmt, ch.passives)),
        _ => {}
    }
    parts.join("  ·  ")
}

/// `one` for exactly one (English singular), else `many`.
fn count(one: &str, many: &str, n: usize) -> String {
    fmt1(if n == 1 { one } else { many }, n)
}

/// Index + 1 of the build's ascendancy in the tree's ascendancy list (0 = none).
fn ascendancy_index(tree: &PassiveTree, ch: &Character) -> u16 {
    let by_spec = ch.tree.as_ref().and_then(|spec| {
        let class = tree.class(spec.class_id)?;
        let a = class.ascendancies.get(spec.ascendancy_id.checked_sub(1)? as usize)?;
        Some(a.name.clone())
    });
    let name = by_spec.or_else(|| tree.find_ascendancy(&ch.class).map(|(_, a, _)| a.name.clone()));
    name.and_then(|n| tree.ascendancies.iter().position(|a| *a == n))
        .map_or(0, |i| i as u16 + 1)
}

impl TreeView {
    pub(super) fn show(&mut self, ui: &mut Ui, s: &Bt, icons: &Icons, ch: &Character) {
        self.show_with(ui, s, icons, ch, None);
    }

    /// [`Self::show`] with a heat map and a planned path on the tree.
    pub(super) fn show_with(
        &mut self,
        ui: &mut Ui,
        s: &Bt,
        icons: &Icons,
        ch: &Character,
        overlay: Option<&TreeOverlay>,
    ) {
        let tree = passive_tree();
        let Some(spec) = ch.tree.as_ref().filter(|t| !t.nodes.is_empty()) else {
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(s.tree_none).size(12.5).color(skin().text_dim));
            });
            return;
        };
        let alloc: HashSet<u32> = spec.nodes.iter().copied().collect();
        let choice: HashMap<u32, Attribute> = spec.attributes.iter().copied().collect();
        let sets: HashMap<u32, u8> = spec.weapon_sets.iter().copied().collect();
        let set_colors = set_colors();
        let asc = ascendancy_index(tree, ch);
        let sum = tree.summarize(&spec.nodes);
        let attrs = attr_totals(tree, &spec.nodes, &choice);
        let art = match (
            icons.get(ui.ctx(), &IconKey::Sheet(Sheet::TreeIcons)),
            icons.get(ui.ctx(), &IconKey::Sheet(Sheet::TreeFrames)),
        ) {
            (Some(icons), Some(frames)) => Some(Art { icons, frames, tree }),
            _ => None,
        };

        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                caption(ui, s.tree_title);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(fmt2(s.points_fmt, sum.points, sum.ascendancy_points))
                        .size(12.0)
                        .color(skin().text_faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if ghost_button(ui, "+").clicked() {
                        self.zoom *= 1.25;
                    }
                    if ghost_button(ui, "−").clicked() {
                        self.zoom /= 1.25;
                    }
                    if ghost_button(ui, s.fit).clicked() {
                        self.fit_request = true;
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new(s.tree_controls).size(12.0).color(skin().text_faint));
                });
            });
            if attrs.str + attrs.dex + attrs.int + attrs.unassigned > 0 {
                ui.add_space(6.0);
                attributes_line(ui, s, &attrs);
            }
            let in_sets = set_counts(&alloc, &sets);
            if in_sets.iter().any(|n| *n > 0) {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (i, n) in in_sets.into_iter().enumerate().filter(|(_, n)| *n > 0) {
                        let label = format!("{} {}", s.weapon_set, set_numeral(i as u8 + 1));
                        legend_pill(ui, &format!("{label}  {n}"), set_colors[i]);
                    }
                    ui.label(RichText::new(s.tree_sets_hint).size(12.0).color(skin().text_faint));
                });
            }
            ui.add_space(8.0);
            // A planned path: the tree with it, its new nodes drawn as "take".
            let what_if = overlay.and_then(|o| o.what_if.as_ref());
            let planned: Option<HashSet<u32>> = match what_if {
                Some(w) => Some(w.clone()),
                None => overlay
                    .and_then(|o| o.plan.as_ref())
                    .map(|p| alloc.union(p).copied().collect()),
            };
            let view = View {
                tree,
                alloc: &alloc,
                choice: &choice,
                art: art.as_ref(),
                target: planned.as_ref(),
                target_choice: None,
                take: if planned.is_some() { take_color() } else { accent() },
                refund: if what_if.is_some() { refund_color() } else { accent() },
                overlay,
                sets: &sets,
                target_sets: None,
                set_colors,
                set_paths: true,
            };
            self.canvas(ui, s, &view, asc);
            let version = valtrix_build::data::passive_tree().version.clone();
            if (!spec.version.is_empty() && spec.version != version) || sum.unknown > 0 {
                ui.add_space(6.0);
                let mut note = fmt2(
                    s.tree_version_note_fmt,
                    tree_version(&version),
                    if spec.version.is_empty() {
                        "?".to_owned()
                    } else {
                        tree_version(&spec.version)
                    },
                );
                if sum.unknown > 0 {
                    note = format!("{note} {}", fmt1(s.tree_unknown_fmt, sum.unknown));
                }
                ui.label(RichText::new(note).size(12.0).color(WARN));
            }
        });
        ui.add_space(14.0);

        // Allocated keystones, notables and ascendancy.
        let gap = 12.0;
        let wide = ui.available_width() > 760.0;
        let w = if wide {
            (ui.available_width() - gap) / 2.0
        } else {
            ui.available_width()
        };
        let left = |ui: &mut Ui| {
            ui.set_width(w);
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                section_title(ui, s.notables, Some(sum.notables.len().to_string()));
                ui.add_space(8.0);
                node_pills(ui, tree, &sum.notables, accent_hi(), s.none_allocated);
            });
        };
        let right = |ui: &mut Ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = gap;
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                section_title(ui, s.keystones, Some(sum.keystones.len().to_string()));
                ui.add_space(8.0);
                node_pills(ui, tree, &sum.keystones, accent2(), s.none_allocated);
            });
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                let name = (asc > 0)
                    .then(|| tree.ascendancies.get(asc as usize - 1))
                    .flatten()
                    .map_or(s.ascendancy, String::as_str);
                section_title(ui, name, Some(fmt1(s.asc_points_fmt, sum.ascendancy_points)));
                ui.add_space(8.0);
                node_pills(ui, tree, &sum.ascendancy_notables, SPIRIT, s.none_allocated);
            });
        };
        if wide {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.vertical(left);
                ui.vertical(right);
            });
        } else {
            left(ui);
            ui.add_space(gap);
            right(ui);
        }
    }

    /// The user's tree with the target's on top: shared nodes lit as usual, nodes to
    /// take and to refund in their own colours, with counts, the attribute choices of
    /// both and the keystones / notables to take or refund.
    pub(super) fn show_compare(
        &mut self,
        ui: &mut Ui,
        s: &Bt,
        icons: &Icons,
        mine: &Character,
        target: &Character,
        diff: &valtrix_build::compare::TreeDiff,
    ) {
        let tree = passive_tree();
        let (Some(ms), Some(ts)) = (
            mine.tree.as_ref().filter(|t| !t.nodes.is_empty()),
            target.tree.as_ref().filter(|t| !t.nodes.is_empty()),
        ) else {
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                caption(ui, s.cmp_tree_title);
                ui.add_space(6.0);
                ui.label(RichText::new(s.tree_none).size(12.5).color(skin().text_dim));
            });
            return;
        };
        let alloc: HashSet<u32> = ms.nodes.iter().copied().collect();
        let talloc: HashSet<u32> = ts.nodes.iter().copied().collect();
        let choice: HashMap<u32, Attribute> = ms.attributes.iter().copied().collect();
        let tchoice: HashMap<u32, Attribute> = ts.attributes.iter().copied().collect();
        let sets: HashMap<u32, u8> = ms.weapon_sets.iter().copied().collect();
        let tsets: HashMap<u32, u8> = ts.weapon_sets.iter().copied().collect();
        let set_colors = set_colors();
        // The inset shows the target's ascendancy (the one to work toward).
        let asc = match ascendancy_index(tree, target) {
            0 => ascendancy_index(tree, mine),
            a => a,
        };
        let art = match (
            icons.get(ui.ctx(), &IconKey::Sheet(Sheet::TreeIcons)),
            icons.get(ui.ctx(), &IconKey::Sheet(Sheet::TreeFrames)),
        ) {
            (Some(icons), Some(frames)) => Some(Art { icons, frames, tree }),
            _ => None,
        };
        let (take, refund) = (take_color(), refund_color());
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                caption(ui, s.cmp_tree_title);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if ghost_button(ui, "+").clicked() {
                        self.zoom *= 1.25;
                    }
                    if ghost_button(ui, "−").clicked() {
                        self.zoom /= 1.25;
                    }
                    if ghost_button(ui, s.fit).clicked() {
                        self.fit_request = true;
                    }
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (label, n, color) in [
                    (s.shared, diff.shared.len(), accent()),
                    (s.take, diff.take.len(), take),
                    (s.refund, diff.refund.len(), refund),
                ] {
                    legend_pill(ui, &format!("{label}  {n}"), color);
                }
                // Passives of one weapon set: how many each build has.
                let (mine_n, target_n) = (set_counts(&alloc, &sets), set_counts(&talloc, &tsets));
                for i in 0..3 {
                    if mine_n[i] + target_n[i] == 0 {
                        continue;
                    }
                    let label = format!("{} {}", s.weapon_set, set_numeral(i as u8 + 1));
                    let text = if mine_n[i] == target_n[i] {
                        format!("{label}  {}", mine_n[i])
                    } else {
                        format!("{label}  {} › {}", mine_n[i], target_n[i])
                    };
                    legend_pill(ui, &text, skin().text_dim);
                }
                ui.add_space(8.0);
                ui.label(RichText::new(s.tree_controls).size(12.0).color(skin().text_faint));
            });
            let (am, at) = (diff.attr_mine, diff.attr_target);
            if am.iter().chain(at.iter()).any(|v| *v > 0) {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(RichText::new(s.attrs_cmp).size(12.0).color(skin().text_faint));
                    for (i, (label, color)) in [(s.str_short, STR), (s.dex_short, DEX), (s.int_short, INT)]
                        .into_iter()
                        .enumerate()
                    {
                        if am[i] == 0 && at[i] == 0 {
                            continue;
                        }
                        let text = if am[i] == at[i] {
                            format!("+{} {label}", am[i])
                        } else {
                            format!("+{} › +{} {label}", am[i], at[i])
                        };
                        pill(
                            ui,
                            &text,
                            semibold(12.0),
                            lerp_color(color, skin().text, 0.2),
                            color.gamma_multiply(0.10),
                            color.gamma_multiply(if am[i] == at[i] { 0.2 } else { 0.45 }),
                            vec2(8.0, 3.0),
                        );
                    }
                });
            }
            if !diff.same_ascendancy && asc > 0 {
                ui.add_space(4.0);
                let name = tree.ascendancies.get(asc as usize - 1).map_or("", String::as_str);
                ui.label(RichText::new(fmt1(s.asc_diff_fmt, name)).size(12.0).color(WARN));
            }
            ui.add_space(8.0);
            let view = View {
                tree,
                alloc: &alloc,
                choice: &choice,
                art: art.as_ref(),
                target: Some(&talloc),
                target_choice: Some(&tchoice),
                take,
                refund,
                overlay: None,
                sets: &sets,
                target_sets: Some(&tsets),
                set_colors,
                set_paths: false,
            };
            self.canvas(ui, s, &view, asc);
        });
        ui.add_space(12.0);
        let nodes = |ids: &[&[u32]]| -> Vec<&Node> {
            ids.iter()
                .flat_map(|l| l.iter())
                .filter_map(|id| tree.node(*id))
                .collect()
        };
        let take_nodes = nodes(&[&diff.take_keystones, &diff.take_ascendancy, &diff.take_notables]);
        let refund_nodes = nodes(&[&diff.refund_keystones, &diff.refund_ascendancy, &diff.refund_notables]);
        let gap = 12.0;
        let wide = ui.available_width() > 760.0;
        let w = if wide {
            (ui.available_width() - gap) / 2.0
        } else {
            ui.available_width()
        };
        let list = |ui: &mut Ui, title: &str, list: &[&Node], color: Color32| {
            ui.set_width(w);
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                section_title(ui, title, Some(list.len().to_string()));
                ui.add_space(8.0);
                node_pills(ui, tree, list, color, s.none_allocated);
            });
        };
        if wide {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.vertical(|ui| list(ui, s.take_title, &take_nodes, take));
                ui.vertical(|ui| list(ui, s.refund_title, &refund_nodes, refund));
            });
        } else {
            list(ui, s.take_title, &take_nodes, take);
            ui.add_space(gap);
            list(ui, s.refund_title, &refund_nodes, refund);
        }
    }

    fn canvas(&mut self, ui: &mut Ui, s: &Bt, v: &View<'_>, asc: u16) {
        let tree = v.tree;
        // Fit to both builds' nodes when comparing.
        let union: HashSet<u32>;
        let alloc = match v.target {
            Some(t) => {
                union = v.alloc.union(t).copied().collect();
                &union
            }
            None => v.alloc,
        };
        let h = (ui.available_width() * 0.62).clamp(420.0, 640.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
        // A "what if" keeps the view where it is while passives are taken and refunded.
        let fit_to = if v.overlay.is_some_and(|o| o.what_if.is_some()) {
            v.alloc
        } else {
            alloc
        };
        let key = (
            fit_to.len(),
            fit_to
                .iter()
                .fold(0u32, |a, b| a.wrapping_add(b.wrapping_mul(2_654_435_761))),
        );
        if self.fitted_for != Some(key) || self.zoom <= 0.0 || self.fit_request || resp.double_clicked() {
            self.fit(tree, alloc, rect);
            self.fitted_for = Some(key);
            self.fit_request = false;
        }
        let min_zoom = rect.width() / (tree.bounds[2] - tree.bounds[0]) * 0.8;
        // Pan and zoom.
        if resp.dragged() {
            self.center -= resp.drag_delta() / self.zoom;
        }
        if resp.hovered() {
            let (scroll, pinch, pointer) =
                ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.pointer.hover_pos()));
            let factor = (scroll * 0.0025).exp() * pinch;
            if (factor - 1.0).abs() > 1e-4
                && let Some(p) = pointer
            {
                let before = self.to_world(rect, p);
                self.zoom = (self.zoom * factor).clamp(min_zoom, 1.5);
                let after = self.to_world(rect, p);
                self.center += before - after;
            }
            // The page must not scroll while zooming the tree.
            ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        }
        self.zoom = self.zoom.clamp(min_zoom, 1.5);

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(R_MD), skin().bg0);
        let hover_pos = resp.hover_pos();
        let xf = Xf {
            rect,
            center: self.center,
            zoom: self.zoom,
        };
        let mut hovered = draw_tree(&painter, v, &xf, |n| n.ascendancy == 0, hover_pos, accent());

        // Ascendancy inset (top-left).
        if asc > 0 {
            let size = (rect.height() * 0.36).clamp(150.0, 220.0);
            let inset = Rect::from_min_size(rect.min + vec2(12.0, 12.0), vec2(size, size));
            painter.rect(
                inset,
                CornerRadius::same(R_MD),
                skin().bg1.gamma_multiply(0.96),
                Stroke::new(1.0, skin().border),
                StrokeKind::Inside,
            );
            let nodes: Vec<&Node> = tree.nodes.iter().filter(|n| n.ascendancy == asc).collect();
            if let Some(bb) = bounds(nodes.iter().copied()) {
                let area = inset.shrink2(vec2(18.0, 14.0)).translate(vec2(0.0, 8.0));
                let bw = bb.width().max(1.0);
                let bh = bb.height().max(1.0);
                let zoom = (area.width() / bw).min(area.height() / bh) * 0.9;
                let ixf = Xf {
                    rect: area,
                    center: bb.center().to_vec2(),
                    zoom,
                };
                let p2 = ui.painter_at(inset);
                let h2 = draw_tree(&p2, v, &ixf, |n| n.ascendancy == asc, hover_pos, SPIRIT);
                if h2.is_some() {
                    hovered = h2;
                }
                p2.text(
                    pos2(inset.left() + 10.0, inset.top() + 8.0),
                    Align2::LEFT_TOP,
                    gt::name(&tree.ascendancies[asc as usize - 1]).to_uppercase(),
                    semibold(11.0),
                    skin().text_faint,
                );
            }
        }
        painter.rect_stroke(
            rect,
            CornerRadius::same(R_MD),
            Stroke::new(1.0, skin().border_soft),
            StrokeKind::Inside,
        );
        self.clicked = hovered.filter(|_| resp.clicked());
        if resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if hovered.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
        } else if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if let Some(id) = hovered
            && let Some(n) = tree.node(id)
            && !resp.dragged()
        {
            // Shown at once (no egui tooltip delay): moving over the tree should feel live.
            let status = v.target.map(|t| match (v.alloc.contains(&id), t.contains(&id)) {
                (true, true) => (s.node_shared, accent_hi()),
                (true, false) => (s.node_refund, v.refund),
                (false, true) => (s.node_take, v.take),
                _ => ("", skin().text_faint),
            });
            let note = v.overlay.and_then(|o| o.notes.get(&id));
            egui::Tooltip::for_widget(&resp).at_pointer().show(|ui| {
                node_tooltip(ui, s, tree, n, v.alloc.contains(&id), v.chosen(id));
                if let Some(note) = note {
                    ui.add_space(4.0);
                    ui.label(sb(note, 12.0).color(take_color()));
                }
                let set = v.set_of(id);
                if set > 0 && (v.alloc.contains(&id) || v.target.is_some_and(|t| t.contains(&id))) {
                    ui.add_space(4.0);
                    let text = format!("{} {}", s.weapon_set, set_numeral(set));
                    ui.label(sb(text.to_uppercase(), 11.0).color(v.set_mark(set)));
                }
                if let Some((text, color)) = status.filter(|(t, _)| !t.is_empty()) {
                    ui.add_space(4.0);
                    ui.label(sb(text.to_uppercase(), 11.0).color(color));
                }
            });
        }
    }

    fn fit(&mut self, tree: &PassiveTree, alloc: &HashSet<u32>, rect: Rect) {
        let main = alloc
            .iter()
            .filter_map(|id| tree.node(*id))
            .filter(|n| n.ascendancy == 0);
        let bb = bounds(main).map_or_else(
            || {
                Rect::from_min_max(
                    pos2(tree.bounds[0], tree.bounds[1]),
                    pos2(tree.bounds[2], tree.bounds[3]),
                )
            },
            |b| b.expand(900.0),
        );
        self.center = bb.center().to_vec2();
        self.zoom = (rect.width() / bb.width()).min(rect.height() / bb.height());
        if self.dev_zoom > 0.0 {
            self.zoom *= self.dev_zoom;
        }
    }

    fn to_world(&self, rect: Rect, p: Pos2) -> Vec2 {
        self.center + (p - rect.center()) / self.zoom
    }
}

/// Tree → screen transform.
struct Xf {
    rect: Rect,
    center: Vec2,
    zoom: f32,
}

impl Xf {
    fn pos(&self, x: f32, y: f32) -> Pos2 {
        self.rect.center() + (vec2(x, y) - self.center) * self.zoom
    }
}

fn bounds<'a>(nodes: impl Iterator<Item = &'a Node>) -> Option<Rect> {
    let mut bb: Option<Rect> = None;
    for n in nodes {
        let p = pos2(n.x, n.y);
        bb = Some(bb.map_or(Rect::from_min_max(p, p), |b| b.union(Rect::from_min_max(p, p))));
    }
    bb
}

/// Node radius in tree units.
fn node_radius(kind: NodeKind) -> f32 {
    match kind {
        NodeKind::Keystone => 50.0,
        NodeKind::Notable => 36.0,
        NodeKind::JewelSocket => 32.0,
        NodeKind::ClassStart => 70.0,
        NodeKind::AscendancyStart => 26.0,
        _ => 22.0,
    }
}

/// What the canvas draws.
struct View<'a> {
    tree: &'a PassiveTree,
    /// The shown (the user's) build's nodes.
    alloc: &'a HashSet<u32>,
    choice: &'a HashMap<u32, Attribute>,
    art: Option<&'a Art<'a>>,
    /// Comparison: the target's nodes and attribute choices; nodes only the target
    /// has are drawn in `take`, nodes only the user has in `refund`.
    target: Option<&'a HashSet<u32>>,
    target_choice: Option<&'a HashMap<u32, Attribute>>,
    take: Color32,
    refund: Color32,
    overlay: Option<&'a TreeOverlay>,
    /// Passives of the shown build that belong to one weapon set only (node → set).
    sets: &'a HashMap<u32, u8>,
    /// The same for the comparison target.
    target_sets: Option<&'a HashMap<u32, u8>>,
    set_colors: [Color32; 3],
    /// Draw a weapon set's passives and their path in the set's colour. Off in a
    /// comparison, where red and green mean refund and take: there a passive of one
    /// set has a plain ring and the set's numeral beside it.
    set_paths: bool,
}

impl View<'_> {
    /// Weapon set a node is allocated for (0 = both sets, or not allocated): the shown
    /// build's when it has the node, else the target's.
    fn set_of(&self, id: u32) -> u8 {
        if self.alloc.contains(&id) {
            self.sets.get(&id).copied().unwrap_or(0)
        } else {
            self.target_sets.and_then(|t| t.get(&id)).copied().unwrap_or(0)
        }
    }

    /// The colour a weapon set is named in: its own, or plain text in a comparison.
    fn set_mark(&self, set: u8) -> Color32 {
        if self.set_paths {
            self.set_colors[(set.clamp(1, 3) - 1) as usize]
        } else {
            skin().text
        }
    }

    /// `lit`, or the weapon set's colour for a passive of one set.
    fn lit(&self, set: u8, lit: Color32) -> Color32 {
        match set {
            1..=3 if self.set_paths => self.set_colors[set as usize - 1],
            _ => lit,
        }
    }

    /// The colour a node is lit in (`None` = not allocated by either build).
    fn node_color(&self, id: u32, lit: Color32) -> Option<Color32> {
        let m = self.alloc.contains(&id);
        let own = || self.lit(self.set_of(id), lit);
        match self.target {
            None => m.then(own),
            Some(t) => match (m, t.contains(&id)) {
                (true, true) => Some(own()),
                (true, false) => Some(self.refund),
                (false, true) => Some(self.take),
                _ => None,
            },
        }
    }

    /// The colour of an edge (both ends allocated in the same build). An edge into a
    /// weapon set's passive is that set's.
    fn edge_color(&self, a: u32, b: u32, lit: Color32) -> Option<Color32> {
        let in_m = self.alloc.contains(&a) && self.alloc.contains(&b);
        let own = || self.lit(self.set_of(a).max(self.set_of(b)), lit);
        match self.target {
            None => in_m.then(own),
            Some(t) => match (in_m, t.contains(&a) && t.contains(&b)) {
                (true, true) => Some(own()),
                (true, false) => Some(self.refund),
                (false, true) => Some(self.take),
                _ => None,
            },
        }
    }

    fn chosen(&self, id: u32) -> Option<Attribute> {
        if self.alloc.contains(&id) {
            return self.choice.get(&id).copied();
        }
        self.target
            .filter(|t| t.contains(&id))
            .and_then(|_| self.target_choice?.get(&id).copied())
    }
}

/// Comparison colour of nodes / gems to take or add: green, unless the accent is
/// green itself (then the most distinct of yellow and blue).
pub(super) fn take_color() -> Color32 {
    let dist = |a: Color32, b: Color32| {
        (i32::from(a.r()) - i32::from(b.r())).abs()
            + (i32::from(a.g()) - i32::from(b.g())).abs()
            + (i32::from(a.b()) - i32::from(b.b())).abs()
    };
    let (a1, a2) = (accent(), accent2());
    [OK, LIGHTNING, COLD]
        .into_iter()
        .max_by_key(|c| {
            let d = dist(*c, a1).min(dist(*c, a2));
            // Prefer green while it is clearly apart from the accent.
            if *c == OK && d > 160 { i32::MAX } else { d }
        })
        .unwrap_or(OK)
}

/// Comparison colour of nodes / gems to refund or swap out.
pub(super) fn refund_color() -> Color32 {
    DANGER
}

/// Colours of the passives allocated for weapon set I, II and III only: red and green
/// as in the game, blue for the third set.
fn set_colors() -> [Color32; 3] {
    [
        Color32::from_rgb(0xea, 0x4b, 0x3c),
        Color32::from_rgb(0x4f, 0xcb, 0x5c),
        Color32::from_rgb(0x5a, 0xa8, 0xff),
    ]
}

/// `I`, `II`, `III`.
fn set_numeral(set: u8) -> &'static str {
    match set {
        1 => "I",
        2 => "II",
        _ => "III",
    }
}

/// Passives per weapon set (index 0 = set I), counting only allocated ones.
fn set_counts(alloc: &HashSet<u32>, sets: &HashMap<u32, u8>) -> [usize; 3] {
    let mut out = [0; 3];
    for (id, set) in sets {
        if alloc.contains(id) && (1..=3).contains(set) {
            out[*set as usize - 1] += 1;
        }
    }
    out
}

/// Draws edges and nodes passing `show`; returns the node under `pointer`.
fn draw_tree(
    p: &Painter,
    v: &View<'_>,
    xf: &Xf,
    show: impl Fn(&Node) -> bool,
    pointer: Option<Pos2>,
    lit: Color32,
) -> Option<u32> {
    let tree = v.tree;
    let clip = p.clip_rect().expand(40.0);
    let z = xf.zoom;
    let dim = skin().border.gamma_multiply(0.85);
    let w_off = (9.0 * z).clamp(0.8, 2.5);
    let w_on = (14.0 * z).clamp(1.6, 4.5);
    // Edges: unallocated first, allocated on top.
    let mut lit_edges = Vec::new();
    for e in &tree.edges {
        let (Some(a), Some(b)) = (tree.node(e.a), tree.node(e.b)) else {
            continue;
        };
        if !show(a) || !show(b) {
            continue;
        }
        let pa = xf.pos(a.x, a.y);
        let pb = xf.pos(b.x, b.y);
        if !clip.contains(pa) && !clip.contains(pb) && !clip.intersects(Rect::from_two_pos(pa, pb)) {
            continue;
        }
        let pts = edge_points(tree, a, b, e.orbit, xf);
        match v.edge_color(e.a, e.b, lit) {
            Some(c) => lit_edges.push((pts, c)),
            None => {
                p.add(egui::Shape::line(pts, Stroke::new(w_off, dim)));
            }
        }
    }
    let glow_on = !flat();
    for (pts, c) in lit_edges {
        if glow_on {
            p.add(egui::Shape::line(
                pts.clone(),
                Stroke::new(w_on * 3.0, c.gamma_multiply(0.12)),
            ));
        }
        if v.target.is_some() && c == v.take && c != lit {
            // Planned path: dashed.
            p.extend(egui::Shape::dashed_line(
                &pts,
                Stroke::new(w_on, c),
                (w_on * 2.6).max(4.0),
                (w_on * 1.6).max(3.0),
            ));
        } else {
            p.add(egui::Shape::line(pts, Stroke::new(w_on, c)));
        }
    }
    // Nodes.
    let mut hovered: Option<(u32, f32)> = None;
    let mut lit_frames = Vec::new();
    let mut set_rings = Vec::new();
    let mut sprites = v
        .art
        .map(|a| (a, egui::Mesh::with_texture(a.icons), egui::Mesh::with_texture(a.frames)));
    for n in tree.nodes.iter().filter(|n| show(n)) {
        let c = xf.pos(n.x, n.y);
        if !clip.contains(c) {
            continue;
        }
        let color = v.node_color(n.id, lit);
        let on = color.is_some();
        let mine = v.alloc.contains(&n.id);
        let chosen = v.chosen(n.id).filter(|_| on);
        let r = (node_radius(n.kind) * z).max(match n.kind {
            NodeKind::Keystone => 4.0,
            NodeKind::Notable | NodeKind::JewelSocket => 3.0,
            _ => 1.6,
        });
        if let Some(ptr) = pointer {
            let d = ptr.distance(c);
            if d <= r.max(6.0) && hovered.is_none_or(|(_, best)| d < best) && n.kind != NodeKind::ClassStart {
                hovered = Some((n.id, d));
            }
        }
        // Game art: allocated frames for the shown build's nodes only.
        let drawn = match &mut sprites {
            Some((art, icons, frames)) => sprite_node(art, icons, frames, n, c, z, mine, chosen),
            None => None,
        };
        match (drawn, color) {
            (Some(frame_px), Some(col)) => lit_frames.push((c, frame_px, col)),
            (Some(_), None) => {}
            (None, col) => shape_node(p, n, c, r, z, on, chosen, col.unwrap_or(lit)),
        }
        // A comparison: a passive of one weapon set has a ring and the set's numeral.
        let set = v.set_of(n.id);
        if color.is_some() && (1..=3).contains(&set) && !v.set_paths {
            set_rings.push((c, drawn.unwrap_or(r) * 1.25 + 1.5, set));
        }
        if let Some(col) = color
            && glow_on
            && matches!(n.kind, NodeKind::Keystone | NodeKind::Notable)
        {
            p.circle_filled(c, r * 1.9, col.gamma_multiply(if col == lit { 0.06 } else { 0.12 }));
        }
    }
    if let Some((_, icons, frames)) = sprites {
        p.add(egui::Shape::mesh(icons));
        p.add(egui::Shape::mesh(frames));
    }
    // The allocated path stays readable over the game art.
    for (c, r, col) in lit_frames {
        let w = if col == lit { 1.5 } else { 2.2 };
        p.circle_stroke(c, r * 0.9, Stroke::new(w, col.gamma_multiply(0.9)));
    }
    for (c, r, set) in set_rings {
        let col = v.set_mark(set);
        p.circle_stroke(c, r, Stroke::new(1.2, col.gamma_multiply(0.85)));
        // The numeral on a dark disc at the ring's upper right.
        let off = (r * 0.78).max(8.0);
        let at = c + vec2(off, -off);
        let g = p.layout_no_wrap(set_numeral(set).to_owned(), semibold(9.0), col);
        p.circle_filled(at, g.size().x.max(g.size().y) / 2.0 + 2.0, skin().bg0);
        p.galley(at - g.size() / 2.0, g, col);
    }
    // Heat map: a ring around each node by how much it adds.
    if let Some(o) = v.overlay.filter(|o| !o.heat.is_empty()) {
        for n in tree.nodes.iter().filter(|n| show(n)) {
            let Some(&t) = o.heat.get(&n.id) else {
                continue;
            };
            let c = xf.pos(n.x, n.y);
            if !clip.contains(c) || t <= 0.0 {
                continue;
            }
            let r = (node_radius(n.kind) * z).max(3.0);
            let col = o.heat_color;
            p.circle_filled(c, r * 1.25 + 2.0, col.gamma_multiply(0.10 + 0.35 * t));
            p.circle_stroke(
                c,
                r * 1.25 + 2.0,
                Stroke::new(1.0 + 2.0 * t, col.gamma_multiply(0.35 + 0.65 * t)),
            );
        }
    }
    // Allocated keystone names; notable names once zoomed in enough to read them.
    for n in tree
        .nodes
        .iter()
        .filter(|n| show(n) && v.node_color(n.id, lit).is_some())
    {
        let keystone = n.kind == NodeKind::Keystone;
        if !(keystone || (n.kind == NodeKind::Notable && z > 0.09)) {
            continue;
        }
        let c = xf.pos(n.x, n.y);
        if !clip.contains(c) {
            continue;
        }
        let r = (node_radius(n.kind) * z).max(4.0);
        p.text(
            c + vec2(0.0, r + 4.0),
            Align2::CENTER_TOP,
            gt::passive(tree.name(n)),
            semibold(if keystone { 11.0 } else { 10.0 }),
            if keystone { skin().text } else { skin().text_dim },
        );
    }
    if let Some((id, _)) = hovered
        && let Some(n) = tree.node(id)
    {
        let c = xf.pos(n.x, n.y);
        let r = (node_radius(n.kind) * z).max(4.0) + 3.0;
        p.circle_stroke(c, r, Stroke::new(1.5, skin().text));
    }
    hovered.map(|(id, _)| id)
}

/// Regular polygon with `n` corners (first corner rotated by `rot`).
fn polygon(c: Pos2, r: f32, n: usize, rot: f32) -> Vec<Pos2> {
    (0..n)
        .map(|i| {
            let a = rot + std::f32::consts::TAU * i as f32 / n as f32;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

/// A node as a styled shape: small = dot, attribute = dot in the chosen attribute's
/// colour, notable = ringed disc, keystone = octagon, socket = hexagon.
#[allow(clippy::too_many_arguments)]
fn shape_node(p: &Painter, n: &Node, c: Pos2, r: f32, z: f32, on: bool, chosen: Option<Attribute>, lit: Color32) {
    let line = |k: f32, lo: f32, hi: f32| (k * z).clamp(lo, hi);
    match n.kind {
        NodeKind::ClassStart => {
            let col = if on { lit } else { skin().border };
            p.circle_stroke(c, r, Stroke::new(line(6.0, 1.0, 2.5), col));
            p.circle_stroke(c, r * 0.82, Stroke::new(line(3.0, 0.6, 1.2), col.gamma_multiply(0.5)));
        }
        NodeKind::JewelSocket => {
            let (fill, stroke) = if on {
                (lit.gamma_multiply(0.35), lit)
            } else {
                (skin().bg2, skin().border)
            };
            let rot = -std::f32::consts::FRAC_PI_2;
            p.add(egui::Shape::convex_polygon(
                polygon(c, r, 6, rot),
                fill,
                Stroke::new(line(5.0, 1.0, 2.0), stroke),
            ));
            p.circle_filled(c, r * 0.32, stroke);
        }
        NodeKind::Keystone => {
            let rot = std::f32::consts::PI / 8.0;
            let ring = accent2();
            let (fill, stroke) = if on {
                (lit.gamma_multiply(0.85), ring)
            } else {
                (skin().bg3, lerp_color(skin().border, ring, 0.3))
            };
            p.add(egui::Shape::convex_polygon(
                polygon(c, r, 8, rot),
                fill,
                Stroke::new(line(7.0, 1.2, 2.8), stroke),
            ));
            p.add(egui::Shape::closed_line(
                polygon(c, r * 0.68, 8, rot),
                Stroke::new(
                    line(3.0, 0.6, 1.2),
                    if on {
                        skin().bg0.gamma_multiply(0.5)
                    } else {
                        stroke.gamma_multiply(0.5)
                    },
                ),
            ));
        }
        NodeKind::Notable => {
            let ring = if n.ascendancy > 0 { SPIRIT } else { accent_hi() };
            if on {
                p.circle(c, r, lit.gamma_multiply(0.85), Stroke::new(line(6.0, 1.0, 2.5), ring));
            } else {
                p.circle(
                    c,
                    r,
                    skin().bg3,
                    Stroke::new(line(5.0, 0.8, 2.0), lerp_color(skin().border, ring, 0.25)),
                );
            }
            // The outer ring that sets notables apart from small passives.
            p.circle_stroke(
                c,
                r * 1.28,
                Stroke::new(
                    line(3.0, 0.5, 1.2),
                    if on {
                        ring.gamma_multiply(0.6)
                    } else {
                        skin().border.gamma_multiply(0.6)
                    },
                ),
            );
        }
        NodeKind::Attribute => match (on, chosen) {
            (true, Some(a)) => {
                let col = attr_color(a);
                p.circle(
                    c,
                    r * 1.1,
                    col.gamma_multiply(0.85),
                    Stroke::new(line(4.0, 0.8, 1.6), lerp_color(col, skin().text, 0.4)),
                );
            }
            (true, None) => {
                p.circle_filled(c, r, lit);
            }
            _ => {
                p.circle(c, r, skin().bg3, Stroke::new(line(4.0, 0.6, 1.5), skin().border));
                p.circle_filled(c, r * 0.35, skin().text_faint.gamma_multiply(0.5));
            }
        },
        _ => {
            if on {
                p.circle_filled(c, r, lit);
            } else {
                p.circle(c, r, skin().bg3, Stroke::new(line(4.0, 0.6, 1.5), skin().border));
            }
        }
    }
}

/// A node from Path of Building's sprite sheets (icon + frame, sizes as in PoB's
/// `GetNodeTargetSize`). Returns the frame radius in pixels, or `None` when the node
/// has no art or is too small on screen for it (then it is drawn as a shape).
#[allow(clippy::too_many_arguments)]
fn sprite_node(
    art: &Art<'_>,
    icons: &mut egui::Mesh,
    frames: &mut egui::Mesh,
    n: &Node,
    c: Pos2,
    z: f32,
    on: bool,
    chosen: Option<Attribute>,
) -> Option<f32> {
    let asc = n.ascendancy > 0;
    // (icon radius, frame radius, frame name) in tree units.
    let (icon_r, frame_r, frame) = match (n.kind, asc) {
        (NodeKind::ClassStart, _) => return None,
        (NodeKind::AscendancyStart, _) => (0.0, 50.0, "AscendancyMiddle"),
        (NodeKind::JewelSocket, _) => (
            0.0,
            76.0,
            if on {
                "JewelFrameAllocated"
            } else {
                "JewelFrameUnallocated"
            },
        ),
        (NodeKind::Keystone, _) => (
            82.0,
            120.0,
            if on {
                "KeystoneFrameAllocated"
            } else {
                "KeystoneFrameUnallocated"
            },
        ),
        (NodeKind::Notable, true) => (
            54.0,
            100.0,
            if on {
                "AscendancyFrameNotableAllocated"
            } else {
                "AscendancyFrameNotableUnallocated"
            },
        ),
        (NodeKind::Notable, false) => (
            54.0,
            80.0,
            if on {
                "NotableFrameAllocated"
            } else {
                "NotableFrameUnallocated"
            },
        ),
        (_, true) => (
            37.0,
            80.0,
            if on {
                "AscendancyFrameNormalAllocated"
            } else {
                "AscendancyFrameNormalUnallocated"
            },
        ),
        _ => (37.0, 54.0, if on { "PSSkillFrameActive" } else { "PSSkillFrame" }),
    };
    if frame_r * z < 7.0 {
        return None;
    }
    let frame_uv = art.frame_uv(frame)?;
    if icon_r > 0.0 {
        // A chosen attribute shows that attribute's icon.
        let icon = match chosen {
            Some(a) => art
                .tree
                .sprites
                .attr_icons
                .get(a as usize)
                .and_then(|i| u16::try_from(*i).ok())
                .or(n.icon),
            None => n.icon,
        };
        if let Some(icon_uv) = icon.and_then(|i| art.icon_uv(i)) {
            let tint = if on { Color32::WHITE } else { Color32::from_gray(120) };
            icons.add_rect_with_uv(Rect::from_center_size(c, Vec2::splat(icon_r * 2.0 * z)), icon_uv, tint);
        }
    }
    frames.add_rect_with_uv(
        Rect::from_center_size(c, Vec2::splat(frame_r * 2.0 * z)),
        frame_uv,
        Color32::WHITE,
    );
    if let Some(a) = chosen {
        frames.add_rect_with_uv(
            Rect::from_center_size(c, Vec2::splat(frame_r * 2.0 * z)),
            frame_uv,
            attr_color(a).gamma_multiply(0.35),
        );
    }
    Some(frame_r * z)
}

/// Screen points of an edge: a straight line, or an arc along the group's orbit
/// (same geometry as Path of Building's `BuildConnector`).
fn edge_points(tree: &PassiveTree, a: &Node, b: &Node, orbit: i32, xf: &Xf) -> Vec<Pos2> {
    let r = tree.radii.get(orbit.unsigned_abs() as usize).copied().unwrap_or(0.0);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let dist = (dx * dx + dy * dy).sqrt();
    if orbit == 0 || r <= 0.0 || dist >= r * 2.0 || dist <= 0.0 {
        return vec![xf.pos(a.x, a.y), xf.pos(b.x, b.y)];
    }
    let perp = (r * r - dist * dist / 4.0).sqrt() * orbit.signum() as f32;
    let cx = a.x + dx / 2.0 + perp * (dy / dist);
    let cy = a.y + dy / 2.0 - perp * (dx / dist);
    let a1 = (a.y - cy).atan2(a.x - cx);
    let mut a2 = (b.y - cy).atan2(b.x - cx);
    // The short way round.
    let tau = std::f32::consts::TAU;
    while a2 - a1 > std::f32::consts::PI {
        a2 -= tau;
    }
    while a1 - a2 > std::f32::consts::PI {
        a2 += tau;
    }
    let len_px = (a2 - a1).abs() * r * xf.zoom;
    let n = ((len_px / 5.0).ceil() as usize).clamp(2, 48);
    (0..=n)
        .map(|i| {
            let t = a1 + (a2 - a1) * i as f32 / n as f32;
            xf.pos(cx + r * t.cos(), cy + r * t.sin())
        })
        .collect()
}

fn kind_label(s: &Bt, kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Keystone => s.kind_keystone,
        NodeKind::Notable => s.kind_notable,
        NodeKind::JewelSocket => s.kind_socket,
        NodeKind::AscendancyStart | NodeKind::ClassStart => s.kind_start,
        NodeKind::Attribute => s.kind_attribute,
        NodeKind::Normal => s.kind_small,
    }
}

fn node_tooltip(ui: &mut Ui, s: &Bt, tree: &PassiveTree, n: &Node, allocated: bool, chosen: Option<Attribute>) {
    ui.set_max_width(320.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    let color = match n.kind {
        NodeKind::Keystone => accent2(),
        NodeKind::Notable => accent_hi(),
        _ if n.ascendancy > 0 => SPIRIT,
        _ => skin().text,
    };
    ui.label(sb(gt::passive(tree.name(n)), 14.0).color(color));
    let mut kind = kind_label(s, n.kind).to_owned();
    if let Some(a) = tree.ascendancy_name(n) {
        kind = format!("{kind} · {}", gt::name(a));
    }
    if allocated {
        kind = format!("{kind} · {}", s.allocated);
    }
    ui.label(RichText::new(kind).size(11.0).color(skin().text_faint));
    if let Some(a) = chosen {
        ui.add_space(4.0);
        let amount = n.attribute_amount.max(1);
        let text = fmt1(s.attr_chosen_fmt, format!("+{amount} {}", attr_name(s, a)));
        ui.label(sb(text, 12.5).color(attr_color(a)));
        return;
    }
    let stats = tree.stats(n);
    if !stats.is_empty() {
        ui.add_space(4.0);
        for st in stats {
            ui.add(egui::Label::new(RichText::new(gt::stat(st)).size(12.0).color(MOD_EXPLICIT)).wrap());
        }
    }
}

fn attr_name(s: &Bt, a: Attribute) -> &'static str {
    match a {
        Attribute::Strength => s.strength,
        Attribute::Dexterity => s.dexterity,
        Attribute::Intelligence => s.intelligence,
    }
}

/// "Attributes chosen: +30 Str · +25 Dex · +130 Int".
fn attributes_line(ui: &mut Ui, s: &Bt, a: &AttrTotals) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(RichText::new(s.attrs_chosen).size(12.0).color(skin().text_faint));
        for (v, label, color) in [
            (a.str, s.str_short, STR),
            (a.dex, s.dex_short, DEX),
            (a.int, s.int_short, INT),
        ] {
            if v > 0 {
                pill(
                    ui,
                    &format!("+{v} {label}"),
                    semibold(12.0),
                    lerp_color(color, skin().text, 0.2),
                    color.gamma_multiply(0.10),
                    color.gamma_multiply(0.35),
                    vec2(8.0, 3.0),
                );
            }
        }
        if a.unassigned > 0 {
            ui.label(
                RichText::new(fmt1(s.attrs_unassigned_fmt, a.unassigned))
                    .size(12.0)
                    .color(skin().text_faint),
            );
        }
    });
}

/// Allocated nodes as pills; their stats on hover.
fn node_pills(ui: &mut Ui, tree: &PassiveTree, nodes: &[&Node], color: Color32, empty: &str) {
    if nodes.is_empty() {
        ui.label(RichText::new(empty).size(12.0).color(skin().text_faint));
        return;
    }
    let mut sorted: Vec<&Node> = nodes.to_vec();
    sorted.sort_by(|a, b| gt::passive(tree.name(a)).cmp(gt::passive(tree.name(b))));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for n in sorted {
            // No `push_id` here: a child scope would break the wrapping.
            let resp = pill(
                ui,
                gt::passive(tree.name(n)),
                FontId::proportional(12.0),
                lerp_color(color, skin().text, 0.3),
                color.gamma_multiply(0.07),
                color.gamma_multiply(0.28),
                vec2(9.0, 4.0),
            );
            let stats = tree.stats(n);
            if !stats.is_empty() {
                smooth_tooltip(ui, &resp, 320.0, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(sb(gt::passive(tree.name(n)), 13.5).color(color));
                    ui.add_space(2.0);
                    for st in stats {
                        ui.add(egui::Label::new(RichText::new(gt::stat(st)).size(12.0).color(MOD_EXPLICIT)).wrap());
                    }
                });
            }
        }
    });
}

/// `● take 14` legend entry.
fn legend_pill(ui: &mut Ui, text: &str, color: Color32) {
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), semibold(12.0), lerp_color(color, skin().text, 0.25));
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 30.0, 22.0), Sense::hover());
    let p = ui.painter();
    p.rect(
        r,
        CornerRadius::same(11),
        color.gamma_multiply(0.08),
        Stroke::new(1.0, color.gamma_multiply(0.35)),
        StrokeKind::Inside,
    );
    let dot = pos2(r.left() + 12.0, r.center().y);
    if !flat() {
        p.circle_filled(dot, 6.0, color.gamma_multiply(0.18));
    }
    p.circle_filled(dot, 3.5, color);
    p.galley(
        pos2(r.left() + 21.0, r.center().y - g.size().y / 2.0),
        g,
        lerp_color(color, skin().text, 0.25),
    );
}

/// Paints a passive node's game art (icon and allocated frame) into `r`; `false` when
/// the art is not available (the caller draws a stand-in).
pub(super) fn node_art(ui: &Ui, r: Rect, icons: &Icons, id: u32) -> bool {
    let tree = passive_tree();
    let Some(n) = tree.node(id) else {
        return false;
    };
    let (Some(icon_tex), Some(frame_tex)) = (
        icons.get(ui.ctx(), &IconKey::Sheet(Sheet::TreeIcons)),
        icons.get(ui.ctx(), &IconKey::Sheet(Sheet::TreeFrames)),
    ) else {
        return false;
    };
    let art = Art {
        icons: icon_tex,
        frames: frame_tex,
        tree,
    };
    let asc = n.ascendancy > 0;
    let (icon_k, frame) = match (n.kind, asc) {
        (NodeKind::Keystone, _) => (82.0 / 120.0, "KeystoneFrameAllocated"),
        (NodeKind::Notable, true) => (54.0 / 100.0, "AscendancyFrameNotableAllocated"),
        (NodeKind::Notable, false) => (54.0 / 80.0, "NotableFrameAllocated"),
        (_, true) => (37.0 / 80.0, "AscendancyFrameNormalAllocated"),
        _ => (37.0 / 54.0, "PSSkillFrameActive"),
    };
    let (Some(icon_uv), Some(frame_uv)) = (n.icon.and_then(|i| art.icon_uv(i)), art.frame_uv(frame)) else {
        return false;
    };
    let p = ui.painter();
    let c = r.center();
    let size = r.width().min(r.height());
    p.image(
        art.icons,
        Rect::from_center_size(c, Vec2::splat(size * icon_k)),
        icon_uv,
        Color32::WHITE,
    );
    p.image(
        art.frames,
        Rect::from_center_size(c, Vec2::splat(size)),
        frame_uv,
        Color32::WHITE,
    );
    true
}
