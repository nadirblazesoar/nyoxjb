// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Base picker: class drop-down, search and a list of bases with their art.

use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Ui, pos2, vec2};
use valtrix_core::config::Language;
use valtrix_craft::data;

use super::strings::{CLASSES, Ct, class_label};
use crate::game_text as gt;
use crate::i18n::fmt1;
use crate::icons::{IconKey, Icons};
use crate::theme::*;
use crate::widgets::*;

#[derive(Debug, Clone)]
pub struct Picker {
    /// Item class id (`Body Armour`).
    pub class: String,
    pub search: String,
    pub base: Option<usize>,
}

impl Picker {
    pub fn new(class: &str) -> Self {
        Self {
            class: class.to_owned(),
            search: String::new(),
            base: None,
        }
    }
}

/// Draws the picker; returns a base the user clicked.
pub fn picker(ui: &mut Ui, s: &Ct, lang: Language, icons: &Icons, p: &mut Picker, list_h: f32) -> Option<usize> {
    let d = data();
    let options: Vec<(String, String)> = CLASSES
        .iter()
        .filter(|(id, _, _)| d.class_index(id).is_some())
        .map(|(id, _, _)| ((*id).to_owned(), class_label(id, lang).to_owned()))
        .collect();
    let w = ui.available_width();
    if dropdown(ui, "craft-class", w, &mut p.class, &options).changed() {
        p.search.clear();
    }
    ui.add_space(6.0);
    ui.add(
        egui::TextEdit::singleline(&mut p.search)
            .hint_text(s.search_hint)
            .desired_width(w)
            .margin(vec2(8.0, 5.0)),
    );
    ui.add_space(6.0);
    let needle = p.search.trim().to_lowercase();
    // Searching looks through every class; otherwise the chosen one.
    let bases: Vec<usize> = match d.class_index(&p.class) {
        _ if !needle.is_empty() => d
            .bases
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                b.name.to_lowercase().contains(&needle) || gt::name(&b.name).to_lowercase().contains(&needle)
            })
            .map(|(i, _)| i)
            .collect(),
        Some(c) => d.bases_of(c).map(|(i, _)| i).collect(),
        None => Vec::new(),
    };
    let mut clicked = None;
    egui::Frame::new()
        .fill(skin().bg1)
        .stroke(egui::Stroke::new(1.0, skin().border_soft))
        .corner_radius(CornerRadius::same(R_MD))
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt(("craft-bases", &p.class))
                .max_height(list_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    if bases.is_empty() {
                        ui.label(egui::RichText::new(s.no_bases).size(12.0).color(skin().text_faint));
                    }
                    for &i in &bases {
                        let resp = base_row(ui, s, icons, i, p.base == Some(i));
                        if resp.clicked() {
                            clicked = Some(i);
                            if !needle.is_empty() {
                                p.class = d.class_of(i).to_owned();
                            }
                        }
                    }
                });
        });
    clicked
}

fn base_row(ui: &mut Ui, s: &Ct, icons: &Icons, i: usize, selected: bool) -> egui::Response {
    let b = &data().bases[i];
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let sel = anim(ui.ctx(), resp.id.with("s"), selected, 0.16);
    let p = ui.painter();
    if sel > 0.0 {
        p.rect_filled(rect, CornerRadius::same(R_SM), accent_lo().gamma_multiply(0.55 * sel));
        let bar = Rect::from_min_size(
            pos2(rect.left() + 1.0, rect.top() + 8.0),
            vec2(2.5, rect.height() - 16.0),
        );
        gradient_rect(p, bar, 1, sel);
    } else if h > 0.0 {
        p.rect_filled(rect, CornerRadius::same(R_SM), skin().bg3.gamma_multiply(h));
    }
    let icon_r = Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(28.0, 28.0));
    art(ui, icons, &b.name, icon_r);
    let p = ui.painter();
    let name_color = if selected {
        accent_hi()
    } else {
        lerp_color(skin().text_dim, skin().text, h.max(0.6))
    };
    let lvl = fmt1(s.lvl_fmt, b.drop_level);
    let lvl_g = p.layout_no_wrap(lvl, FontId::proportional(11.0), skin().text_faint);
    let max_name_w = rect.width() - 44.0 - lvl_g.size().x - 12.0;
    let mut job = egui::text::LayoutJob::single_section(
        gt::name(&b.name).to_owned(),
        egui::TextFormat::simple(FontId::proportional(12.5), name_color),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_name_w);
    let g = ui.fonts_mut(|f| f.layout_job(job));
    let p = ui.painter();
    p.galley(
        pos2(rect.left() + 42.0, rect.center().y - g.size().y / 2.0),
        g,
        name_color,
    );
    p.galley(
        pos2(
            rect.right() - 6.0 - lvl_g.size().x,
            rect.center().y - lvl_g.size().y / 2.0,
        ),
        lvl_g,
        skin().text_faint,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A base's art fitted into `r` (keeps its aspect), or a two-letter mark while it
/// loads / when the pack has none.
pub fn art(ui: &Ui, icons: &Icons, name: &str, r: Rect) {
    let key = IconKey::Base(name.to_owned());
    let p = ui.painter();
    if let Some(tex) = icons.get(ui.ctx(), &key) {
        let size = ui
            .ctx()
            .tex_manager()
            .read()
            .meta(tex)
            .map_or([64, 64], |m| m.resolution);
        let k = (r.width() / size[0].max(1) as f32).min(r.height() / size[1].max(1) as f32);
        let ir = Rect::from_center_size(r.center(), vec2(size[0] as f32 * k, size[1] as f32 * k));
        p.image(
            tex,
            ir,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        p.rect_filled(r.shrink(2.0), CornerRadius::same(R_SM), skin().bg3);
        let mark: String = name
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .collect();
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            mark,
            FontId::proportional(r.height() * 0.36),
            skin().text_faint,
        );
    }
}
