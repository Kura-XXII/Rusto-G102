use crate::config::AppConfig;
use crate::hidpp::features::DeviceCapabilities;
use crate::hidpp::worker::IncompatibleMouseInfo;
use crate::ui::components::{card, data_row, real_g102_preview, status_pill_pulse, MouseTextures};
use crate::ui::theme::AppPalette;
use egui::{Color32, RichText, Ui};

pub fn render(
    ui: &mut Ui,
    p: AppPalette,
    cfg: &mut AppConfig,
    textures: &MouseTextures,
    caps: Option<&DeviceCapabilities>,
    incompatible: Option<&IncompatibleMouseInfo>,
    ghub_running: bool,
    _last_status: &str,
    _on_shell_changed: &mut bool,
) {
    let time = ui.input(|i| i.time);

    // Rescan button removed: automatic background scan detects new/swapped mice every 2s.
    ui.horizontal(|ui| {
        ui.heading(RichText::new("Dashboard").size(26.0).strong().color(p.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ghub_running {
                status_pill_pulse(
                    ui,
                    "G HUB Detected",
                    p.warning,
                    Color32::from_rgba_unmultiplied(252, 225, 0, 28),
                );
            }
        });
    });

    ui.add_space(10.0);

    card(ui, p, |ui| {
        ui.horizontal(|ui| {
            if caps.is_some() {
                ui.vertical(|ui| {
                    real_g102_preview(
                        ui,
                        textures,
                        cfg.effective_shell_color(),
                        true,
                        if caps.map(|c| c.has_rgb_control).unwrap_or(false) {
                            Some(&cfg.rgb)
                        } else {
                            None
                        },
                        time,
                        egui::vec2(174.0, 232.0),
                    );
                });

                ui.add_space(24.0);
            }

            ui.vertical(|ui| {
                if let Some(dev) = caps {
                    ui.horizontal(|ui| {
                        status_pill_pulse(
                            ui,
                            "Connected",
                            p.success,
                            Color32::from_rgba_unmultiplied(108, 203, 95, 28),
                        );
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(&dev.model_name)
                            .size(24.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    if let Some(fw) = dev.firmware_version.as_deref() {
                        ui.label(
                            RichText::new(format!("Firmware {fw}"))
                                .color(p.text_secondary)
                                .size(12.5),
                        );
                    }
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("CURRENT DPI")
                                    .size(11.0)
                                    .color(p.text_secondary),
                            );
                            let dpi_text = dev
                                .current_dpi
                                .map(|d| format!("{d}"))
                                .unwrap_or_else(|| "—".into());
                            ui.label(
                                RichText::new(dpi_text)
                                    .size(34.0)
                                    .strong()
                                    .color(p.accent),
                            );
                        });
                        ui.add_space(36.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("DPI RANGE")
                                    .size(11.0)
                                    .color(p.text_secondary),
                            );
                            ui.label(
                                RichText::new(format!("{} – {}", dev.min_dpi, dev.max_dpi))
                                    .size(18.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                        });
                        ui.add_space(36.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("LIGHTING")
                                    .size(11.0)
                                    .color(p.text_secondary),
                            );
                            let rgb_text = if !dev.has_rgb_control {
                                "Not Supported".to_string()
                            } else if cfg.rgb.enabled {
                                format!("{} ({})", cfg.rgb.effect.label(), cfg.rgb.hex())
                            } else {
                                "Off".to_string()
                            };
                            ui.label(
                                RichText::new(rgb_text)
                                    .size(16.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                        });
                    });
                } else if let Some(bad) = incompatible {
                    status_pill_pulse(
                        ui,
                        "Incompatible Mouse",
                        p.warning,
                        Color32::from_rgba_unmultiplied(252, 225, 0, 28),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Incompatible Mouse Detected")
                            .size(22.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!(
                            "Detected {} (VID 0x{:04X}, PID 0x{:04X}). Rusto G102 only supports Logitech G102.",
                            bad.name, bad.vid, bad.pid
                        ))
                        .color(p.text_secondary),
                    );
                } else {
                    status_pill_pulse(
                        ui,
                        "Disconnected",
                        p.danger,
                        Color32::from_rgba_unmultiplied(255, 153, 164, 28),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("No Logitech G102 Detected")
                            .size(22.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Plug in a Logitech G102 mouse.",
                        )
                        .color(p.text_secondary),
                    );
                }
            });
        });
    });

    ui.add_space(12.0);

    if let Some(dev) = caps {
        card(ui, p, |ui| {
            ui.label(
                RichText::new("G102 Device Data")
                    .size(16.0)
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(8.0);

            let max_hz = dev.supported_polling_rates.iter().copied().max().unwrap_or(1000);
            let min_ms = if max_hz > 0 { 1000 / max_hz } else { 1 };
            let min_hz = dev.supported_polling_rates.iter().copied().min().unwrap_or(125);
            let max_ms = if min_hz > 0 { 1000 / min_hz } else { 8 };
            let rates_list = if dev.supported_polling_rates.is_empty() {
                "Unavailable".to_string()
            } else {
                dev.supported_polling_rates
                    .iter()
                    .map(|hz| format!("{hz} Hz"))
                    .collect::<Vec<_>>()
                    .join("  /  ")
            };
            let effects_list = if dev.supported_rgb_effects.is_empty() {
                "None".to_string()
            } else {
                dev.supported_rgb_effects
                    .iter()
                    .map(|e| e.label())
                    .collect::<Vec<_>>()
                    .join(", ")
            };

            data_row(ui, p, "Model", &dev.model_name);
            data_row(
                ui,
                p,
                "USB Vendor / Product ID",
                &format!("0x046D : 0x{:04X}", dev.pid),
            );
            data_row(
                ui,
                p,
                "Firmware Version",
                dev.firmware_version.as_deref().unwrap_or("Unavailable"),
            );
            data_row(
                ui,
                p,
                "HID++ Device Index",
                &format!("0x{:02X}", dev.device_index),
            );
            data_row(
                ui,
                p,
                "Sensor DPI Range",
                &format!("{} – {} DPI (step {} DPI)", dev.min_dpi, dev.max_dpi, dev.dpi_step),
            );
            data_row(
                ui,
                p,
                "Response Time Range",
                &format!("{min_ms} ms (min) – {max_ms} ms (max)"),
            );
            data_row(ui, p, "Max Polling Rate", &format!("{max_hz} Hz"));
            data_row(ui, p, "Supported Polling Rates", &rates_list);
            data_row(ui, p, "Physical Buttons", &format!("{}", dev.button_count));
            data_row(ui, p, "RGB Technology", dev.rgb_engine.label());
            data_row(ui, p, "Supported RGB Effects", &effects_list);
            data_row(
                ui,
                p,
                "Adjustable DPI (0x2201)",
                if dev.has_dpi_control {
                    "Supported"
                } else {
                    "Not Supported"
                },
            );
            data_row(
                ui,
                p,
                "Adjustable Report Rate (0x8060)",
                if dev.has_report_rate {
                    "Supported"
                } else {
                    "Not Supported"
                },
            );
            data_row(
                ui,
                p,
                "Onboard Memory Profiles (0x8100)",
                if dev.has_onboard_profiles {
                    "Supported"
                } else {
                    "Not Supported"
                },
            );
            data_row(
                ui,
                p,
                "Mouse Button Spy (0x8110)",
                if dev.has_button_spy {
                    "Supported"
                } else {
                    "Not Supported"
                },
            );
            data_row(
                ui,
                p,
                "HID++ Features Count",
                &format!("{} features", dev.raw_features.len()),
            );
            let feature_list = dev
                .raw_features
                .iter()
                .map(|f| format!("0x{f:04X}"))
                .collect::<Vec<_>>()
                .join(", ");
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("Features: {feature_list}"))
                    .size(11.5)
                    .color(p.text_secondary),
            );
        });
    }

}
