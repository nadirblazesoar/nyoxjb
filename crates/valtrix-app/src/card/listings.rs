// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Listings found by the search ladder, cheapest first, in aligned columns:
//! asking price as listed · item level · seller · similarity · listed ago. Why a listing
//! is left out of the estimate, and its price in the card's currency, are in the tooltip.

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align2, CornerRadius, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use valtrix_pricecheck::currency::Currency;
use valtrix_pricecheck::market::ListingStat;
use valtrix_pricecheck::session::Phase;
use valtrix_pricecheck::valuation::{Exclusion, ScoredListing, ValuationResult};

use super::format::{age, mod_text, value};
use super::{chosen_currency, price_currency};
use crate::i18n::{Tr, data_lang, fmt1};
use crate::shared::Shared;
use crate::theme::*;
use crate::widgets::*;

const MAX_ROWS: usize = 30;
const ROW_H: f32 = 26.0;
/// Which columns the table has.
#[derive(Clone, Copy, PartialEq)]
pub enum Table {
    /// Price · item level · seller · similarity · listed.
    Full,
    /// Price · item level · seller · listed.
    Compact,
    /// Price in words · item level · listed · seller, in tight striped rows.
    Minimal,
    /// Price · item level · quality · seller · listed in a framed table, without any
    /// trace of the estimate.
    Game,
}

/// Column layout (x offsets from the row's left edge). The seller column takes
/// whatever is left between the price and the similarity columns.
struct Cols {
    price_right: f32,
    icon_x: f32,
    seller_x: f32,
    seller_w: f32,
    sim_x: f32,
    sim_w: f32,
    age_right: f32,
    table: Table,
    ilvl_right: f32,
}

impl Cols {
    fn new(width: f32, table: Table) -> Self {
        let age_right = width - 6.0;
        let sim_w = 72.0;
        let sim_x = age_right - 48.0 - 10.0 - sim_w;
        let ilvl_right = 118.0;
        let seller_x = ilvl_right + 14.0;
        // Compact has no similarity bar: the seller fills the middle.
        let compact = table == Table::Compact;
        let seller_end = if compact { age_right - 48.0 } else { sim_x - 10.0 };
        Self {
            price_right: 58.0,
            icon_x: 64.0,
            seller_x,
            seller_w: (seller_end - seller_x).max(40.0),
            sim_x,
            sim_w,
            age_right,
            table,
            ilvl_right,
        }
    }
}

/// Returns true when "show more" was clicked.
pub fn show(ui: &mut Ui, sh: &Shared, t: &Tr, r: &ValuationResult, table: Table) -> bool {
    if r.listings.is_empty() {
        ui.label(RichText::new(t.listings_empty).color(skin().text_faint));
        return false;
    }
    let forced = chosen_currency(sh, r);
    let mut rows: Vec<&ScoredListing> = r.listings.iter().collect();
    if r.steps.len() > 1 {
        rows.sort_by(|a, b| a.price_ex.total_cmp(&b.price_ex));
    } else {
        // One search: in the trade site's order, so both lists read the same.
        rows.sort_by_key(|s| s.place);
    }

    match table {
        Table::Minimal => {
            minimal_table(ui, sh, t, r, &rows);
            return more_row(ui, sh, t, r);
        }
        Table::Game => {
            game_table(ui, sh, t, r, &rows, forced);
            return more_row(ui, sh, t, r);
        }
        Table::Full | Table::Compact => {}
    }

    let width = ui.available_width();
    let cols = Cols::new(width, table);
    header(ui, t, &cols, width);
    let estimate = r.estimate.filter(|_| sh.config.price_check.show_estimate);
    let band = estimate.map(|e| (e.low_ex, e.high_ex));
    for (i, s) in rows.iter().take(MAX_ROWS).enumerate() {
        ui.push_id(i, |ui| row(ui, sh, t, r, s, &cols, band));
    }
    if rows.len() > MAX_ROWS {
        ui.label(
            RichText::new(format!("+{}", rows.len() - MAX_ROWS))
                .size(12.0)
                .color(skin().text_faint),
        );
    }
    let clicked = more_row(ui, sh, t, r);
    ui.add_space(6.0);
    ui.label(
        RichText::new(t.listing_disclaimer)
            .size(12.0)
            .italics()
            .color(skin().text_faint),
    );
    clicked
}

/// "Show 10 more": the rest of the found listings, fetched only on request (one
/// trade request, no new search).
fn more_row(ui: &mut Ui, sh: &Shared, t: &Tr, r: &ValuationResult) -> bool {
    let left = r.more_count();
    let s = &sh.session;
    if left == 0 || s.phase != Phase::Ready {
        return false;
    }
    let mut clicked = false;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if s.more_loading {
            ui.add(egui::Spinner::new().size(13.0).color(accent()));
            ui.label(RichText::new(t.more_loading).size(12.0).color(skin().text_dim));
            return;
        }
        // One fetch, and the button says so.
        let label = format!("{} · {}", fmt1(t.more_fmt, left.min(10)), fmt1(t.req_cost_fmt, 1));
        clicked = ui
            .add(egui::Button::new(RichText::new(label).size(12.5)))
            .on_hover_text(t.more_tip)
            .clicked();
        if let Some(e) = &s.more_error {
            let text = super::error_text(t, e).unwrap_or_else(|| e.to_string());
            ui.label(RichText::new(text).size(12.0).color(DANGER));
        }
    });
    clicked
}

fn header(ui: &mut Ui, t: &Tr, c: &Cols, width: f32) {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 20.0), Sense::hover());
    resp.on_hover_text(t.sorted_by_price);
    let p = ui.painter();
    let y = rect.center().y;
    let f = semibold(11.0);
    let col = skin().text_faint;
    // Prices are sorted ascending: the arrow sits on the price column.
    p.text(
        pos2(rect.left() + 8.0, y),
        Align2::LEFT_CENTER,
        format!("{} ↑", t.col_price.to_uppercase()),
        f.clone(),
        col,
    );
    p.text(
        pos2(rect.left() + c.seller_x, y),
        Align2::LEFT_CENTER,
        t.col_seller.to_uppercase(),
        f.clone(),
        col,
    );
    p.text(
        pos2(rect.left() + c.ilvl_right, y),
        Align2::RIGHT_CENTER,
        t.col_ilvl.to_uppercase(),
        f.clone(),
        col,
    );
    if c.table != Table::Compact {
        p.text(
            pos2(rect.left() + c.sim_x, y),
            Align2::LEFT_CENTER,
            t.col_match.to_uppercase(),
            f.clone(),
            col,
        );
    }
    p.text(
        pos2(rect.left() + c.age_right, y),
        Align2::RIGHT_CENTER,
        t.col_listed.to_uppercase(),
        f,
        col,
    );
}

#[allow(clippy::too_many_arguments)]
fn row(ui: &mut Ui, sh: &Shared, t: &Tr, r: &ValuationResult, s: &ScoredListing, c: &Cols, band: Option<(f64, f64)>) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    let excluded = s.excluded.is_some();
    // The estimate range is in roll-adjusted terms.
    let in_band = band.is_some_and(|(lo, hi)| s.adjusted_ex >= lo && s.adjusted_ex <= hi) && !excluded;
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    if h > 0.0 {
        p.rect_filled(rect, CornerRadius::same(R_SM), skin().bg3.gamma_multiply(h));
    }
    // Rows inside the estimate range get a slim neon marker.
    if in_band {
        let m = Rect::from_min_size(pos2(rect.left(), rect.top() + 6.0), vec2(2.0, rect.height() - 12.0));
        gradient_rect(p, m, 1, 0.9);
    }
    let alpha = if excluded { 0.42 } else { 1.0 };
    let y = rect.center().y;
    let x0 = rect.left();

    // Price: amount right-aligned in its column, currency icon in a fixed slot, as listed.
    let price = s.listing.price;
    p.text(
        pos2(x0 + c.price_right, y),
        Align2::RIGHT_CENTER,
        value(price.amount),
        semibold(13.5),
        skin().text.gamma_multiply(alpha),
    );
    let icon = Rect::from_center_size(pos2(x0 + c.icon_x + 9.0, y), vec2(20.0, 20.0));
    currency_icon(p, icon, price.currency);

    let ilvl = s.listing.item_level.map_or_else(|| "—".to_owned(), |l| l.to_string());
    p.text(
        pos2(x0 + c.ilvl_right, y),
        Align2::RIGHT_CENTER,
        ilvl,
        regular(12.5),
        skin().text_dim.gamma_multiply(alpha),
    );
    {
        // Seller account: the name truncates with "…", the #discriminator always stays.
        let seller = &s.listing.seller;
        let (name, tag) = seller.split_once('#').map_or((seller.as_str(), ""), |(n, d)| (n, d));
        let tag_g = (!tag.is_empty()).then(|| {
            p.layout_no_wrap(
                format!("#{tag}"),
                regular(11.0),
                skin().text_faint.gamma_multiply(alpha),
            )
        });
        let tag_w = tag_g.as_ref().map_or(0.0, |g| g.size().x);
        let mut job = LayoutJob::single_section(
            name.to_owned(),
            TextFormat {
                font_id: regular(12.0),
                color: skin().text_dim.gamma_multiply(alpha),
                ..Default::default()
            },
        );
        job.wrap = TextWrapping::truncate_at_width((c.seller_w - tag_w).max(28.0));
        let name_g = ui.fonts_mut(|f| f.layout_job(job));
        let name_w = name_g.size().x;
        p.galley(
            pos2(x0 + c.seller_x, y - name_g.size().y / 2.0),
            name_g,
            skin().text_dim,
        );
        if let Some(g) = tag_g {
            p.galley(
                pos2(x0 + c.seller_x + name_w, y - g.size().y / 2.0 + 0.5),
                g,
                skin().text_faint,
            );
        }
    }
    if c.table != Table::Compact {
        // Similarity bar.
        let bar = Rect::from_min_size(pos2(x0 + c.sim_x, y - 2.0), vec2(c.sim_w - 36.0, 4.0));
        p.rect_filled(bar, CornerRadius::same(2), skin().bg4);
        let mut fill = bar;
        fill.set_width(bar.width() * s.similarity.score.clamp(0.0, 1.0));
        p.rect_filled(
            fill,
            CornerRadius::same(2),
            score_color(s.similarity.score).gamma_multiply(alpha),
        );
        p.text(
            pos2(x0 + c.sim_x + c.sim_w, y),
            Align2::RIGHT_CENTER,
            format!("{:.0}%", s.similarity.score * 100.0),
            regular(12.0),
            skin().text_dim.gamma_multiply(alpha),
        );
    }

    // Listed ago.
    p.text(
        pos2(x0 + c.age_right, y),
        Align2::RIGHT_CENTER,
        age(t, s.listing.indexed_hours_ago),
        regular(12.0),
        skin().text_dim.gamma_multiply(alpha),
    );

    row_actions(ui, resp, sh, t, r, s);
}

/// Details on hover; a click opens the seller's matching offers.
fn row_actions(ui: &Ui, resp: egui::Response, sh: &Shared, t: &Tr, r: &ValuationResult, s: &ScoredListing) {
    smooth_tooltip(ui, &resp, 340.0, |ui| tooltip(ui, sh, t, r, s));
    // Click: that seller's matching offers on the trade site (no per-listing URLs exist).
    if resp.clicked()
        && let (Some(f), Some(item)) = (sh.session.filters.as_ref(), sh.session.item.as_ref())
    {
        let link = valtrix_pricecheck::trade_url::build_for_seller(
            f,
            item,
            data_lang(sh.config.general.language),
            &sh.config.price_check.league,
            &s.listing.seller,
        );
        if let Err(e) = open::that(&link.url) {
            tracing::warn!("open trade link: {e}");
        }
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
}

/// Prices in words ("142 exalted"), as Exiled Exchange 2 lists them.
fn minimal_table(ui: &mut Ui, sh: &Shared, t: &Tr, r: &ValuationResult, rows: &[&ScoredListing]) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let w = ui.available_width();
        let (ilvl_x, age_x, seller_x) = (w * 0.36, w * 0.46, w * 0.62);
        let (head, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
        resp.on_hover_text(format!("{}\n{}", t.sorted_by_price, t.listing_disclaimer));
        let y = head.center().y;
        for (x, text, align) in [
            (8.0, t.col_price, Align2::LEFT_CENTER),
            (ilvl_x, t.col_ilvl, Align2::CENTER_CENTER),
            (age_x, t.col_listed, Align2::LEFT_CENTER),
            (seller_x, t.col_seller, Align2::LEFT_CENTER),
        ] {
            ui.painter()
                .text(pos2(head.left() + x, y), align, text, semibold(13.0), skin().text);
        }
        for (i, s) in rows.iter().take(MAX_ROWS).enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click());
            let p = ui.painter();
            if resp.hovered() {
                p.rect_filled(rect, CornerRadius::ZERO, skin().bg4);
            } else if i % 2 == 0 {
                p.rect_filled(rect, CornerRadius::ZERO, skin().bg3.gamma_multiply(0.75));
            }
            let dim = if s.excluded.is_some() { 0.5 } else { 1.0 };
            let (text, faint) = (skin().text.gamma_multiply(dim), skin().text_dim.gamma_multiply(dim));
            let at = |x: f32| pos2(rect.left() + x, rect.center().y);
            let price = s.listing.price;
            let words = format!("{} {}", value(price.amount), price.currency.trade_id());
            p.text(at(8.0), Align2::LEFT_CENTER, words, semibold(13.5), text);
            let level = s.listing.item_level.map_or_else(|| "—".to_owned(), |l| l.to_string());
            p.text(at(ilvl_x), Align2::CENTER_CENTER, level, regular(13.5), text);
            let listed = age(t, s.listing.indexed_hours_ago);
            p.text(at(age_x), Align2::LEFT_CENTER, listed, regular(13.5), faint);
            let mut job = LayoutJob::simple_singleline(s.listing.seller.clone(), regular(13.5), faint);
            job.wrap = TextWrapping::truncate_at_width(w - seller_x - 6.0);
            let g = ui.fonts_mut(|f| f.layout_job(job));
            ui.painter()
                .galley(at(seller_x) - vec2(0.0, g.size().y / 2.0), g, faint);
            row_actions(ui, resp, sh, t, r, s);
        }
    });
}

/// Framed table with ruled rows; with a currency chosen, other prices are converted to it.
fn game_table(ui: &mut Ui, sh: &Shared, t: &Tr, r: &ValuationResult, rows: &[&ScoredListing], unit: Option<Currency>) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let w = ui.available_width();
        // Centres of the narrow columns; the price ends at its icon.
        let (price_x, ilvl_x, quality_x, seller_x) = (84.0, 146.0, 186.0, 212.0);
        let seller_w = w - 62.0 - seller_x;
        let rule = Stroke::new(1.0, skin().border_soft);
        let (head, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::hover());
        resp.on_hover_text(format!("{}\n{}", t.sorted_by_price, t.listing_disclaimer));
        let p = ui.painter();
        p.rect_filled(head, CornerRadius::ZERO, skin().bg4);
        let price = format!("↑ {}", t.col_price);
        for (x, text, align) in [
            (price_x + 20.0, price.as_str(), Align2::RIGHT_CENTER),
            (ilvl_x, t.col_ilvl, Align2::CENTER_CENTER),
            (quality_x, "Q%", Align2::CENTER_CENTER),
            (seller_x, t.col_seller, Align2::LEFT_CENTER),
            (w - 10.0, t.col_listed, Align2::RIGHT_CENTER),
        ] {
            p.text(
                pos2(head.left() + x, head.center().y),
                align,
                text,
                semibold(13.0),
                skin().text,
            );
        }
        for (i, s) in rows.iter().take(MAX_ROWS).enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 29.0), Sense::click());
            let p = ui.painter();
            let fill = match (resp.hovered(), i % 2) {
                (true, _) => skin().bg4,
                (_, 0) => skin().bg3,
                _ => skin().bg2,
            };
            p.rect_filled(rect, CornerRadius::ZERO, fill);
            p.hline(rect.x_range(), rect.bottom() - 0.5, rule);
            let at = |x: f32| pos2(rect.left() + x, rect.center().y);
            let link = Rect::from_center_size(at(17.0), vec2(11.0, 11.0));
            let faint = if resp.hovered() { accent() } else { skin().text_faint };
            paint_icon(p, link, Icon::External, faint);
            let listed = s.listing.price;
            let (amount, currency) = match unit.filter(|u| *u != listed.currency) {
                Some(u) => {
                    let v = r.rates.from_exalted(s.price_ex, u);
                    (format!("≈{}", value(if v >= 100.0 { v.round() } else { v })), u)
                }
                None => (value(listed.amount), listed.currency),
            };
            p.text(
                at(price_x),
                Align2::RIGHT_CENTER,
                format!("{amount} ×"),
                semibold(14.0),
                skin().text,
            );
            currency_icon(
                p,
                Rect::from_center_size(at(price_x + 14.0), vec2(20.0, 20.0)),
                currency,
            );
            let level = s.listing.item_level.map_or_else(|| "—".to_owned(), |l| l.to_string());
            p.text(at(ilvl_x), Align2::CENTER_CENTER, level, regular(13.5), skin().text_dim);
            let quality = format!("{}%", s.listing.quality);
            p.text(
                at(quality_x),
                Align2::CENTER_CENTER,
                quality,
                regular(13.5),
                skin().text_dim,
            );
            let mut job = LayoutJob::simple_singleline(s.listing.seller.clone(), regular(13.5), skin().text_dim);
            job.wrap = TextWrapping::truncate_at_width(seller_w);
            let g = ui.fonts_mut(|f| f.layout_job(job));
            let p = ui.painter();
            p.galley(at(seller_x) - vec2(0.0, g.size().y / 2.0), g, skin().text_dim);
            let ago = age(t, s.listing.indexed_hours_ago);
            p.text(at(w - 10.0), Align2::RIGHT_CENTER, ago, regular(13.5), skin().text_dim);
            row_actions(ui, resp, sh, t, r, s);
        }
    });
}

/// What the listing is and how its modifiers differ from the checked item's.
fn tooltip(ui: &mut Ui, sh: &Shared, t: &Tr, r: &ValuationResult, s: &ScoredListing) {
    let lang = data_lang(sh.config.general.language);
    let l = &s.listing;
    let estimates = !game_look();
    ui.set_width(330.0);
    ui.spacing_mut().item_spacing.y = 4.0;
    tip_row(
        ui,
        // In the colour of its rarity, as the game writes an item's name.
        sb(crate::game_text::name(&l.base_type), 14.0).color(match l.frame_type {
            Some(0) => RARITY_NORMAL,
            Some(1) => RARITY_MAGIC,
            Some(2) => RARITY_RARE,
            Some(3) => RARITY_UNIQUE,
            _ => skin().text,
        }),
        |ui| {
            let (icon, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            currency_icon(ui.painter(), icon, l.price.currency);
            ui.label(sb(value(l.price.amount), 15.0).color(skin().text));
        },
    );
    let level = l
        .item_level
        .map(|v| format!("{} {v} · ", t.col_ilvl))
        .unwrap_or_default();
    let about = format!("{level}{} · {}", l.seller, age(t, l.indexed_hours_ago));
    tip_row(ui, RichText::new(about).size(12.0).color(skin().text_dim), |ui| {
        let unit = price_currency(sh, r);
        if l.price.currency != unit {
            let v = r.rates.from_exalted(s.price_ex, unit);
            let v = if v >= 100.0 { v.round() } else { v };
            let worth = format!("≈ {} {}", value(v), unit.short());
            ui.label(RichText::new(worth).size(12.0).color(skin().text_faint));
        }
    });
    if estimates {
        let mut like = format!("{} {:.0}%", t.col_match, s.similarity.score * 100.0);
        if let Some(ex) = s.excluded {
            like.push_str(" · ");
            like.push_str(match ex {
                Exclusion::LowSimilarity => t.excl_low_similarity,
                Exclusion::SellerCap => t.excl_seller_cap,
                Exclusion::Outlier => t.excl_outlier,
            });
        }
        ui.label(RichText::new(like).size(12.0).color(score_color(s.similarity.score)));
    }
    ui.separator();
    tip_row(
        ui,
        RichText::new(t.listing_stats_header)
            .size(12.0)
            .color(skin().text_faint),
        |ui| {
            ui.label(RichText::new(t.tip_diff).size(12.0).color(skin().text_faint));
        },
    );
    let ours: &[_] = sh.session.filters.as_ref().map_or(&[], |f| &f.stats);
    let line = |st: &ListingStat| {
        let en = match st.ends {
            Some((a, b)) => st.template.replacen('#', &value(a), 1).replacen('#', &value(b), 1),
            None => st.template.replacen('#', &value(st.value), 1),
        };
        mod_text(&st.template, &en, lang)
    };
    // The item's own order: what both have with the difference, what only yours has …
    for f in ours {
        let Some(own) = f.item_value else {
            continue;
        };
        let (text, color, diff, mark) = match l.stat(&f.template) {
            Some(st) => {
                let d = ((st.value - own) * 10.0).round() / 10.0;
                let (diff, mark) = if d > 0.0 {
                    (format!("+{}", value(d)), OK)
                } else if d < 0.0 {
                    (format!("−{}", value(-d)), ORANGE)
                } else {
                    ("=".to_owned(), skin().text_faint)
                };
                (line(st), skin().text, diff, mark)
            }
            None => (
                mod_text(&f.template, &f.text, lang),
                skin().text_faint,
                t.tip_absent.to_owned(),
                DANGER,
            ),
        };
        tip_row(ui, RichText::new(text).size(12.5).color(color), |ui| {
            ui.label(RichText::new(diff).size(12.5).color(mark));
        });
    }
    // … and what only the listing has.
    for st in &l.stats {
        if ours.iter().any(|f| f.item_value.is_some() && f.template == st.template) {
            continue;
        }
        tip_row(ui, RichText::new(line(st)).size(12.5).color(skin().text_dim), |ui| {
            ui.label(RichText::new(t.tip_extra).size(12.5).color(skin().text_faint));
        });
    }
    ui.separator();
    ui.label(RichText::new(t.listing_open_hint).size(11.5).color(skin().text_faint));
}

/// Wrapping text on the left, a short value at the right edge on its first line.
fn tip_row(ui: &mut Ui, left: RichText, right: impl FnOnce(&mut Ui)) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        right(ui);
        ui.add_space(6.0);
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.add(egui::Label::new(left).wrap());
        });
    });
}
