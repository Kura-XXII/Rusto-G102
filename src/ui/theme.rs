use crate::config::ThemeMode;
use egui::{Color32, FontData, FontDefinitions, FontFamily, Rounding, Stroke, Visuals};

#[derive(Debug, Clone, Copy)]
pub struct AppPalette {
    pub bg: Color32,
    pub sidebar_bg: Color32,
    pub card_bg: Color32,
    pub card_border: Color32,
    pub btn_bg: Color32,
    pub btn_hover: Color32,
    pub btn_border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub amber: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub heart: Color32,
    pub nav_hover: Color32,
    pub nav_active: Color32,
    pub is_dark: bool,
}


#[cfg(windows)]
pub fn detect_system_theme() -> ThemeMode {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let val: u32 = hkcu
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
        .and_then(|k| k.get_value("AppsUseLightTheme"))
        .unwrap_or(0);
    if val == 1 {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    }
}

#[cfg(not(windows))]
pub fn detect_system_theme() -> ThemeMode {
    ThemeMode::Dark
}

pub fn resolve_theme_mode(mode: ThemeMode) -> ThemeMode {
    match mode {
        ThemeMode::System => detect_system_theme(),
        other => other,
    }
}

impl AppPalette {
    pub fn from_mode(mode: ThemeMode) -> Self {
        match resolve_theme_mode(mode) {
            // Microsoft Store / Windows 11 Settings Fluent 2 Dark
            ThemeMode::Dark | ThemeMode::System => Self {
                bg: Color32::from_rgb(32, 32, 32),            // #202020
                sidebar_bg: Color32::from_rgb(28, 28, 28),    // #1C1C1C
                card_bg: Color32::from_rgb(43, 43, 43),       // #2B2B2B
                card_border: Color32::from_rgb(58, 58, 58),   // #3A3A3A
                btn_bg: Color32::from_rgb(51, 51, 51),        // #333333
                btn_hover: Color32::from_rgb(60, 60, 60),     // #3C3C3C
                btn_border: Color32::from_rgb(70, 70, 70),    // #464646
                text_primary: Color32::from_rgb(255, 255, 255),
                text_secondary: Color32::from_rgb(176, 176, 176),
                accent: Color32::from_rgb(96, 205, 255),      // #60CDFF Fluent 2 Dark Accent
                accent_soft: Color32::from_rgba_unmultiplied(96, 205, 255, 26),
                amber: Color32::from_rgb(245, 180, 65),
                success: Color32::from_rgb(108, 203, 95),
                warning: Color32::from_rgb(252, 225, 0),
                danger: Color32::from_rgb(255, 153, 164),
                heart: Color32::from_rgb(244, 63, 94),        // Crisp rose heart
                nav_hover: Color32::from_rgb(45, 45, 45),
                nav_active: Color32::from_rgb(46, 46, 46),
                is_dark: true,
            },
            // Microsoft Store / Windows 11 Settings Fluent 2 Light
            ThemeMode::Light => Self {
                bg: Color32::from_rgb(243, 243, 243),         // #F3F3F3
                sidebar_bg: Color32::from_rgb(238, 238, 238), // #EEEEEE
                card_bg: Color32::from_rgb(255, 255, 255),
                card_border: Color32::from_rgb(229, 229, 229),
                btn_bg: Color32::from_rgb(251, 251, 251),
                btn_hover: Color32::from_rgb(242, 242, 242),
                btn_border: Color32::from_rgb(218, 218, 218),
                text_primary: Color32::from_rgb(26, 26, 26),
                text_secondary: Color32::from_rgb(96, 96, 96),
                accent: Color32::from_rgb(0, 103, 192),       // #0067C0 Fluent 2 Light Accent
                accent_soft: Color32::from_rgba_unmultiplied(0, 103, 192, 22),
                amber: Color32::from_rgb(202, 128, 0),
                success: Color32::from_rgb(15, 123, 15),
                warning: Color32::from_rgb(157, 93, 0),
                danger: Color32::from_rgb(196, 43, 28),
                heart: Color32::from_rgb(225, 29, 72),
                nav_hover: Color32::from_rgb(232, 232, 232),
                nav_active: Color32::from_rgb(230, 230, 230),
                is_dark: false,
            },
        }
    }
}

/// Loads native Windows 11 typography (`Segoe UI Variable` or `Segoe UI`) so the UI matches Microsoft Store.
pub fn setup_windows_fonts(ctx: &egui::Context) {
    let candidates = [
        "C:\\Windows\\Fonts\\SegUIVar.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
    ];

    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = FontDefinitions::default();
            fonts
                .font_data
                .insert("fluent_ui".to_owned(), FontData::from_owned(bytes));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "fluent_ui".to_owned());
            ctx.set_fonts(fonts);
            crate::system::logger::log_info(&format!("Loaded native Windows font: {path}"));
            return;
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) -> AppPalette {
    let p = AppPalette::from_mode(mode);
    let mut visuals = if p.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = p.bg;
    visuals.window_fill = p.card_bg;
    visuals.window_stroke = Stroke::NONE;
    visuals.window_rounding = Rounding::same(8.0_f32);

    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);

    // Non-interactive containers
    visuals.widgets.noninteractive.bg_fill = p.card_bg;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.card_border);
    visuals.widgets.noninteractive.rounding = Rounding::same(6.0_f32);

    // Fluent 2 Standard Button (Microsoft Store look)
    visuals.widgets.inactive.bg_fill = p.btn_bg;
    visuals.widgets.inactive.weak_bg_fill = p.btn_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.btn_border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.rounding = Rounding::same(6.0_f32);

    visuals.widgets.hovered.bg_fill = p.btn_hover;
    visuals.widgets.hovered.weak_bg_fill = p.btn_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.btn_border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.rounding = Rounding::same(6.0_f32);

    let (active_bg, active_border, active_fg) = if p.is_dark {
        (Color32::from_rgb(168, 168, 168), Color32::from_rgb(190, 190, 190), Color32::from_rgb(230, 230, 230))
    } else {
        (Color32::from_rgb(116, 116, 116), Color32::from_rgb(94, 94, 94), Color32::from_rgb(56, 56, 56))
    };
    visuals.widgets.active.bg_fill = active_bg;
    visuals.widgets.active.weak_bg_fill = active_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, active_border);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, active_fg);
    visuals.widgets.active.rounding = Rounding::same(6.0_f32);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 7.0);
    style.spacing.slider_width = 240.0;
    // Exact verbatim ZapFast floating scrollbar style (from zapfast-main/src/theme.rs)
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 8.0,
        floating_width: 6.0,
        floating_allocated_width: 0.0,
        handle_min_length: 28.0,
        bar_inner_margin: 3.0,
        bar_outer_margin: 2.0,
        dormant_background_opacity: 0.0,
        dormant_handle_opacity: 0.0,
        active_background_opacity: 0.0,
        active_handle_opacity: 0.55,
        interact_handle_opacity: 0.85,
        foreground_color: true,
        ..egui::style::ScrollStyle::floating()
    };
    ctx.set_style(style);

    p
}
