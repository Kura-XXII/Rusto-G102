use crate::config::{RgbConfig, RgbEffectKind};
use crate::hidpp::features::{
    map_8070_effect_id, map_8070_zone_location, RgbZoneInfo, FEAT_ROOT,
};
use crate::hidpp::{
    check_error_frame, encode_long_request, HidppError, LONG_REPORT_ID, LONG_REPORT_LEN,
    SHORT_REPORT_ID,
};
use crate::system::logger::{log_debug, log_info};
use hidapi::HidDevice;
use std::collections::HashMap;

const READ_TIMEOUT_MS: i32 = 400;

const EFF_ID_STATIC: u16 = 0x01;
const EFF_ID_CYCLE: u16 = 0x03;
const EFF_ID_WAVE: u16 = 0x04;
const EFF_ID_BREATHING: u16 = 0x0A;

fn default_8071_effect_index(kind: RgbEffectKind) -> u8 {
    match kind {
        RgbEffectKind::Off | RgbEffectKind::Static => 1,
        RgbEffectKind::ColorCycle | RgbEffectKind::Spectrum => 2,
        RgbEffectKind::ColorWave => 3,
        RgbEffectKind::Breathing => 4,
    }
}

fn effect_id_for_kind(kind: RgbEffectKind) -> u16 {
    match kind {
        RgbEffectKind::Off | RgbEffectKind::Static => EFF_ID_STATIC,
        RgbEffectKind::ColorCycle | RgbEffectKind::Spectrum => EFF_ID_CYCLE,
        RgbEffectKind::ColorWave => EFF_ID_WAVE,
        RgbEffectKind::Breathing => EFF_ID_BREATHING,
    }
}

fn clamped_period_ms(period_ms: u16) -> u16 {
    period_ms.clamp(1000, 8000)
}

fn drain_input(dev: &HidDevice) {
    let mut tmp = [0u8; LONG_REPORT_LEN];
    for _ in 0..8 {
        match dev.read_timeout(&mut tmp, 1) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
    }
}

pub fn request(
    dev: &HidDevice,
    device_index: u8,
    feature_index: u8,
    function_id: u8,
    params: &[u8],
) -> Result<[u8; LONG_REPORT_LEN], HidppError> {
    drain_input(dev);
    let req = encode_long_request(device_index, feature_index, function_id, params);
    let written = dev
        .write(&req)
        .map_err(|e| HidppError::Io(format!("write failed: {e}")))?;
    if written == 0 {
        return Err(HidppError::Io(
            "Windows rejected HID++ request (0 bytes written). Close Logitech G HUB and reconnect."
                .into(),
        ));
    }

    let mut buf = [0u8; LONG_REPORT_LEN];
    for _ in 0..10 {
        let n = dev
            .read_timeout(&mut buf, READ_TIMEOUT_MS)
            .map_err(|e| HidppError::Io(format!("read failed: {e}")))?;
        if n == 0 {
            continue;
        }
        if n < 7 || (buf[0] != LONG_REPORT_ID && buf[0] != SHORT_REPORT_ID) {
            continue;
        }
        if buf[1] != device_index {
            continue;
        }
        check_error_frame(&buf)?;
        if buf[2] != feature_index {
            continue;
        }
        if ((buf[3] >> 4) & 0x0F) != (function_id & 0x0F) {
            continue;
        }
        return Ok(buf);
    }

    Err(HidppError::Timeout)
}

pub fn get_feature_index(
    dev: &HidDevice,
    device_index: u8,
    feature_id: u16,
) -> Result<Option<u8>, HidppError> {
    let [hi, lo] = feature_id.to_be_bytes();
    let reply = request(dev, device_index, FEAT_ROOT as u8, 0x00, &[hi, lo, 0x00, 0x00])?;
    let idx = reply[4];
    Ok(if idx == 0 { None } else { Some(idx) })
}

pub fn enumerate_features(
    dev: &HidDevice,
    device_index: u8,
    feature_set_idx: u8,
) -> Result<Vec<(u8, u16)>, HidppError> {
    let count_reply = request(dev, device_index, feature_set_idx, 0x00, &[])?;
    let count = count_reply[4];
    let mut features = Vec::with_capacity(usize::from(count));

    for i in 0..=count {
        if let Ok(r) = request(dev, device_index, feature_set_idx, 0x01, &[i]) {
            let id = u16::from_be_bytes([r[4], r[5]]);
            if id != 0 {
                features.push((i, id));
            }
        }
    }
    Ok(features)
}

pub fn read_device_name(
    dev: &HidDevice,
    device_index: u8,
    name_idx: u8,
) -> Result<String, HidppError> {
    let len_reply = request(dev, device_index, name_idx, 0x00, &[])?;
    let total_len = usize::from(len_reply[4]);
    let mut bytes = Vec::with_capacity(total_len);

    while bytes.len() < total_len {
        let offset = bytes.len() as u8;
        let chunk = request(dev, device_index, name_idx, 0x01, &[offset])?;
        let remaining = total_len - bytes.len();
        let take = remaining.min(16);
        bytes.extend_from_slice(&chunk[4..4 + take]);
    }

    Ok(String::from_utf8_lossy(&bytes)
        .trim_end_matches('\0')
        .trim()
        .to_string())
}

pub fn read_firmware_version(
    dev: &HidDevice,
    device_index: u8,
    info_idx: u8,
) -> Result<String, HidppError> {
    let r = request(dev, device_index, info_idx, 0x01, &[0x00])?;
    let major = r[8];
    let minor = r[9];
    let build = u16::from_be_bytes([r[10], r[11]]);
    Ok(format!("v{major}.{minor}.{build}"))
}

pub fn ensure_onboard_mode(
    dev: &HidDevice,
    device_index: u8,
    onboard_idx: u8,
    host_mode: bool,
) -> Result<(), HidppError> {
    let desired = if host_mode { 0x02 } else { 0x01 };
    let current = request(dev, device_index, onboard_idx, 0x02, &[0x00]).map(|r| r[4]);
    log_debug(&format!(
        "0x8100 getOnboardMode -> {:?} (desired=0x{desired:02X})",
        current
    ));

    if current.ok() != Some(desired) {
        let reply = request(dev, device_index, onboard_idx, 0x01, &[desired])?;
        log_info(&format!(
            "0x8100 setOnboardMode(0x{desired:02X}) OK reply={:02X?}",
            &reply[4..10]
        ));
    }
    Ok(())
}

pub fn read_current_dpi(
    dev: &HidDevice,
    device_index: u8,
    dpi_idx: u8,
) -> Result<u16, HidppError> {
    let r = request(dev, device_index, dpi_idx, 0x02, &[0x00])?;
    Ok(u16::from_be_bytes([r[5], r[6]]))
}

pub fn read_dpi_range(
    dev: &HidDevice,
    device_index: u8,
    dpi_idx: u8,
) -> Result<(u16, u16, u16), HidppError> {
    let r = request(dev, device_index, dpi_idx, 0x01, &[0x00])?;
    let min_dpi = u16::from_be_bytes([r[5], r[6]]);
    let second = u16::from_be_bytes([r[7], r[8]]);
    let third = u16::from_be_bytes([r[9], r[10]]);

    if (second & 0xE000) == 0xE000 && third > min_dpi {
        let step = (second & 0x1FFF).max(1);
        Ok((min_dpi.max(50), third, step))
    } else if second > min_dpi {
        Ok((min_dpi.max(50), third.max(second), 50))
    } else {
        Ok((200, 8000, 50))
    }
}

pub fn set_dpi(
    dev: &HidDevice,
    device_index: u8,
    dpi_idx: u8,
    dpi: u16,
) -> Result<(), HidppError> {
    let [hi, lo] = dpi.to_be_bytes();
    request(dev, device_index, dpi_idx, 0x03, &[0x00, hi, lo, 0x00])?;
    log_info(&format!("0x2201 setSensorDpi({dpi}) OK"));
    Ok(())
}

/// Reads supported polling rates (Hz) from HID++ `0x8060` (`fn 0`).
pub fn read_supported_polling_rates(
    dev: &HidDevice,
    device_index: u8,
    rate_idx: u8,
) -> Vec<u16> {
    let mut rates = Vec::new();
    if let Ok(r) = request(dev, device_index, rate_idx, 0x00, &[]) {
        let mask = r[4];
        for (bit, hz) in [(7u8, 125u16), (3, 250), (1, 500), (0, 1000)] {
            if (mask & (1 << bit)) != 0 {
                rates.push(hz);
            }
        }
    }
    if rates.is_empty() {
        vec![125, 250, 500, 1000]
    } else {
        rates
    }
}

/// Reads current polling rate (Hz) from HID++ `0x8060` (`fn 1`).
pub fn read_polling_rate(
    dev: &HidDevice,
    device_index: u8,
    rate_idx: u8,
) -> Result<u16, HidppError> {
    let r = request(dev, device_index, rate_idx, 0x01, &[])?;
    let ms = r[4];
    Ok(if ms <= 1 {
        1000
    } else if ms <= 2 {
        500
    } else if ms <= 4 {
        250
    } else {
        125
    })
}

/// Sets polling rate (Hz) on HID++ `0x8060` (`fn 2`, requires Host Mode).
pub fn set_polling_rate(
    dev: &HidDevice,
    device_index: u8,
    rate_idx: u8,
    hz: u16,
) -> Result<(), HidppError> {
    let ms = match hz {
        1000 => 1u8,
        500 => 2u8,
        250 => 4u8,
        _ => 8u8,
    };
    request(dev, device_index, rate_idx, 0x02, &[ms, 0x00, 0x00, 0x00])?;
    log_info(&format!("0x8060 setReportRate({hz} Hz / {ms} ms) OK"));
    Ok(())
}

pub fn discover_rgb_8071_effects(
    dev: &HidDevice,
    device_index: u8,
    rgb_idx: u8,
) -> Result<(u8, HashMap<u16, u8>), HidppError> {
    let info = request(dev, device_index, rgb_idx, 0x00, &[0xFF, 0xFF, 0x00])?;
    let cluster_count = info[6].max(1).min(4);
    log_info(&format!(
        "0x8071 getInfo: cluster_count={cluster_count} raw={:02X?}",
        &info[4..12]
    ));

    let mut effects = HashMap::new();
    for cluster in 0..cluster_count {
        let cinfo = request(dev, device_index, rgb_idx, 0x00, &[cluster, 0xFF, 0x00])?;
        let effect_count = cinfo[8];
        for effect_index in 0..effect_count {
            if let Ok(ef) = request(dev, device_index, rgb_idx, 0x00, &[cluster, effect_index, 0x00])
            {
                let effect_id = u16::from_be_bytes([ef[6], ef[7]]);
                effects.entry(effect_id).or_insert(effect_index);
            }
        }
    }

    log_info(&format!("0x8071 discovered effects map: {effects:?}"));
    Ok((cluster_count, effects))
}

pub fn apply_rgb_8071_g102(
    dev: &HidDevice,
    device_index: u8,
    rgb_idx: u8,
    effects_map: &HashMap<u16, u8>,
    cfg: &RgbConfig,
    claim_sw_control: bool,
) -> Result<String, HidppError> {
    let target_mode = if cfg.enabled {
        cfg.effect
    } else {
        RgbEffectKind::Off
    };

    let brightness = cfg.brightness.clamp(1, 100);
    let period = clamped_period_ms(cfg.period_ms);
    let [p_hi, p_lo] = period.to_be_bytes();

    let mut params = [0u8; 10];
    match target_mode {
        RgbEffectKind::Off => {}
        RgbEffectKind::Static => {
            params[0] = ((u16::from(cfg.r) * u16::from(brightness)) / 100) as u8;
            params[1] = ((u16::from(cfg.g) * u16::from(brightness)) / 100) as u8;
            params[2] = ((u16::from(cfg.b) * u16::from(brightness)) / 100) as u8;
            params[3] = 0x00;
        }
        RgbEffectKind::Breathing => {
            params[0] = cfg.r;
            params[1] = cfg.g;
            params[2] = cfg.b;
            params[3] = p_hi;
            params[4] = p_lo;
            params[5] = 0x00;
            params[6] = brightness;
        }
        RgbEffectKind::ColorCycle | RgbEffectKind::Spectrum => {
            params[5] = p_hi;
            params[6] = p_lo;
            params[7] = brightness;
        }
        RgbEffectKind::ColorWave => {
            // HID++ 0x8071 Color Wave (0x04): period_lo, direction (1-8), brightness, period_hi
            params[6] = p_lo;
            params[7] = 0x01;
            params[8] = brightness;
            params[9] = p_hi;
        }
    }

    if claim_sw_control {
        request(dev, device_index, rgb_idx, 0x05, &[0x01, 0x03, 0x05])?;
    }

    let eff_id = effect_id_for_kind(target_mode);
    let effect_index = effects_map
        .get(&eff_id)
        .copied()
        .unwrap_or_else(|| default_8071_effect_index(target_mode));

    let mut payload = [0u8; 13];
    payload[0] = 0x00;
    payload[1] = effect_index;
    payload[2..12].copy_from_slice(&params);
    payload[12] = 0x01;

    request(dev, device_index, rgb_idx, 0x01, &payload)?;
    log_info(&format!(
        "0x8071 fn1 OK mode={} eff_idx={effect_index} payload={:02X?}",
        target_mode.label(),
        &payload
    ));

    Ok(format!(
        "G102 RGB applied: {} ({})",
        target_mode.label(),
        cfg.hex()
    ))
}

pub fn probe_rgb_8070(
    dev: &HidDevice,
    device_index: u8,
    rgb_idx: u8,
) -> Result<(Vec<RgbZoneInfo>, Vec<RgbEffectKind>), HidppError> {
    let info = request(dev, device_index, rgb_idx, 0x00, &[])?;
    let zone_count = info[4];
    let mut zones = Vec::with_capacity(usize::from(zone_count));
    let mut global_effects = Vec::new();

    for z in 0..zone_count {
        let zi = request(dev, device_index, rgb_idx, 0x01, &[z])?;
        let location = map_8070_zone_location(zi[5]);
        let effects_num = zi[6];
        let mut effect_indices = HashMap::new();

        for ei in 0..effects_num {
            if let Ok(ef) = request(dev, device_index, rgb_idx, 0x02, &[z, ei]) {
                let effect_id = u16::from_be_bytes([ef[6], ef[7]]) as u8;
                if let Some(kind) = map_8070_effect_id(effect_id) {
                    effect_indices.entry(kind).or_insert(ei);
                    if !global_effects.contains(&kind) {
                        global_effects.push(kind);
                    }
                }
            }
        }

        zones.push(RgbZoneInfo {
            zone_index: z,
            location_name: location,
            effect_count: effects_num,
            effect_indices,
        });
    }

    Ok((zones, global_effects))
}

pub fn apply_rgb_8070(
    dev: &HidDevice,
    device_index: u8,
    rgb_idx: u8,
    cfg: &RgbConfig,
) -> Result<(), HidppError> {
    let target_mode = if cfg.enabled {
        cfg.effect
    } else {
        RgbEffectKind::Off
    };
    let brightness = cfg.brightness.clamp(1, 100);
    let period = clamped_period_ms(cfg.period_ms);
    let [p_hi, p_lo] = period.to_be_bytes();

    let mut payload = [0u8; 12];
    payload[0] = 0x00;
    payload[1] = effect_id_for_kind(target_mode) as u8;
    match target_mode {
        RgbEffectKind::Off => {}
        RgbEffectKind::Static => {
            payload[2] = ((u16::from(cfg.r) * u16::from(brightness)) / 100) as u8;
            payload[3] = ((u16::from(cfg.g) * u16::from(brightness)) / 100) as u8;
            payload[4] = ((u16::from(cfg.b) * u16::from(brightness)) / 100) as u8;
        }
        RgbEffectKind::Breathing => {
            payload[2] = cfg.r;
            payload[3] = cfg.g;
            payload[4] = cfg.b;
            payload[5] = p_hi;
            payload[6] = p_lo;
            payload[8] = brightness;
        }
        RgbEffectKind::ColorCycle | RgbEffectKind::Spectrum => {
            payload[7] = p_hi;
            payload[8] = p_lo;
            payload[9] = brightness;
        }
        RgbEffectKind::ColorWave => {
            payload[8] = p_hi;
            payload[9] = p_lo;
            payload[10] = 0x01;
        }
    }

    request(dev, device_index, rgb_idx, 0x03, &payload)?;
    Ok(())
}

pub fn clear_rgb_8070(
    dev: &HidDevice,
    device_index: u8,
    rgb_idx: u8,
    zones: &[RgbZoneInfo],
) -> Result<(), HidppError> {
    for zone in zones {
        let _ = request(dev, device_index, rgb_idx, 0x0A, &[zone.zone_index, 0x00, 0x00]);
    }
    Ok(())
}

pub fn release_rgb_8071(
    dev: &HidDevice,
    device_index: u8,
    rgb_idx: u8,
) -> Result<(), HidppError> {
    let _ = request(dev, device_index, rgb_idx, 0x05, &[0x00, 0x00, 0x00]);
    log_info("0x8071 software control released");
    Ok(())
}

pub fn set_button_spy(
    dev: &HidDevice,
    device_index: u8,
    spy_idx: u8,
    enabled: bool,
) -> Result<(), HidppError> {
    let fn_id = if enabled { 0x01 } else { 0x02 };
    request(dev, device_index, spy_idx, fn_id, &[])?;
    log_info(&format!("0x8110 MouseButtonSpy enabled={enabled}"));
    Ok(())
}

pub fn decode_button_spy_event(buf: &[u8], expected_spy_idx: u8) -> Option<u16> {
    if buf.len() >= 6 && (buf[0] == LONG_REPORT_ID || buf[0] == SHORT_REPORT_ID) {
        let sw_id = buf[3] & 0x0F;
        if buf[2] == expected_spy_idx && sw_id == 0x00 {
            return Some(u16::from_be_bytes([buf[4], buf[5]]));
        }
    }
    None
}
