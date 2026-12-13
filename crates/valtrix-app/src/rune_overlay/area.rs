// free signals: https://194-242-56-10.sslip.io/m/gh
//! Choosing by hand where the rewards are looked for: a box drawn over the game.

use egui::{
    Color32, CornerRadius, CursorIcon, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, ViewportBuilder,
    ViewportCommand, ViewportId, pos2, vec2,
};
use valtrix_core::config::Language;

use super::OFF_SCREEN;
use crate::pages::expedition::strings::et;
use crate::theme::*;

const TITLE: &str = "Valtrix — Expedition area";
/// Smallest side of the box, as a share of the game window.
const MIN: f32 = 0.05;

pub fn id() -> ViewportId {
    ViewportId::from_hash_of("valtrix-runes-area")
}

pub struct Picker {
    /// The game window in screen pixels.
    game: Rect,
    /// The box in shares of the window.
    area: Option<Rect>,
    from: Option<Pos2>,
    /// Frames drawn off-screen so far.
    staged: Option<u8>,
}

pub enum Picked {
    Area([f32; 4]),
    Cancelled,
}

impl Picker {
    pub fn new(game: Rect, area: Option<[f32; 4]>) -> Self {
        Self {
            game,
            area: area.map(|[l, t, r, b]| Rect::from_min_max(pos2(l, t), pos2(r, b))),
            from: None,
            staged: Some(0),
        }
    }

    pub fn builder(&self, ppp: f32) -> ViewportBuilder {
        ViewportBuilder::default()
            .with_title(TITLE)
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_has_shadow(false)
            .with_visible(false) // shown by its first frame
            .with_position(if self.staged() { OFF_SCREEN } else { self.game.min / ppp })
            .with_inner_size(self.game.size() / ppp)
    }

    pub fn staged(&self) -> bool {
        self.staged.is_some()
    }

    /// Draws the box; `Some` when the user is done.
    pub fn ui(&mut self, ui: &mut Ui, lang: Language) -> Option<Picked> {
        let ctx = ui.ctx().clone();
        let full = ctx.content_rect();
        let resp = ui.interact(full, ui.scope_id().with("area"), Sense::drag());
        ctx.set_cursor_icon(CursorIcon::Crosshair);
        let share = |p: Pos2| {
            pos2(
                ((p.x - full.left()) / full.width()).clamp(0.0, 1.0),
                ((p.y - full.top()) / full.height()).clamp(0.0, 1.0),
            )
        };
        if resp.drag_started() {
            self.from = ctx.input(|i| i.pointer.press_origin()).map(share);
        }
        if let (Some(a), Some(b)) = (self.from, resp.interact_pointer_pos().map(share)) {
            self.area = Some(Rect::from_two_pos(a, b));
        }
        if resp.drag_stopped() {
            self.from = None;
        }
        let good = self.area.filter(|r| r.width() >= MIN && r.height() >= MIN);

        let p = ui.painter();
        let dim = Color32::from_black_alpha(150);
        let on_screen = |v: Pos2| full.min + v.to_vec2() * full.size();
        if let Some(r) = self
            .area
            .map(|r| Rect::from_min_max(on_screen(r.min), on_screen(r.max)))
        {
            for part in [
                Rect::from_min_max(full.min, pos2(full.right(), r.top())),
                Rect::from_min_max(pos2(full.left(), r.bottom()), full.max),
                Rect::from_min_max(pos2(full.left(), r.top()), r.left_bottom()),
                Rect::from_min_max(r.right_top(), pos2(full.right(), r.bottom())),
            ] {
                p.rect_filled(part, CornerRadius::ZERO, dim);
            }
            // Clicks fall through a window where nothing is drawn.
            p.rect_filled(r, CornerRadius::ZERO, Color32::from_black_alpha(2));
            let color = if good.is_some() { OK } else { WARN };
            p.rect_stroke(r, CornerRadius::ZERO, Stroke::new(2.0, color), StrokeKind::Outside);
        } else {
            p.rect_filled(full, CornerRadius::ZERO, dim);
        }
        let s = et(lang);
        let k = (full.height() / 1080.0).max(0.8);
        let title = p.layout(
            s.area_hint.to_owned(),
            semibold(20.0 * k),
            Color32::WHITE,
            full.width() * 0.6,
        );
        let keys = p.layout_no_wrap(s.area_keys.to_owned(), FontId::proportional(15.0 * k), skin().text_dim);
        let below = title.size().y + 8.0 * k;
        let size = vec2(title.size().x.max(keys.size().x), below + keys.size().y);
        let c = full.center_top() + vec2(0.0, 40.0 * k);
        let plate = Rect::from_min_size(c - vec2(size.x / 2.0, 0.0), size).expand2(vec2(20.0, 14.0) * k);
        p.rect_filled(plate, CornerRadius::same(R_MD), skin().bg1.gamma_multiply(0.96));
        p.galley(c - vec2(title.size().x / 2.0, 0.0), title, Color32::WHITE);
        p.galley(c + vec2(-keys.size().x / 2.0, below), keys, skin().text_dim);

        if let Some(n) = self.staged {
            if n == 0 {
                valtrix_platform::window::remove_frame(TITLE);
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            }
            self.staged = (n < 2).then_some(n + 1);
            if self.staged.is_none() {
                let ppp = ctx.pixels_per_point().max(0.1);
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(self.game.min / ppp));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            ctx.request_repaint();
            ctx.request_repaint_of(ViewportId::ROOT);
            return None;
        }
        let (enter, esc, closed) = ctx.input(|i| {
            (
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::Escape),
                i.viewport().close_requested(),
            )
        });
        match good {
            _ if esc || closed => Some(Picked::Cancelled),
            Some(r) if enter => Some(Picked::Area([r.left(), r.top(), r.right(), r.bottom()])),
            _ => None,
        }
    }
}
