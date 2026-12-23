use crate::config::{AppConfig, ShellColor, ThemeMode};
use crate::system::updater::UpdateInfo;
use crate::ui::components::{card, fluent_chip, fluent_modal_shell, neutral_button, pill, status_pill_pulse, toggle_switch};
use crate::ui::theme::AppPalette;
use egui::{Color32, RichText, Ui};

pub const APP_VERSION: &str = "0.1.0-beta.1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Preferences,
    About,
}

#[derive(Default)]
pub struct SettingsUiAction {
    pub config_changed: bool,
    pub startup_toggled: Option<bool>,
    pub check_ghub_now: bool,
    pub check_updates_clicked: bool,
    pub start_update_download: bool,
    pub prerelease_toggled: bool,
    pub open_reset_dialog: bool,
    pub exit_app: bool,
}

#[derive(Default)]
pub struct UpdateUiState {
    pub checking: bool,
    pub available: Option<UpdateInfo>,
    pub downloading: bool,
    pub progress: f32,
    pub status_text: Option<String>,
}

pub fn render(
    ui: &mut Ui,
    p: AppPalette,
    cfg: &mut AppConfig,
    tab: &mut SettingsTab,
    ghub_temp_badge: Option<(&str, bool)>,
    update_state: &UpdateUiState,
    g102_connected: bool,
) -> SettingsUiAction {
    let mut act = SettingsUiAction::default();

    ui.heading(
        RichText::new("Settings")
            .size(26.0)
            .strong()
            .color(p.text_primary),
    );
    ui.add_space(8.0);

    // Two clean sub-tabs: Preferences | About
    ui.horizontal(|ui| {
        if fluent_chip(ui, p, "Preferences", *tab == SettingsTab::Preferences).clicked() {
            *tab = SettingsTab::Preferences;
        }
        if fluent_chip(ui, p, "About", *tab == SettingsTab::About).clicked() {
            *tab = SettingsTab::About;
        }
    });

    ui.add_space(12.0);

    match *tab {
        SettingsTab::Preferences => render_preferences(ui, p, cfg, g102_connected, &mut act),
        SettingsTab::About => render_about(ui, p, cfg, ghub_temp_badge, update_state, g102_connected, &mut act),
    }

    act
}

fn render_preferences(
    ui: &mut Ui,
    p: AppPalette,
    cfg: &mut AppConfig,
    g102_connected: bool,
    act: &mut SettingsUiAction,
) {
    // 1. Language (English only, greyed out)
    card(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 125.0).max(180.0));
                ui.label(
                    RichText::new("Language")
                        .size(16.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("More languages are coming soon.")
                        .size(12.0)
                        .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(false, |ui| {
                    let _ = fluent_chip(ui, p, "English", true);
                });
            });
        });
    });

    ui.add_space(12.0);

    // 2. Appearance (single unified card: Themes, Custom Title Bar, Scale, Custom Mouse Color)
    card(ui, p, |ui| {
        ui.label(
            RichText::new("Appearance")
                .size(16.0)
                .strong()
                .color(p.text_primary),
        );
        ui.add_space(12.0);

        let draw_divider = |ui: &mut Ui| {
            ui.add_space(10.0);
            let rect = ui.allocate_space(egui::vec2(ui.available_width(), 1.0)).1;
            ui.painter().rect_filled(rect, egui::Rounding::ZERO, p.card_border);
            ui.add_space(10.0);
        };

        // Themes
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 290.0).max(140.0));
                ui.label(
                    RichText::new("Themes")
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("Choose a light or dark look for the app.")
                        .size(12.0)
                        .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(cfg!(windows), |ui| {
                    let sys_sel = cfg.theme == ThemeMode::System;
                    if fluent_chip(ui, p, "System", sys_sel)
                        .on_disabled_hover_text(
                            "System theme is only available on Windows.",
                        )
                        .clicked()
                        && !sys_sel
                    {
                        cfg.theme = ThemeMode::System;
                        act.config_changed = true;
                    }
                });
                let light_sel = cfg.theme == ThemeMode::Light;
                if fluent_chip(ui, p, "Light", light_sel).clicked() && !light_sel {
                    cfg.theme = ThemeMode::Light;
                    act.config_changed = true;
                }
                let dark_sel = cfg.theme == ThemeMode::Dark;
                if fluent_chip(ui, p, "Dark", dark_sel).clicked() && !dark_sel {
                    cfg.theme = ThemeMode::Dark;
                    act.config_changed = true;
                }
            });
        });

        draw_divider(ui);

        // Custom Title Bar
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 80.0).max(180.0));
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Custom Window Bar")
                            .size(14.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    status_pill_pulse(
                        ui,
                        "Experimental",
                        p.warning,
                        Color32::from_rgba_unmultiplied(252, 225, 0, 28),
                    );
                });
                ui.label(
                    RichText::new(
                        "Use custom window controls instead of the system title bar. Restart the app if the old border remains.",
                    )
                    .size(12.0)
                    .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if toggle_switch(ui, p, &mut cfg.custom_title_bar).changed() {
                    act.config_changed = true;
                }
            });
        });

        draw_divider(ui);

        // Scale
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 280.0).max(150.0));
                ui.label(
                    RichText::new("Scale")
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("Make the app easier to read on your screen.")
                        .size(12.0)
                        .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (scale_val, label) in [
                    (1.5_f32, "150%"),
                    (1.25_f32, "125%"),
                    (1.0_f32, "100%"),
                    (0.75_f32, "75%"),
                ] {
                    let sel = (cfg.ui_scale - scale_val).abs() < 0.01;
                    if fluent_chip(ui, p, label, sel).clicked() && !sel {
                        cfg.ui_scale = scale_val;
                        act.config_changed = true;
                    }
                }
            });
        });

        draw_divider(ui);

        // Custom Mouse Color (locked when no G102 is connected)
        ui.add_enabled_ui(g102_connected, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 80.0).max(180.0));
                    ui.label(
                        RichText::new("Custom Mouse Color")
                            .size(14.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.label(
                        RichText::new(if g102_connected {
                            "Choose the color used in the mouse preview. If turned off, the preview uses black."
                        } else {
                            "Connect a Logitech G102 to change the preview color."
                        })
                        .size(12.0)
                        .color(p.text_secondary),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if toggle_switch(ui, p, &mut cfg.custom_shell_enabled).changed() {
                        act.config_changed = true;
                    }
                });
            });

            if cfg.custom_shell_enabled {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    for color in [ShellColor::Black, ShellColor::White, ShellColor::Blue] {
                        let sel = cfg.shell_color == color;
                        if fluent_chip(ui, p, color.label(), sel).clicked() && !sel {
                            cfg.shell_color = color;
                            act.config_changed = true;
                        }
                    }
                });
            }
        });
    });

    ui.add_space(12.0);

    // 4. System Integration
    card(ui, p, |ui| {
        ui.label(
            RichText::new("System Integration")
                .size(16.0)
                .strong()
                .color(p.text_primary),
        );
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 80.0).max(200.0));
                ui.label(
                    RichText::new(if cfg!(windows) { "Start with Windows" } else { "Start on Login" })
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("Open Rusto G102 automatically when you sign in.")
                        .size(12.0)
                        .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if toggle_switch(ui, p, &mut cfg.start_with_windows).changed() {
                    act.startup_toggled = Some(cfg.start_with_windows);
                    act.config_changed = true;
                }
            });
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 80.0).max(200.0));
                ui.label(
                    RichText::new("Notifications")
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new(
                        "Show a notification when DPI changes or when Rusto G102 closes G HUB.",
                    )
                    .size(12.0)
                    .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if toggle_switch(ui, p, &mut cfg.notifications_enabled).changed() {
                    act.config_changed = true;
                }
            });
        });
    });
}

fn render_about(
    ui: &mut Ui,
    p: AppPalette,
    cfg: &mut AppConfig,
    ghub_temp_badge: Option<(&str, bool)>,
    update_state: &UpdateUiState,
    g102_connected: bool,
    act: &mut SettingsUiAction,
) {
    // 1. App Identity + Version + Updates
    card(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 230.0).max(160.0));
                ui.label(
                    RichText::new("Rusto G102")
                        .size(18.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new(format!("Version {APP_VERSION}"))
                        .size(12.5)
                        .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if update_state.available.is_some() {
                    if !update_state.downloading && fluent_chip(ui, p, "Update", true).clicked() {
                        act.start_update_download = true;
                    }
                } else {
                    ui.add_enabled_ui(!update_state.checking && !update_state.downloading, |ui| {
                        let btn_label = if update_state.checking {
                            "Checking..."
                        } else {
                            "Check for Updates"
                        };
                        if neutral_button(ui, p, btn_label).clicked() {
                            act.check_updates_clicked = true;
                        }
                    });
                }
            });
        });

        if update_state.downloading {
            let prog = update_state.progress.clamp(0.0, 1.0);
            let pct = (prog * 100.0).round().clamp(0.0, 100.0) as u32;
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let bar_w = (ui.available_width() - 48.0).max(120.0);
                let bar_h = 6.0_f32;
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(bar_w, bar_h + 6.0),
                    egui::Sense::hover(),
                );
                let track = egui::Rect::from_center_size(rect.center(), egui::vec2(bar_w, bar_h));
                let rounding = egui::Rounding::same(bar_h * 0.5);
                let track_bg = if p.is_dark {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                } else {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 24)
                };
                ui.painter().rect_filled(track, rounding, track_bg);

                let fill_w = (bar_w * prog).max(if prog > 0.0 { bar_h } else { 0.0 });
                if fill_w > 0.0 {
                    let fill_rect = egui::Rect::from_min_size(track.min, egui::vec2(fill_w, bar_h));
                    ui.painter().rect_filled(fill_rect, rounding, p.success);
                }

                ui.label(
                    RichText::new(format!("{pct}%"))
                        .size(12.5)
                        .strong()
                        .color(p.text_secondary),
                );
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }

        if let Some(msg) = update_state.status_text.as_deref() {
            ui.add_space(6.0);
            ui.label(RichText::new(msg).size(12.0).color(p.text_secondary));
        }

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 80.0).max(200.0));
                ui.label(
                    RichText::new("Get pre-release updates")
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new(
                        "Get new test versions before the stable release. Turn this off to check for stable updates only.",
                    )
                    .size(12.0)
                    .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if toggle_switch(ui, p, &mut cfg.get_prerelease_updates).changed() {
                    act.config_changed = true;
                    act.prerelease_toggled = true;
                }
            });
        });
    });

    ui.add_space(12.0);

    // 2. Logitech G HUB Conflict Detection
    card(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Logitech G HUB")
                    .size(16.0)
                    .strong()
                    .color(p.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some((text, is_warning)) = ghub_temp_badge {
                    if is_warning {
                        pill(
                            ui,
                            text,
                            p.warning,
                            Color32::from_rgba_unmultiplied(252, 225, 0, 28),
                        );
                    } else {
                        pill(
                            ui,
                            text,
                            p.success,
                            Color32::from_rgba_unmultiplied(108, 203, 95, 28),
                        );
                    }
                }
            });
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "G HUB and Rusto G102 can interfere with each other. Close G HUB before changing your mouse settings.",
            )
            .color(p.text_secondary),
        );
        ui.add_space(8.0);
        if neutral_button(ui, p, "Check and Close G HUB").clicked() {
            act.check_ghub_now = true;
        }
    });

    ui.add_space(12.0);

    // 3. Reset Mouse Settings & 4. Exit
    card(ui, p, |ui| {
        ui.horizontal(|ui| {
            let text_w = (ui.available_width() - 180.0).max(160.0);
            ui.vertical(|ui| {
                ui.set_max_width(text_w);
                ui.label(
                    RichText::new("Reset")
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new(
                        "Resets your RGB, DPI presets and polling rate. Your app preferences will stay the same.",
                    )
                    .size(12.0)
                    .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(g102_connected, |ui| {
                    if neutral_button(ui, p, "Reset")
                        .on_disabled_hover_text("Connect a Logitech G102 before resetting its settings.")
                        .clicked()
                    {
                        act.open_reset_dialog = true;
                    }
                });
            });
        });

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(12.0);

        ui.horizontal(|ui| {
            let text_w = (ui.available_width() - 125.0).max(180.0);
            ui.vertical(|ui| {
                ui.set_max_width(text_w);
                ui.label(RichText::new("Exit").strong().color(p.text_primary));
                ui.label(
                    RichText::new(
                        "Close Rusto G102 before opening G HUB or another mouse app. Your mouse will return to its onboard settings. Your saved settings will be applied again when you open Rusto G102.",
                    )
                    .size(12.0)
                    .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if neutral_button(ui, p, "Exit").clicked() {
                    act.exit_app = true;
                }
            });
        });
    });
}

pub fn render_reset_modal(ctx: &egui::Context, p: AppPalette) -> Option<bool> {
    let mut choice = None;
    fluent_modal_shell(ctx, p, "reset_modal", "Reset mouse settings?", 370.0, |ui| {
        ui.label(
            RichText::new("These mouse settings will be reset:")
                .size(13.0)
                .color(p.text_primary),
        );
        ui.add_space(6.0);
        ui.label(RichText::new("• RGB effect, color, brightness and speed").size(12.0).color(p.text_secondary));
        ui.label(RichText::new("• DPI presets and current DPI").size(12.0).color(p.text_secondary));
        ui.label(RichText::new("• Polling rate, set back to 1000 Hz").size(12.0).color(p.text_secondary));
        ui.add_space(10.0);
        ui.label(
            RichText::new("Your theme, app size, startup and notification settings will not change.")
                .size(12.0)
                .color(p.text_secondary),
        );
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if fluent_chip(ui, p, "Reset Settings", true).clicked() {
                    choice = Some(true);
                }
                ui.add_space(6.0);
                if fluent_chip(ui, p, "Cancel", false).clicked() {
                    choice = Some(false);
                }
            });
        });
    });
    choice
}

pub fn render_exit_modal(ctx: &egui::Context, p: AppPalette) -> Option<bool> {
    let mut choice = None;
    fluent_modal_shell(ctx, p, "exit_modal", "Quit Rusto G102?", 370.0, |ui| {
        ui.label(
            RichText::new("Do you want to close Rusto G102?")
                .size(13.0)
                .color(p.text_primary),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Your settings will be saved and restored the next time you open the app.",
            )
            .size(12.0)
            .color(p.text_secondary),
        );
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if fluent_chip(ui, p, "Exit", true).clicked() {
                    choice = Some(true);
                }
                ui.add_space(6.0);
                if fluent_chip(ui, p, "Cancel", false).clicked() {
                    choice = Some(false);
                }
            });
        });
    });
    choice
}

pub fn render_add_dpi_modal(
    ctx: &egui::Context,
    p: AppPalette,
    draft_dpi: &mut u16,
    min_dpi: u16,
    max_dpi: u16,
    step: u16,
) -> Option<bool> {
    let mut choice = None;
    fluent_modal_shell(ctx, p, "add_dpi_modal", "Add DPI", 370.0, |ui| {
        ui.label(
            RichText::new("Choose a DPI value for this preset.")
                .size(13.0)
                .color(p.text_secondary),
        );
        ui.add_space(14.0);

        ui.add(
            egui::Slider::new(draft_dpi, min_dpi..=max_dpi)
                .step_by(f64::from(step.max(50)))
                .suffix(" DPI"),
        );
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if fluent_chip(ui, p, "Apply", true).clicked() {
                    choice = Some(true);
                }
                ui.add_space(6.0);
                if fluent_chip(ui, p, "Cancel", false).clicked() {
                    choice = Some(false);
                }
            });
        });
    });
    choice
}

pub fn render_update_available_modal(
    ctx: &egui::Context,
    p: AppPalette,
    info: &UpdateInfo,
) -> Option<bool> {
    let mut choice = None;
    fluent_modal_shell(ctx, p, "update_available_modal", "Update available", 380.0, |ui| {
        let kind = if info.is_prerelease {
            "pre-release"
        } else {
            "stable release"
        };
        ui.label(
            RichText::new(format!(
                "Rusto G102 {} is ready to install. This is a {} update.",
                info.tag_name, kind
            ))
            .size(13.5)
            .strong()
            .color(p.text_primary),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new(format!(
                "You are using version {APP_VERSION}. Select Download to install the new version."
            ))
            .size(12.0)
            .color(p.text_secondary),
        );
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if fluent_chip(ui, p, "Download", true).clicked() {
                    choice = Some(true);
                }
                ui.add_space(6.0);
                if fluent_chip(ui, p, "Later", false).clicked() {
                    choice = Some(false);
                }
            });
        });
    });
    choice
}
