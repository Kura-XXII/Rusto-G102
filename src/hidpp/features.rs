use crate::config::RgbEffectKind;
use std::collections::HashMap;

pub const FEAT_ROOT: u16 = 0x0000;
pub const FEAT_FEATURE_SET: u16 = 0x0001;
pub const FEAT_DEVICE_INFO: u16 = 0x0003;
pub const FEAT_DEVICE_NAME: u16 = 0x0005;
pub const FEAT_SPECIAL_KEYS_MSE_BUTTONS: u16 = 0x1B04;
pub const FEAT_ADJUSTABLE_DPI: u16 = 0x2201;
pub const FEAT_ADJUSTABLE_REPORT_RATE: u16 = 0x8060;
pub const FEAT_COLOR_LED_EFFECTS: u16 = 0x8070;
pub const FEAT_RGB_EFFECTS: u16 = 0x8071;
pub const FEAT_ONBOARD_PROFILES: u16 = 0x8100;
pub const FEAT_MOUSE_BUTTON_SPY: u16 = 0x8110;

#[derive(Debug, Clone)]
pub struct RgbZoneInfo {
    pub zone_index: u8,
    #[allow(dead_code)]
    pub location_name: String,
    #[allow(dead_code)]
    pub effect_count: u8,
    #[allow(dead_code)]
    pub effect_indices: HashMap<RgbEffectKind, u8>,
}

#[derive(Debug, Clone)]
pub struct DeviceCapabilities {
    pub model_name: String,
    pub pid: u16,
    pub device_index: u8,
    pub firmware_version: Option<String>,
    pub has_dpi_control: bool,
    pub min_dpi: u16,
    pub max_dpi: u16,
    pub dpi_step: u16,
    pub current_dpi: Option<u16>,
    pub has_rgb_control: bool,
    pub rgb_engine: RgbEngineKind,
    pub rgb_zones: Vec<RgbZoneInfo>,
    pub supported_rgb_effects: Vec<RgbEffectKind>,
    pub has_button_spy: bool,
    pub has_onboard_profiles: bool,
    pub has_report_rate: bool,
    pub supported_polling_rates: Vec<u16>,
    pub current_polling_rate: Option<u16>,
    pub button_count: u8,
    pub raw_features: Vec<u16>,
    pub feature_indices: HashMap<u16, u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RgbEngineKind {
    None,
    ColorLedEffects8070,
    RgbEffects8071,
}

impl RgbEngineKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Not Supported",
            Self::ColorLedEffects8070 => "HID++ 0x8070 (ColorLEDEffects)",
            Self::RgbEffects8071 => "HID++ 0x8071 (RGBEffects)",
        }
    }
}

pub fn map_8070_effect_id(effect_id: u8) -> Option<RgbEffectKind> {
    match effect_id {
        0 => Some(RgbEffectKind::Off),
        1 => Some(RgbEffectKind::Static),
        2 | 10 => Some(RgbEffectKind::Breathing),
        3 => Some(RgbEffectKind::ColorCycle),
        4 => Some(RgbEffectKind::ColorWave),
        _ => None,
    }
}

pub fn map_8070_zone_location(location: u8) -> String {
    match location {
        1 => "Primary".to_string(),
        2 => "Logo".to_string(),
        3 => "Left Side".to_string(),
        4 => "Right Side".to_string(),
        5 => "Combined".to_string(),
        6..=11 => format!("Primary {}", location - 5),
        other => format!("Zone {other}"),
    }
}
