use crate::config::{RgbConfig, RgbEffectKind};
use crate::hidpp::features::DeviceCapabilities;
use crate::ui::components::{card, mouse_preview, pill, toggle_switch};
use crate::ui::theme::AppPalette;
use egui::{Color32, RichText, Ui};

pub struct RgbAction {
    pub apply: bool,
}

pub fn render(
    ui: &mut Ui,
    p: AppPalette,
    rgb: &mut RgbConfig,
    hex_input: &mut String,
    caps: Option<&DeviceCapabilities>,
) -> RgbAction {
    let mut changed = false;
    let time = ui.input(|i| i.time);

    ui.heading(RichText::new("RGB Lighting").size(26.0).strong().color(p.text_primary));
    ui.add_space(10.0);

    let Some(dev) = caps else {
        card(ui, p, |ui| {
            ui.label(
                RichText::new("No Logitech mouse connected")
                    .size(16.0)
                    .strong()
                    .color(p.text_primary),
            );
            ui.label(
                RichText::new("Connect a compatible Logitech RGB gaming mouse to configure lighting.")
                    .color(p.text_secondary),
            );
        });
        return RgbAction { apply: false };
    };

    if !dev.has_rgb_control {
        card(ui, p, |ui| {
            pill(
                ui,
                "Hardware Limitation",
                p.warning,
                Color32::from_rgba_unmultiplied(252, 225, 0, 28),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("{} does not support RGB lighting", dev.model_name))
                    .size(18.0)
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Neither HID++ 0x8070 (ColorLEDEffects) nor 0x8071 (RGBEffects) was reported by this device.",
                )
                .color(p.text_secondary),
            );
        });
        return RgbAction { apply: false };
    }

    let effects: Vec<RgbEffectKind> = if dev.supported_rgb_effects.is_empty() {
        vec![RgbEffectKind::Off, RgbEffectKind::Static]
    } else {
        dev.supported_rgb_effects.clone()
    };

    if !effects.contains(&rgb.effect) {
        rgb.effect = effects[0];
    }

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 220.0).max(320.0));
            card(ui, p, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Enable RGB Lighting")
                            .size(16.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if toggle_switch(ui, p, &mut rgb.enabled).changed() {
                            changed = true;
                        }
                    });
                });

                ui.add_space(14.0);
                ui.label(RichText::new("LIGHTING EFFECT").size(11.0).color(p.text_secondary));
                ui.add_space(4.0);

                ui.horizontal_wrapped(|ui| {
                    for &ef in &effects {
                        let selected = rgb.effect == ef;
                        let resp = ui.selectable_label(selected, RichText::new(ef.label()).strong());
                        if resp.clicked() && !selected {
                            rgb.effect = ef;
                            changed = true;
                        }
                    }
                });

                ui.add_space(14.0);
                let supports_color =
                    matches!(rgb.effect, RgbEffectKind::Static | RgbEffectKind::Breathing);
                ui.add_enabled_ui(rgb.enabled && supports_color, |ui| {
                    ui.label(RichText::new("COLOR PICKER").size(11.0).color(p.text_secondary));
                    ui.add_space(4.0);
                    let mut color = [rgb.r, rgb.g, rgb.b];
                    ui.horizontal(|ui| {
                        if ui.color_edit_button_srgb(&mut color).changed() {
                            rgb.r = color[0];
                            rgb.g = color[1];
                            rgb.b = color[2];
                            *hex_input = rgb.hex();
                            changed = true;
                        }
                        ui.label("HEX:");
                        let hex_resp = ui.add(
                            egui::TextEdit::singleline(hex_input)
                                .desired_width(90.0)
                                .hint_text("#00B8FF"),
                        );
                        if hex_resp.changed() && rgb.set_hex(hex_input) {
                            changed = true;
                        }
                    });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("R");
                        if ui.add(egui::DragValue::new(&mut rgb.r).range(0..=255)).changed() {
                            *hex_input = rgb.hex();
                            changed = true;
                        }
                        ui.label("G");
                        if ui.add(egui::DragValue::new(&mut rgb.g).range(0..=255)).changed() {
                            *hex_input = rgb.hex();
                            changed = true;
                        }
                        ui.label("B");
                        if ui.add(egui::DragValue::new(&mut rgb.b).range(0..=255)).changed() {
                            *hex_input = rgb.hex();
                            changed = true;
                        }
                    });
                });

                ui.add_space(14.0);
                ui.add_enabled_ui(rgb.enabled && rgb.effect != RgbEffectKind::Off, |ui| {
                    ui.label(
                        RichText::new(format!("BRIGHTNESS — {}%", rgb.brightness))
                            .size(11.0)
                            .color(p.text_secondary),
                    );
                    if ui
                        .add(egui::Slider::new(&mut rgb.brightness, 1..=100).suffix("%"))
                        .changed()
                    {
                        changed = true;
                    }

                    let supports_speed = matches!(
                        rgb.effect,
                        RgbEffectKind::Breathing
                            | RgbEffectKind::ColorCycle
                            | RgbEffectKind::Spectrum
                            | RgbEffectKind::ColorWave
                    );
                    if supports_speed {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!("EFFECT PERIOD (SPEED) — {} ms", rgb.period_ms))
                                .size(11.0)
                                .color(p.text_secondary),
                        );
                        if ui
                            .add(egui::Slider::new(&mut rgb.period_ms, 1000..=16000).suffix(" ms"))
                            .changed()
                        {
                            changed = true;
                        }
                    }
                });

                if !dev.rgb_zones.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(format!(
                            "Detected zones: {}",
                            dev.rgb_zones
                                .iter()
                                .map(|z| z.location_name.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                        .size(12.0)
                        .color(p.text_secondary),
                    );
                }
            });
        });

        ui.add_space(12.0);

        ui.vertical(|ui| {
            card(ui, p, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("LIVE PREVIEW")
                            .size(11.0)
                            .color(p.text_secondary),
                    );
                    ui.add_space(8.0);
                    mouse_preview(
                        ui,
                        p,
                        Some(&dev.model_name),
                        true,
                        Some(rgb),
                        time,
                        egui::vec2(168.0, 240.0),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(if rgb.enabled {
                            format!("{}  •  {}", rgb.effect.label(), rgb.hex())
                        } else {
                            "Lighting Disabled".into()
                        })
                        .size(12.5)
                        .color(p.text_secondary),
                    );
                });
            });
        });
    });

    RgbAction { apply: changed }
}
