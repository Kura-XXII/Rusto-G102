use crate::config::{RgbConfig, RgbEffectKind, ShellColor};
use crate::ui::theme::AppPalette;
use egui::{
    pos2, vec2, Color32, ColorImage, Rect, Response, RichText, Rounding, Sense, Stroke,
    TextureHandle, TextureOptions, Ui,
};

const G102_BLACK_PNG: &[u8] = include_bytes!("../../assets/g102_black.png");
const G102_WHITE_PNG: &[u8] = include_bytes!("../../assets/g102_white.png");
const G102_BLUE_PNG: &[u8] = include_bytes!("../../assets/g102_blue.png");
const G102_BLACK_MASK_PNG: &[u8] = include_bytes!("../../assets/g102_black_mask.png");
const G102_WHITE_MASK_PNG: &[u8] = include_bytes!("../../assets/g102_white_mask.png");
const G102_BLUE_MASK_PNG: &[u8] = include_bytes!("../../assets/g102_blue_mask.png");

pub struct MouseTextures {
    loaded_color: Option<ShellColor>,
    shell_tex: Option<TextureHandle>,
    mask_tex: Option<TextureHandle>,
}

impl MouseTextures {
    pub fn empty() -> Self {
        Self {
            loaded_color: None,
            shell_tex: None,
            mask_tex: None,
        }
    }

    /// Loads only the active shell color (cuts texture RAM by ~66% while open).
    pub fn ensure_loaded(&mut self, ctx: &egui::Context, color: ShellColor) {
        if self.loaded_color == Some(color) && self.shell_tex.is_some() {
            return;
        }
        let (name_s, bytes_s, name_m, bytes_m) = match color {
            ShellColor::Black => ("g102_black", G102_BLACK_PNG, "g102_black_mask", G102_BLACK_MASK_PNG),
            ShellColor::White => ("g102_white", G102_WHITE_PNG, "g102_white_mask", G102_WHITE_MASK_PNG),
            ShellColor::Blue => ("g102_blue", G102_BLUE_PNG, "g102_blue_mask", G102_BLUE_MASK_PNG),
        };
        self.shell_tex = decode_png_texture(ctx, name_s, bytes_s);
        self.mask_tex = decode_png_texture(ctx, name_m, bytes_m);
        self.loaded_color = Some(color);
    }

    /// Frees decoded mouse textures completely while hidden in the system tray.
    pub fn clear(&mut self) {
        if self.loaded_color.is_some() || self.shell_tex.is_some() || self.mask_tex.is_some() {
            self.loaded_color = None;
            self.shell_tex = None;
            self.mask_tex = None;
        }
    }

    pub fn shell(&self, _color: ShellColor) -> Option<&TextureHandle> {
        self.shell_tex.as_ref()
    }

    pub fn mask(&self, _color: ShellColor) -> Option<&TextureHandle> {
        self.mask_tex.as_ref()
    }
}

fn decode_png_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let pixels = img.into_raw();
    let color_img = ColorImage::from_rgba_unmultiplied(size, &pixels);
    Some(ctx.load_texture(name, color_img, TextureOptions::LINEAR))
}

pub fn card(ui: &mut Ui, p: AppPalette, add_contents: impl FnOnce(&mut Ui)) {
    egui::Frame::none()
        .fill(p.card_bg)
        .stroke(Stroke::new(1.0_f32, p.card_border))
        .rounding(Rounding::same(10.0_f32))
        .inner_margin(egui::Margin::same(18.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

/// Smooth rounded pill/chip button with crisp Microsoft Store / Windows 11 hover animation.
pub fn fluent_chip(ui: &mut Ui, p: AppPalette, label: &str, selected: bool) -> Response {
    let text_w = ui.fonts(|f| {
        f.layout_no_wrap(
            label.to_owned(),
            egui::FontId::proportional(13.0),
            p.text_primary,
        )
        .size()
        .x
    });
    let (desired_w, desired_h) = ((text_w + 24.0).max(52.0), 30.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(desired_w, desired_h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.14);
    let sel_t = ui.ctx().animate_bool_with_time(resp.id.with("sel"), selected, 0.16);
    let press_t = ui.ctx().animate_bool_with_time(resp.id.with("press"), resp.is_pointer_button_down_on(), 0.07);

    let (base_bg, sel_bg, border_base, border_sel, fg) = if p.is_dark {
        (
            Color32::from_rgb(52, 52, 52),
            Color32::from_rgb(92, 92, 92),
            Color32::from_rgb(72, 72, 72),
            Color32::from_rgb(132, 132, 132),
            p.text_primary,
        )
    } else {
        (
            Color32::from_rgb(245, 245, 245),
            Color32::from_rgb(208, 208, 208),
            Color32::from_rgb(218, 218, 218),
            Color32::from_rgb(160, 160, 160),
            p.text_primary,
        )
    };

    let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
        Color32::from_rgb(
            (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
            (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
            (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        )
    };

    let mut bg = lerp_c(base_bg, sel_bg, sel_t);
    if !selected && hover_t > 0.01 {
        let hover_target = if p.is_dark {
            Color32::from_rgb(66, 66, 66)
        } else {
            Color32::from_rgb(232, 232, 232)
        };
        bg = lerp_c(bg, hover_target, hover_t);
    }
    if press_t > 0.01 {
        let press_target = if p.is_dark {
            Color32::from_rgb(130, 130, 130)
        } else {
            Color32::from_rgb(185, 185, 185)
        };
        bg = lerp_c(bg, press_target, press_t * 0.35);
    }

    let draw_rect = rect.shrink(press_t * 1.4);
    let border = lerp_c(border_base, border_sel, sel_t.max(hover_t * 0.6));
    let rounding = Rounding::same(99.0_f32);
    ui.painter().rect_filled(draw_rect, rounding, bg);
    ui.painter()
        .rect_stroke(draw_rect, rounding, Stroke::new(1.0_f32, border));
    ui.painter().text(
        draw_rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(13.0),
        fg,
    );
    resp
}

/// Smooth rounded neutral grey action button with Fluent hover feedback (used for Reset & Exit).
pub fn neutral_button(ui: &mut Ui, p: AppPalette, label: &str) -> Response {
    let min_w = (label.len() as f32 * 8.2 + 34.0).max(88.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(min_w, 34.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.14);
    let press_t = ui.ctx().animate_bool_with_time(resp.id.with("p"), resp.is_pointer_button_down_on(), 0.07);
    let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
        Color32::from_rgb(
            (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
            (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
            (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        )
    };

    let bg_hover = if p.is_dark {
        Color32::from_rgb(68, 68, 68)
    } else {
        Color32::from_rgb(230, 230, 230)
    };
    let bg = lerp_c(p.btn_bg, bg_hover, hover_t);
    let border_hover = if p.is_dark {
        Color32::from_rgb(108, 108, 108)
    } else {
        Color32::from_rgb(175, 175, 175)
    };
    let bg = if press_t > 0.01 {
        let press_target = if p.is_dark {
            Color32::from_rgb(110, 110, 110)
        } else {
            Color32::from_rgb(195, 195, 195)
        };
        lerp_c(bg, press_target, press_t * 0.4)
    } else {
        bg
    };
    let draw_rect = rect.shrink(press_t * 1.4);
    let border = lerp_c(p.btn_border, border_hover, hover_t);

    let rounding = Rounding::same(99.0_f32);
    ui.painter().rect_filled(draw_rect, rounding, bg);
    ui.painter()
        .rect_stroke(draw_rect, rounding, Stroke::new(1.0_f32, border));
    ui.painter().text(
        draw_rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(13.0),
        p.text_primary,
    );
    resp
}

pub fn pill(ui: &mut Ui, text: &str, fg: Color32, _bg: Color32) {
    ui.label(RichText::new(text).color(fg).size(12.0).strong());
}

/// Clean borderless pulsing status text (no pill circle or border; text pulses smoothly).
pub fn status_pill_pulse(ui: &mut Ui, text: &str, fg: Color32, _bg: Color32) {
    let t = ui.input(|i| i.time);
    let pulse = ((t * 3.8).sin() * 0.5 + 0.5) as f32;
    let alpha = (255.0 * (0.18 + 0.82 * pulse)).clamp(46.0, 255.0) as u8;
    let text_fg = Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), alpha);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    ui.label(RichText::new(text).color(text_fg).size(12.0).strong());
}

pub fn toggle_switch(ui: &mut Ui, p: AppPalette, on: &mut bool) -> Response {
    let desired_size = vec2(44.0, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let how_on = ui.ctx().animate_bool_with_time(response.id, *on, 0.14);
    let hover_t = ui.ctx().animate_bool_with_time(response.id.with("h"), response.hovered(), 0.12);
    let press_t = ui.ctx().animate_bool_with_time(response.id.with("p"), response.is_pointer_button_down_on(), 0.08);
    let (off_c, on_c) = if p.is_dark {
        (Color32::from_rgb(64, 64, 64), Color32::from_rgb(148, 148, 148))
    } else {
        (Color32::from_rgb(196, 196, 196), Color32::from_rgb(92, 92, 92))
    };
    let mut bg = Color32::from_rgb(
        (off_c.r() as f32 + (on_c.r() as f32 - off_c.r() as f32) * how_on) as u8,
        (off_c.g() as f32 + (on_c.g() as f32 - off_c.g() as f32) * how_on) as u8,
        (off_c.b() as f32 + (on_c.b() as f32 - off_c.b() as f32) * how_on) as u8,
    );
    if hover_t > 0.01 {
        let boost = if p.is_dark { 18.0 } else { -14.0 } * hover_t;
        bg = Color32::from_rgb(
            (bg.r() as f32 + boost).clamp(0.0, 255.0) as u8,
            (bg.g() as f32 + boost).clamp(0.0, 255.0) as u8,
            (bg.b() as f32 + boost).clamp(0.0, 255.0) as u8,
        );
    }
    let radius = rect.height() * 0.5;
    ui.painter().rect_filled(rect, Rounding::same(radius), bg);
    let circle_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
    let center = pos2(circle_x, rect.center().y);
    let knob = if *on && p.is_dark {
        Color32::from_rgb(20, 20, 20)
    } else {
        Color32::WHITE
    };
    let knob_r = (radius - 3.8) + hover_t * 0.7 - press_t * 0.4;
    ui.painter().circle_filled(center, knob_r, knob);
    response
}

fn compute_glow_color(connected: bool, rgb: Option<&RgbConfig>, time_sec: f64) -> Color32 {
    match rgb {
        Some(cfg) if connected && cfg.enabled && cfg.effect != RgbEffectKind::Off => {
            let phase = (time_sec * 1000.0 / f64::from(cfg.period_ms.max(1000)))
                * std::f64::consts::TAU;
            match cfg.effect {
                RgbEffectKind::Static => {
                    let (r, g, b) = cfg.scaled_rgb();
                    Color32::from_rgb(r, g, b)
                }
                RgbEffectKind::Breathing => {
                    let pulse = (0.18 + 0.82 * ((phase.sin() + 1.0) * 0.5)) as f32;
                    let (r, g, b) = cfg.scaled_rgb();
                    Color32::from_rgb(
                        (r as f32 * pulse) as u8,
                        (g as f32 * pulse) as u8,
                        (b as f32 * pulse) as u8,
                    )
                }
                RgbEffectKind::ColorCycle | RgbEffectKind::Spectrum | RgbEffectKind::ColorWave => {
                    let hue = ((time_sec * 1000.0 / f64::from(cfg.period_ms.max(1000))) % 1.0)
                        as f32;
                    let hsv = egui::ecolor::Hsva::new(
                        hue,
                        0.92,
                        (f32::from(cfg.brightness.clamp(10, 100))) / 100.0,
                        1.0,
                    );
                    Color32::from(hsv)
                }
                RgbEffectKind::Off => Color32::TRANSPARENT,
            }
        }
        _ => Color32::TRANSPARENT,
    }
}

pub fn real_g102_preview(
    ui: &mut Ui,
    textures: &MouseTextures,
    shell: ShellColor,
    connected: bool,
    rgb: Option<&RgbConfig>,
    time_sec: f64,
    size: egui::Vec2,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

    let glow = compute_glow_color(connected, rgb, time_sec);

    if let Some(mask_tex) = textures.mask(shell) {
        let mask_tint = if glow != Color32::TRANSPARENT {
            glow
        } else {
            Color32::from_rgba_unmultiplied(120, 120, 120, 90)
        };
        painter.image(mask_tex.id(), rect, uv, mask_tint);
    }

    if let Some(shell_tex) = textures.shell(shell) {
        let tint = if connected {
            Color32::WHITE
        } else {
            Color32::WHITE
        };
        painter.image(shell_tex.id(), rect, uv, tint);
    }
}

pub fn data_row(ui: &mut Ui, p: AppPalette, key: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).color(p.text_secondary).size(13.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .color(p.text_primary)
                    .strong()
                    .size(13.0),
            );
        });
    });
}

/// Unified Fluent 2 modal dialog with dimmed backdrop, rounded card, and clean header.
pub fn fluent_modal_shell(
    ctx: &egui::Context,
    p: AppPalette,
    id: &str,
    title: &str,
    width: f32,
    body: impl FnOnce(&mut Ui),
) {
    let ease = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::new("active_modal_ease")))
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);

    let screen = ctx.screen_rect();
    let scrim_max = if p.is_dark { 120.0 } else { 56.0 };
    let scrim = Color32::from_rgba_unmultiplied(0, 0, 0, (scrim_max * ease) as u8);
    egui::Area::new(egui::Id::new(format!("{id}_scrim")))
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, Rounding::ZERO, scrim);
        });

    let y_offset = (1.0 - ease) * 12.0;
    egui::Area::new(egui::Id::new(id))
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, y_offset))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_opacity(ease);
            egui::Frame::none()
                .fill(p.card_bg)
                .stroke(Stroke::new(1.0_f32, p.card_border))
                .rounding(Rounding::same(12.0_f32))
                .inner_margin(egui::Margin::symmetric(22.0, 20.0))
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.label(
                        RichText::new(title)
                            .size(17.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(8.0);
                    let div_rect = ui.allocate_space(vec2(ui.available_width(), 1.0)).1;
                    ui.painter().rect_filled(div_rect, Rounding::ZERO, p.card_border);
                    ui.add_space(10.0);
                    body(ui);
                });
        });
}
