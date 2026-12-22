use crate::config::AppConfig;
use crate::hidpp::features::DeviceCapabilities;
use crate::ui::components::{card, pill};
use crate::ui::theme::AppPalette;
use egui::{pos2, vec2, Color32, RichText, Sense, Stroke, Ui};

pub struct DpiUiAction {
    pub apply_dpi: Option<u16>,
    pub config_changed: bool,
}

pub fn render(
    ui: &mut Ui,
    p: AppPalette,
    cfg: &mut AppConfig,
    caps: Option<&DeviceCapabilities>,
    selected_speed_idx: &mut usize,
) -> DpiUiAction {
    let mut action = DpiUiAction {
        apply_dpi: None,
        config_changed: false,
    };

    let (min_dpi, max_dpi, step, supported) = match caps {
        Some(dev) => (dev.min_dpi, dev.max_dpi, dev.dpi_step.max(1), dev.has_dpi_control),
        None => (100, 16000, 50, false),
    };

    if caps.is_some() && !supported {
        ui.heading(
            RichText::new("Sensitivity (DPI)")
                .size(26.0)
                .strong()
                .color(p.text_primary),
        );
        ui.add_space(10.0);
        card(ui, p, |ui| {
            pill(
                ui,
                "Not Supported",
                p.warning,
                Color32::from_rgba_unmultiplied(252, 225, 0, 28),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("This mouse does not expose HID++ 0x2201 (AdjustableDPI).")
                    .color(p.text_secondary),
            );
        });
        return action;
    }

    if cfg.dpi_speeds.is_empty() {
        cfg.dpi_speeds = vec![400, 800, 1600, 3200];
    }
    if *selected_speed_idx >= cfg.dpi_speeds.len() {
        *selected_speed_idx = 0;
    }

    ui.heading(
        RichText::new("Sensitivity (DPI)")
            .size(26.0)
            .strong()
            .color(p.text_primary),
    );
    ui.label(
        RichText::new(
            "DPI is the speed of your mouse on the screen. Use the DPI button on your mouse to quickly cycle through these speeds.",
        )
        .color(p.text_secondary)
        .size(13.5),
    );
    ui.add_space(14.0);

    // Main G HUB-style DPI SPEEDS card (DPI Button card removed — always cycles automatically)
    card(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("DPI SPEEDS")
                    .size(12.0)
                    .strong()
                    .color(p.text_secondary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if cfg.dpi_speeds.len() < 6 && ui.button("+ Add Speed").clicked() {
                    let next = cfg
                        .dpi_speeds
                        .last()
                        .map(|d| (d.saturating_add(400)).clamp(min_dpi, max_dpi))
                        .unwrap_or(1600);
                    cfg.dpi_speeds.push(next);
                    *selected_speed_idx = cfg.dpi_speeds.len() - 1;
                    action.config_changed = true;
                }
            });
        });

        ui.add_space(12.0);

        let active_dpi = caps.and_then(|c| c.current_dpi).unwrap_or(cfg.active_dpi);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 26.0;
            for (idx, &dpi_val) in cfg.dpi_speeds.iter().enumerate() {
                let is_active = dpi_val == active_dpi;
                let is_default = idx == cfg.default_dpi_index;
                let is_selected = idx == *selected_speed_idx;

                let color = if is_default && !is_active {
                    p.amber
                } else if is_active {
                    p.text_primary
                } else {
                    p.text_secondary
                };

                let text = format!("{dpi_val}");
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(64.0, 38.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    *selected_speed_idx = idx;
                    cfg.active_dpi = dpi_val.clamp(min_dpi, max_dpi);
                    action.apply_dpi = Some(cfg.active_dpi);
                    action.config_changed = true;
                }

                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    &text,
                    egui::FontId::proportional(24.0),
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
                        Stroke::new(1.5_f32, p.accent),
                    );
                }
            }
        });

        ui.add_space(18.0);
        ui.separator();
        ui.add_space(14.0);

        let idx = *selected_speed_idx;
        let mut current_val = cfg.dpi_speeds[idx].clamp(min_dpi, max_dpi);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Edit Speed #{}", idx + 1))
                    .size(15.0)
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(12.0);
            let drag = egui::DragValue::new(&mut current_val)
                .range(min_dpi..=max_dpi)
                .speed(step as f64)
                .suffix(" DPI");
            if ui.add(drag).changed() {
                cfg.dpi_speeds[idx] = current_val;
                cfg.active_dpi = current_val;
                action.apply_dpi = Some(current_val);
                action.config_changed = true;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if cfg.dpi_speeds.len() > 1 && ui.button("Remove").clicked() {
                    cfg.dpi_speeds.remove(idx);
                    if cfg.default_dpi_index >= cfg.dpi_speeds.len() {
                        cfg.default_dpi_index = 0;
                    }
                    if *selected_speed_idx >= cfg.dpi_speeds.len() {
                        *selected_speed_idx = cfg.dpi_speeds.len() - 1;
                    }
                    action.config_changed = true;
                } else {
                    let is_def = cfg.default_dpi_index == idx;
                    if ui
                        .selectable_label(
                            is_def,
                            RichText::new(if is_def { "★ Default" } else { "Set Default" })
                                .color(if is_def { p.amber } else { p.text_primary }),
                        )
                        .clicked()
                    {
                        cfg.default_dpi_index = idx;
                        action.config_changed = true;
                    }
                }
            });
        });

        ui.add_space(10.0);
        let slider = egui::Slider::new(&mut current_val, min_dpi..=max_dpi)
            .step_by(f64::from(step))
            .suffix(" DPI");
        if ui.add(slider).changed() {
            cfg.dpi_speeds[idx] = current_val;
            cfg.active_dpi = current_val;
            action.apply_dpi = Some(current_val);
            action.config_changed = true;
        }

        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "Sensor limits: {min_dpi} – {max_dpi} DPI (step {step})  •  Changes apply immediately"
            ))
            .size(12.0)
            .color(p.text_secondary),
        );
    });

    action
}
