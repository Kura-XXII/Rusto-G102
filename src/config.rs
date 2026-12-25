use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShellColor {
    Black,
    White,
    Blue,
}

impl Default for ShellColor {
    fn default() -> Self {
        Self::Black
    }
}

impl ShellColor {
    pub fn label(self) -> &'static str {
        match self {
            Self::Black => "Black",
            Self::White => "White",
            Self::Blue => "Blue",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RgbEffectKind {
    Off,
    Static,
    Breathing,
    ColorCycle,
    Spectrum,
    ColorWave,
}

impl RgbEffectKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Static => "Static Color",
            Self::Breathing => "Breathing",
            Self::ColorCycle => "Color Cycle",
            Self::Spectrum => "Spectrum",
            Self::ColorWave => "Color Wave",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgbConfig {
    pub enabled: bool,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub brightness: u8,
    pub effect: RgbEffectKind,
    pub period_ms: u16,
}

impl Default for RgbConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            r: 0,
            g: 184,
            b: 255,
            brightness: 100,
            effect: RgbEffectKind::ColorWave,
            period_ms: 4000,
        }
    }
}

impl RgbConfig {
    pub fn hex(&self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn set_hex(&mut self, input: &str) -> bool {
        let cleaned = input.trim().trim_start_matches('#');
        if cleaned.len() != 6 || !cleaned.bytes().all(|b| b.is_ascii_hexdigit()) {
            return false;
        }
        let Ok(r) = u8::from_str_radix(&cleaned[0..2], 16) else {
            return false;
        };
        let Ok(g) = u8::from_str_radix(&cleaned[2..4], 16) else {
            return false;
        };
        let Ok(b) = u8::from_str_radix(&cleaned[4..6], 16) else {
            return false;
        };
        self.r = r;
        self.g = g;
        self.b = b;
        true
    }

    pub fn scaled_rgb(&self) -> (u8, u8, u8) {
        if !self.enabled || matches!(self.effect, RgbEffectKind::Off) {
            return (0, 0, 0);
        }
        let scale = f32::from(self.brightness.clamp(1, 100)) / 100.0;
        (
            (f32::from(self.r) * scale).round() as u8,
            (f32::from(self.g) * scale).round() as u8,
            (f32::from(self.b) * scale).round() as u8,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DpiButtonMode {
    CycleSpeeds,
    FixedDpi(u16),
    HardwareDefault,
}

fn default_polling_rate() -> u16 {
    1000
}

fn default_ui_scale() -> f32 {
    1.0
}

fn default_window_width() -> f32 {
    1080.0
}

fn default_window_height() -> f32 {
    720.0
}

fn default_custom_title_bar() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub theme: ThemeMode,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    #[serde(default = "default_window_width")]
    pub window_width: f32,
    #[serde(default = "default_window_height")]
    pub window_height: f32,
    #[serde(default = "default_custom_title_bar")]
    pub custom_title_bar: bool,
    #[serde(default)]
    pub custom_shell_enabled: bool,
    #[serde(default)]
    pub shell_color: ShellColor,
    pub start_with_windows: bool,
    pub ghub_auto_close: bool,
    pub notifications_enabled: bool,
    /// When true, future update checks target beta/pre-release builds; otherwise latest stable.
    #[serde(default)]
    pub get_prerelease_updates: bool,
    pub rgb: RgbConfig,
    pub dpi_speeds: Vec<u16>,
    pub active_dpi: u16,
    #[serde(default = "default_polling_rate")]
    pub polling_rate_hz: u16,
    pub dpi_button_mode: DpiButtonMode,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            ui_scale: 1.0,
            window_width: 1080.0,
            window_height: 720.0,
            custom_title_bar: true,
            custom_shell_enabled: false,
            shell_color: ShellColor::Black,
            start_with_windows: false,
            ghub_auto_close: true,
            notifications_enabled: true,
            get_prerelease_updates: false,
            rgb: RgbConfig::default(),
            dpi_speeds: vec![400, 800, 1600, 3200],
            active_dpi: 800,
            polling_rate_hz: 1000,
            dpi_button_mode: DpiButtonMode::CycleSpeeds,
        }
    }
}

impl AppConfig {
    pub fn effective_shell_color(&self) -> ShellColor {
        if self.custom_shell_enabled {
            self.shell_color
        } else {
            ShellColor::Black
        }
    }

    pub fn config_path() -> Option<PathBuf> {
        let dirs = BaseDirs::new()?;
        Some(dirs.config_dir().join("Rusto G102").join("config.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        match serde_json::from_str::<Self>(&raw) {
            Ok(mut cfg) => {
                if cfg.dpi_speeds.is_empty() {
                    cfg.dpi_speeds = vec![400, 800, 1600, 3200];
                }
                if !matches!(cfg.polling_rate_hz, 125 | 250 | 500 | 1000) {
                    cfg.polling_rate_hz = 1000;
                }
                if ![0.75_f32, 1.0, 1.25, 1.5]
                    .iter()
                    .any(|&v| (cfg.ui_scale - v).abs() < 0.01)
                {
                    cfg.ui_scale = 1.0;
                }
                if cfg.window_width < 860.0 || !cfg.window_width.is_finite() {
                    cfg.window_width = 1080.0;
                }
                #[cfg(not(windows))]
                if cfg.theme == ThemeMode::System {
                    cfg.theme = ThemeMode::Dark;
                }
                if cfg.window_height < 580.0 || !cfg.window_height.is_finite() {
                    cfg.window_height = 720.0;
                }
                cfg.custom_title_bar = true;
                if !cfg.rgb.enabled {
                    cfg.rgb.effect = RgbEffectKind::Off;
                }
                cfg.rgb.enabled = cfg.rgb.effect != RgbEffectKind::Off;
                cfg.rgb.brightness = cfg.rgb.brightness.clamp(1, 100);
                cfg.rgb.period_ms = cfg.rgb.period_ms.clamp(1000, 8000);
                cfg
            }
            Err(err) => {
                tracing::warn!("Failed to parse config at {}: {err}", path.display());
                // Keep a copy so the next save does not destroy the user's settings.
                let _ = fs::copy(&path, path.with_extension("json.bak"));
                Self::default()
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let Some(path) = Self::config_path() else {
            return Err("Could not determine user configuration directory.".into());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        // Write then rename, so a crash never leaves a half-written config.
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| format!("Failed to write config: {e}"))?;
        fs::rename(&tmp, &path).map_err(|e| format!("Failed to replace config: {e}"))?;
        Ok(())
    }

    /// Resets ONLY mouse customisations (RGB, DPI speeds, active DPI, polling rate).
    /// Leaves app preferences (theme, startup, notifications, custom mouse color, updates) intact.
    pub fn reset_mouse_settings(&mut self) {
        let def = Self::default();
        self.rgb = def.rgb;
        self.dpi_speeds = def.dpi_speeds;
        self.active_dpi = def.active_dpi;
        self.polling_rate_hz = def.polling_rate_hz;
        self.dpi_button_mode = def.dpi_button_mode;
    }
}
