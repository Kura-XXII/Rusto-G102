use crate::config::{AppConfig, RgbEffectKind};
use crate::hidpp::features::DeviceCapabilities;
use crate::hidpp::worker::IncompatibleMouseInfo;
use crate::ui::components::{card, fluent_chip, pill, real_g102_preview, toggle_switch, MouseTextures};
use crate::ui::theme::AppPalette;
use egui::{pos2, vec2, Color32, RichText, Sense, Stroke, Ui};

pub struct ControlsAction {
    pub apply_rgb: bool,
    pub apply_dpi: Option<u16>,
    pub apply_polling_rate: Option<u16>,
    pub open_add_dpi_dialog: bool,
    pub config_changed: bool,
}

/// **Customisation** page ordered cleanly:
/// 1. RGB Lighting
/// 2. Sensitivity (DPI)
/// 3. Polling Rate (Hz)
pub fn render(
    ui: &mut Ui,
    p: AppPalette,
    cfg: &mut AppConfig,
    hex_input: &mut String,
    textures: &MouseTextures,
    caps: Option<&DeviceCapabilities>,
    incompatible: Option<&IncompatibleMouseInfo>,
    selected_speed_idx: &mut usize,
) -> ControlsAction {
    let mut act = ControlsAction {
        apply_rgb: false,
        apply_dpi: None,
        apply_polling_rate: None,
        open_add_dpi_dialog: false,
        config_changed: false,
    };

    let time = ui.input(|i| i.time);
    let g102_connected = caps.is_some();
    let (min_dpi, max_dpi, step) = match caps {
        Some(dev) => (dev.min_dpi, dev.max_dpi, dev.dpi_step.max(1)),
        None => (200, 8000, 50),
    };

    ui.heading(
        RichText::new("Device Tuning")
            .size(26.0)
            .strong()
            .color(p.text_primary),
    );
    ui.add_space(10.0);

    if !g102_connected {
        card(ui, p, |ui| {
            ui.horizontal(|ui| {
                pill(
                    ui,
                    "Locked",
                    p.warning,
                    Color32::from_rgba_unmultiplied(252, 225, 0, 28),
                );
                let msg = if let Some(bad) = incompatible {
                    format!(
                        "Your mouse ({}) is not a Logitech G102, so it is not compatible. Controls are locked.",
                        bad.name
                    )
                } else {
                    "No Logitech G102 detected. Controls are locked until a Logitech G102 is connected.".into()
                };
                ui.label(RichText::new(msg).color(p.text_primary));
            });
        });
        ui.add_space(12.0);
    }

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 250.0).max(360.0));

            ui.add_enabled_ui(g102_connected, |ui| {
                // 1. RGB LIGHTING (first!)
                // 1. RGB LIGHTING
                card(ui, p, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("RGB Lighting")
                                .size(16.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if toggle_switch(ui, p, &mut cfg.rgb.enabled).changed() {
                                act.apply_rgb = true;
                                act.config_changed = true;
                            }
                        });
                    });

                    let effects = caps
                        .map(|c| c.supported_rgb_effects.clone())
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| {
                            vec![
                                RgbEffectKind::Off,
                                RgbEffectKind::Static,
                                RgbEffectKind::Breathing,
                                RgbEffectKind::ColorCycle,
                                RgbEffectKind::ColorWave,
                            ]
                        });

                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        for ef in effects {
                            let sel = cfg.rgb.effect == ef;
                            if fluent_chip(ui, p, ef.label(), sel).clicked() && !sel {
                                cfg.rgb.effect = ef;
                                act.apply_rgb = true;
                                act.config_changed = true;
                            }
                        }
                    });
                });

                let supports_color = matches!(
                    cfg.rgb.effect,
                    RgbEffectKind::Static | RgbEffectKind::Breathing
                );

                // Custom Color Code (own Settings-style card)
                ui.add_space(8.0);
                card(ui, p, |ui| {
                    ui.add_enabled_ui(cfg.rgb.enabled && supports_color, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Custom Color Code")
                                    .size(14.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(
                                            egui::TextEdit::singleline(hex_input)
                                                .desired_width(86.0),
                                        )
                                        .changed()
                                        && cfg.rgb.set_hex(hex_input)
                                    {
                                        act.apply_rgb = true;
                                        act.config_changed = true;
                                    }
                                    let mut rgb_arr = [cfg.rgb.r, cfg.rgb.g, cfg.rgb.b];
                                    if ui.color_edit_button_srgb(&mut rgb_arr).changed() {
                                        cfg.rgb.r = rgb_arr[0];
                                        cfg.rgb.g = rgb_arr[1];
                                        cfg.rgb.b = rgb_arr[2];
                                        *hex_input = cfg.rgb.hex();
                                        act.apply_rgb = true;
                                        act.config_changed = true;
                                    }
                                },
                            );
                        });
                    });
                });

                // R / G / B (own Settings-style card)
                ui.add_space(8.0);
                card(ui, p, |ui| {
                    ui.add_enabled_ui(cfg.rgb.enabled && supports_color, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("RGB")
                                    .size(14.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(egui::DragValue::new(&mut cfg.rgb.b).range(0..=255))
                                        .changed()
                                    {
                                        *hex_input = cfg.rgb.hex();
                                        act.apply_rgb = true;
                                        act.config_changed = true;
                                    }
                                    ui.label("B");
                                    ui.add_space(8.0);
                                    if ui
                                        .add(egui::DragValue::new(&mut cfg.rgb.g).range(0..=255))
                                        .changed()
                                    {
                                        *hex_input = cfg.rgb.hex();
                                        act.apply_rgb = true;
                                        act.config_changed = true;
                                    }
                                    ui.label("G");
                                    ui.add_space(8.0);
                                    if ui
                                        .add(egui::DragValue::new(&mut cfg.rgb.r).range(0..=255))
                                        .changed()
                                    {
                                        *hex_input = cfg.rgb.hex();
                                        act.apply_rgb = true;
                                        act.config_changed = true;
                                    }
                                    ui.label("R");
                                },
                            );
                        });
                    });
                });

                // Brightness & Speed (own Settings-style card)
                ui.add_space(8.0);
                card(ui, p, |ui| {
                    ui.add_enabled_ui(
                        cfg.rgb.enabled && cfg.rgb.effect != RgbEffectKind::Off,
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Brightness")
                                        .size(14.0)
                                        .strong()
                                        .color(p.text_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!("{}%", cfg.rgb.brightness))
                                                .size(12.5)
                                                .color(p.text_secondary),
                                        );
                                    },
                                );
                            });
                            ui.add_space(4.0);
                            if ui
                                .add(egui::Slider::new(&mut cfg.rgb.brightness, 1..=100).suffix("%"))
                                .changed()
                            {
                                act.apply_rgb = true;
                                act.config_changed = true;
                            }

                            let supports_speed = matches!(
                                cfg.rgb.effect,
                                RgbEffectKind::Breathing
                                    | RgbEffectKind::ColorCycle
                                    | RgbEffectKind::Spectrum
                                    | RgbEffectKind::ColorWave
                            );
                            if supports_speed {
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Speed Period")
                                            .size(13.0)
                                            .strong()
                                            .color(p.text_primary),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format!("{} ms", cfg.rgb.period_ms))
                                                    .size(12.0)
                                                    .color(p.text_secondary),
                                            );
                                        },
                                    );
                                });
                                ui.add_space(4.0);
                                if ui
                                    .add(
                                        egui::Slider::new(&mut cfg.rgb.period_ms, 1000..=8000)
                                            .suffix(" ms"),
                                    )
                                    .changed()
                                {
                                    act.apply_rgb = true;
                                    act.config_changed = true;
                                }
                            }
                        },
                    );
                });

                ui.add_space(12.0);

                // 2. SENSITIVITY / DPI (second!)
                card(ui, p, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Sensitivity (DPI)")
                                .size(16.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if cfg.dpi_speeds.len() < 6
                                && fluent_chip(ui, p, "+ Add DPI", false).clicked()
                            {
                                act.open_add_dpi_dialog = true;
                            }
                        });
                    });

                    if cfg.dpi_speeds.is_empty() {
                        cfg.dpi_speeds = vec![400, 800, 1600, 3200];
                    }
                    if *selected_speed_idx >= cfg.dpi_speeds.len() {
                        *selected_speed_idx = 0;
                    }
                    let active_dpi = caps.and_then(|c| c.current_dpi).unwrap_or(cfg.active_dpi);

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 24.0;
                        for (idx, &dpi_val) in cfg.dpi_speeds.iter().enumerate() {
                            let is_active = dpi_val == active_dpi;
                            let is_default = idx == cfg.default_dpi_index;
                            let is_selected = idx == *selected_speed_idx;

                            let color = if is_active {
                                p.text_primary
                            } else if is_default {
                                p.text_primary
                            } else {
                                p.text_secondary
                            };

                            let (rect, resp) =
                                ui.allocate_exact_size(vec2(60.0, 34.0), Sense::click());
                            if g102_connected && resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if g102_connected && resp.clicked() {
                                *selected_speed_idx = idx;
                                cfg.active_dpi = dpi_val.clamp(min_dpi, max_dpi);
                                act.apply_dpi = Some(cfg.active_dpi);
                                act.config_changed = true;
                            }

                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                format!("{dpi_val}"),
                                egui::FontId::proportional(22.0),
                                color,
                            );

                            if is_active {
                                let y = rect.bottom() - 2.0;
                                ui.painter().line_segment(
                                    [pos2(rect.left() + 4.0, y), pos2(rect.right() - 4.0, y)],
                                    Stroke::new(2.5_f32, p.text_primary),
                                );
                            } else if is_selected {
                                let y = rect.bottom() - 2.0;
                                ui.painter().line_segment(
                                    [pos2(rect.left() + 10.0, y), pos2(rect.right() - 10.0, y)],
                                    Stroke::new(1.5_f32, p.text_secondary),
                                );
                            }
                        }
                    });

                    ui.add_space(10.0);
                    let idx = *selected_speed_idx;
                    let mut val = cfg.dpi_speeds[idx].clamp(min_dpi, max_dpi);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("DPI {}", idx + 1))
                                .size(13.0)
                                .color(p.text_secondary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if cfg.dpi_speeds.len() > 1
                                && fluent_chip(ui, p, "Remove", false).clicked()
                            {
                                cfg.dpi_speeds.remove(idx);
                                if cfg.default_dpi_index >= cfg.dpi_speeds.len() {
                                    cfg.default_dpi_index = 0;
                                }
                                if *selected_speed_idx >= cfg.dpi_speeds.len() {
                                    *selected_speed_idx = cfg.dpi_speeds.len() - 1;
                                }
                                act.config_changed = true;
                            }
                            ui.add_space(6.0);
                            if fluent_chip(
                                ui,
                                p,
                                if cfg.default_dpi_index == idx {
                                    "Default"
                                } else {
                                    "Set Default"
                                },
                                cfg.default_dpi_index == idx,
                            )
                            .clicked()
                            {
                                cfg.default_dpi_index = idx;
                                act.config_changed = true;
                            }
                        });
                    });
                    if ui
                        .add(
                            egui::Slider::new(&mut val, min_dpi..=max_dpi)
                                .step_by(f64::from(step))
                                .suffix(" DPI"),
                        )
                        .changed()
                    {
                        cfg.dpi_speeds[idx] = val;
                        cfg.active_dpi = val;
                        act.apply_dpi = Some(val);
                        act.config_changed = true;
                    }
                });

                ui.add_space(12.0);

                // 3. POLLING RATE / REPORT RATE (Hz) (third!)
                card(ui, p, |ui| {
                    ui.label(
                        RichText::new("Polling Rate (Hz)")
                            .size(16.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.label(
                        RichText::new(
                            "How often your mouse reports movement to the PC (1000 Hz = 1 ms response).",
                        )
                        .size(12.0)
                        .color(p.text_secondary),
                    );
                    ui.add_space(10.0);

                    let rates = caps
                        .map(|c| c.supported_polling_rates.clone())
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| vec![125, 250, 500, 1000]);
                    let active_hz = caps
                        .and_then(|c| c.current_polling_rate)
                        .unwrap_or(cfg.polling_rate_hz);

                    ui.horizontal(|ui| {
                        for hz in rates {
                            let selected = hz == active_hz;
                            if fluent_chip(ui, p, &format!("{hz} Hz"), selected).clicked()
                                && !selected
                            {
                                cfg.polling_rate_hz = hz;
                                act.apply_polling_rate = Some(hz);
                                act.config_changed = true;
                            }
                        }
                    });
                });
            });
        });

        ui.add_space(14.0);

        ui.vertical(|ui| {
            card(ui, p, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("LIVE PREVIEW")
                            .size(11.0)
                            .color(p.text_secondary),
                    );
                    ui.add_space(8.0);
                    if g102_connected {
                        real_g102_preview(
                            ui,
                            textures,
                            cfg.effective_shell_color(),
                            true,
                            Some(&cfg.rgb),
                            time,
                            egui::vec2(204.0, 272.0),
                        );
                    } else {
                        ui.add_space(40.0);
                        ui.label(
                            RichText::new("No Logitech G102 detected")
                                .size(12.5)
                                .color(p.text_secondary),
                        );
                        ui.add_space(40.0);
                    }

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(if cfg.rgb.enabled {
                            format!("{}  •  {}", cfg.rgb.effect.label(), cfg.rgb.hex())
                        } else {
                            "Lighting Off".into()
                        })
                        .size(12.0)
                        .color(p.text_secondary),
                    );
                });
            });
        });
    });

    act
}
