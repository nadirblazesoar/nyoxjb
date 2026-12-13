// free signals: https://194-242-56-10.sslip.io/m/gh
//! Overlay window host.
//!
//! The overlay is a *deferred* viewport: it repaints on its own, so it keeps working
//! when the hub window is minimized. It is frameless, always on top, has no taskbar
//! entry and is created without activation so the game keeps keyboard focus.
//!
//! The window is created again for every check (a closed overlay is not kept). A new
//! window shows as a blank white rectangle until its first frame is painted, so its
//! first frames are drawn off-screen ([`OFF_SCREEN`]) and it is moved into place once
//! painted at its final size. It is also created hidden and shown after its first frame:
//! winit shows a new window at Windows' default spot *before* it applies the position,
//! which flashed the blank window on screen.
//!
//! The window opens where the card is expected to fit (the tallest card of its kind so
//! far) and is as tall as its content: it grows downwards as the listings come in, and
//! its top edge stays where it opened.

use egui::{
    Context, CornerRadius, Frame, Key, Margin, ScrollArea, Stroke, Ui, ViewportBuilder, ViewportCommand, ViewportId,
    pos2, vec2,
};

use valtrix_core::config::OverlayStyle;

use crate::card::{self, CardAction};
use crate::i18n::tr;
use crate::shared::{Shared, SharedRef, lock};
use crate::theme::*;

/// Where a new overlay window draws its first frames.
const OFF_SCREEN: egui::Pos2 = pos2(-32000.0, -32000.0);

pub fn overlay_id() -> ViewportId {
    ViewportId::from_hash_of("valtrix-overlay")
}

/// Call every root pass; keeps the overlay viewport alive while it is open.
pub fn show(ctx: &Context, shared: &SharedRef) {
    let (open, pos, size, staged) = {
        let sh = lock(shared);
        let pos = if sh.overlay.staged.is_some() {
            OFF_SCREEN
        } else {
            sh.overlay.pos
        };
        (sh.overlay.open, pos, sh.overlay.size, sh.overlay.staged.is_some())
    };
    if !open {
        return;
    }
    let builder = ViewportBuilder::default()
        .with_title("Valtrix — Price Check")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false)
        .with_has_shadow(false)
        .with_active(false)
        .with_visible(false) // shown by its first frame, see `overlay_ui`
        .with_position(pos)
        .with_inner_size(size);
    let shared = shared.clone();
    ctx.show_viewport_deferred(overlay_id(), builder, move |ui, _class| {
        overlay_ui(ui, &shared);
    });
    if staged {
        // A hidden window gets no paint events: ask for its first frame.
        ctx.request_repaint_of(overlay_id());
    }
}

fn overlay_ui(ui: &mut Ui, shared: &SharedRef) {
    let ctx = ui.ctx().clone();
    let mut sh = lock(shared);
    sh.poll();
    if !sh.overlay.open {
        return;
    }
    let t = tr(sh.config.general.language);
    crate::game_text::set_lang(sh.config.general.language);
    // Every style but the detailed one is flat: no glow, gradients or rarity light.
    let style = sh.config.overlay.style;
    let compact = style != OverlayStyle::Detailed;
    // The game-like card brings its own colours and type, for the price check only.
    let game = style == OverlayStyle::Game && sh.craft_peek.is_none();
    let caps = matches!(style, OverlayStyle::Minimal | OverlayStyle::Game) && sh.craft_peek.is_none();
    let _flat = FlatScope::new(compact);
    let _game = GameScope::new(game);
    let _square = SquareScope::new(caps);
    if caps {
        *ui.visuals_mut() = visuals();
        for font in ui.style_mut().text_styles.values_mut() {
            *font = regular(font.size);
        }
    }

    if ctx.input(|i| i.key_pressed(Key::Escape) || i.viewport().close_requested()) {
        close(&ctx, &mut sh);
        return;
    }

    // The hub holds the hotkeys: wake it when the game comes to the front or leaves it.
    if wants_escape(&sh) != sh.overlay.esc_taken {
        ctx.request_repaint_of(ViewportId::ROOT);
    }

    if clicked_outside(&ctx, &mut sh) || peek_ended(&ctx, &mut sh) {
        close(&ctx, &mut sh);
        return;
    }

    #[cfg(debug_assertions)]
    if std::env::var("VALTRIX_DEV_DEBUG").is_ok_and(|v| v == "1") {
        ctx.global_style_mut(|s| {
            s.debug.show_expand_width = true;
            s.debug.show_widget_hits = false;
        });
    }

    let width = sh.config.overlay.width;
    let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
    // The work area was measured in unzoomed points; viewport positions use zoomed ones.
    let native = ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0);
    let z = native / ctx.pixels_per_point().max(0.1);
    let work = sh
        .overlay
        .work
        .map(|w| egui::Rect::from_min_max((w.min.to_vec2() * z).to_pos2(), (w.max.to_vec2() * z).to_pos2()))
        .unwrap_or_else(|| egui::Rect::from_min_size(egui::Pos2::ZERO, monitor))
        .shrink(8.0);
    let accent = match &sh.craft_peek {
        Some(item) => crate::pages::craft::assist::peek_color(item),
        None => rarity_color(sh.session.item.as_ref().and_then(|i| i.rarity.as_ref())),
    };

    // Fade + settle each time the overlay opens (eased, ~0.22 s).
    let open_t = (sh.overlay.shown_at.elapsed().as_secs_f32() / 0.22).min(1.0);
    if sh.overlay.staged.is_some() {
        // Off-screen first frames: laid out and measured, but painted fully transparent,
        // so moving the window into place shows nothing until the fade-in starts.
        ui.multiply_opacity(0.0);
        ctx.request_repaint();
    } else if open_t < 1.0 {
        ui.multiply_opacity(egui::emath::easing::cubic_out(open_t));
        ctx.request_repaint();
    }

    let mut actions = Vec::new();
    let mut content_h = 0.0;
    let mut header_h = 0.0;
    let (top_margin, bottom_margin) = (14.0, 12.0);
    // Never taller than the space between the overlay's top and the bottom of the work area.
    let mut max_h = (work.bottom() - sh.overlay.pos.y).max(260.0);
    if crate::devshot::tall() {
        max_h = 4000.0; // dev screenshots: whole card without scrolling
    }
    let frame = Frame::new()
        .fill(skin().bg1)
        .stroke(Stroke::new(1.0, skin().border))
        .corner_radius(CornerRadius::same(match style {
            OverlayStyle::Detailed => R_LG,
            _ if caps => 3,
            _ => R_SM,
        }))
        .inner_margin(Margin {
            left: 16,
            right: 8, // the scroll gutter (8 px) completes the 16 px right margin
            top: top_margin as i8,
            bottom: bottom_margin as i8,
        })
        .show(ui, |ui| {
            ui.set_width(width - 26.0);
            // Fixed title bar; everything below scrolls.
            let top = ui.cursor().min.y;
            ui.scope(|ui| {
                ui.set_max_width(width - 34.0);
                card::header(ui, &mut sh, t, &mut actions);
            });
            ui.add_space(6.0);
            header_h = ui.cursor().min.y - top;
            let out = ScrollArea::vertical()
                .max_height((max_h - top_margin - bottom_margin - header_h).max(120.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.set_max_width(width - 34.0);
                    // The crafting assistant's item, or the price check.
                    if let Some(item) = sh.craft_peek.clone() {
                        let lang = sh.config.general.language;
                        let s = crate::pages::craft::strings::ct(lang);
                        if crate::pages::craft::assist::peek_card(ui, s, lang, &item) {
                            actions.push(CardAction::Craft);
                        }
                    } else {
                        actions.extend(card::show(ui, &mut sh, t));
                    }
                });
            // The window clips the scroll area, so measure the content, not the area.
            content_h = out.content_size.y;
        });

    // Item rarity as a neon strip on the top edge (tapered, no hard corners) with a
    // wide soft aura falling into the card.
    let r = frame.response.rect;
    let edge = egui::Rect::from_min_max(pos2(r.left() + 10.0, r.top()), pos2(r.right() - 10.0, r.top() + 2.0));
    let p = ui.painter();
    if !flat() {
        // Toned-down rarity light: soft aura, rim on the border, bright strip on top.
        aura(
            p,
            egui::Rect::from_min_max(
                pos2(r.left() + 1.0, r.top() + 1.0),
                pos2(r.right() - 1.0, r.top() + 90.0),
            ),
            accent,
            90.0,
            0.06,
            R_LG as f32 - 1.0,
        );
        rim_light(p, r, R_LG as f32, accent, skin().border, 40.0, 0.6);
        light_bar(p, edge, accent, accent, 0.0, 11.0, 0.8);
    }

    // Remember where the user dragged it (used when the overlay is pinned).
    if sh.overlay.staged.is_none()
        && let Some(outer) = ctx.input(|i| i.viewport().outer_rect)
    {
        sh.overlay.pos = outer.min;
    }

    // Fit the window to the content height.
    let full_h = content_h + header_h + top_margin + bottom_margin + 2.0;
    let wanted = vec2(width, full_h.min(max_h).ceil());
    let resized = (wanted - sh.overlay.size).length() > 1.0;
    if resized {
        sh.overlay.size = wanted;
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(wanted));
    }

    // The next card of this kind opens where this height fits.
    if sh.overlay.staged.is_none() && settled(&sh) && !crate::devshot::tall() {
        sh.record_height(full_h.min(work.height()));
    }

    // Off-screen until a frame has been painted at the final size, then into place
    // (the fade-in starts there).
    if let Some(frames) = sh.overlay.staged {
        if frames == 0 {
            // Applied after this frame is painted; the window is off-screen by now.
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        }
        if (frames >= 2 && !resized) || frames >= 12 {
            sh.overlay.staged = None;
            sh.overlay.shown_at = std::time::Instant::now();
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(sh.overlay.pos));
        } else {
            sh.overlay.staged = Some(frames + 1);
        }
        ctx.request_repaint();
        ctx.request_repaint_of(ViewportId::ROOT);
    }

    for a in actions {
        match a {
            CardAction::Close => close(&ctx, &mut sh),
            CardAction::TogglePin => sh.overlay.pinned = !sh.overlay.pinned,
            CardAction::StartDrag => {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            CardAction::Settings => {
                // The card stays: the settings change it live.
                sh.settings_request = true;
                ctx.request_repaint_of(ViewportId::ROOT);
            }
            CardAction::Craft => {
                // The hub picks the request up and comes to the front.
                sh.craft_request = sh.last_text.clone();
                close(&ctx, &mut sh);
            }
        }
    }
}

/// Esc belongs to the overlay while it is over the game. A pinned one stays open during
/// play, so the game keeps its Esc; a focused one gets the key as any window does.
pub fn wants_escape(sh: &Shared) -> bool {
    sh.overlay.open && !sh.overlay.pinned && valtrix_platform::window::game_is_foreground()
}

/// A mouse press anywhere outside the overlay (in the game, on the desktop) closes it,
/// unless it is pinned. Polled while the overlay is open; the overlay never takes focus,
/// so focus events cannot be used.
fn clicked_outside(ctx: &Context, sh: &mut Shared) -> bool {
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
    let down = valtrix_platform::window::mouse_button_down();
    let pressed = down && !sh.overlay.mouse_was_down;
    sh.overlay.mouse_was_down = down;
    // Developer screenshots: a click somewhere else on the PC must not close the card
    // before its picture is taken.
    if !pressed
        || sh.overlay.pinned
        || sh.preview
        || std::env::var_os("VALTRIX_DEV_SHOT").is_some()
        || sh.overlay.shown_at.elapsed() < std::time::Duration::from_millis(200)
    {
        return false;
    }
    cursor_on_card(ctx) == Some(false)
}

/// Whether the cursor is over the overlay window (`None`: not known).
fn cursor_on_card(ctx: &Context) -> Option<bool> {
    let (x, y) = valtrix_platform::window::cursor_pos()?;
    let outer = ctx.input(|i| i.viewport().outer_rect)?;
    let ppp = ctx.pixels_per_point().max(0.1);
    Some(outer.expand(2.0).contains(pos2(x as f32 / ppp, y as f32 / ppp)))
}

/// A hotkey's modifier held this long after the press is a hold: letting it go closes
/// the overlay. Let go sooner, it was a plain press and the overlay stays.
const HOLD: std::time::Duration = std::time::Duration::from_millis(400);

/// The overlay was opened with the hotkey's modifier held (`OverlayState::peek`) and the
/// modifier is let go now. The cursor on the overlay keeps it: the user came to work
/// with it. Polled like [`clicked_outside`], no hooks.
fn peek_ended(ctx: &Context, sh: &mut Shared) -> bool {
    let Some((pressed, [ctrl, alt, shift])) = sh.overlay.peek else {
        return false;
    };
    let on_card = sh.overlay.staged.is_none() && cursor_on_card(ctx) == Some(true);
    if sh.overlay.pinned || sh.preview || on_card {
        sh.overlay.peek = None;
        return false;
    }
    if valtrix_platform::window::modifiers_held(ctrl, alt, shift) {
        return false;
    }
    sh.overlay.peek = None;
    pressed.elapsed() >= HOLD
}

/// The card has its final shape (result, error or "not supported" shown).
fn settled(sh: &Shared) -> bool {
    use valtrix_pricecheck::session::Phase;
    sh.overlay.error.is_some()
        || sh.craft_peek.is_some()
        || match sh.session.phase {
            Phase::Ready | Phase::Failed(_) => true,
            Phase::Unsupported => !matches!(card::exchange::quote(sh), card::exchange::Quote::Loading),
            _ => false,
        }
}

fn close(ctx: &Context, sh: &mut Shared) {
    sh.overlay.open = false;
    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    ctx.request_repaint_of(ViewportId::ROOT);
}
