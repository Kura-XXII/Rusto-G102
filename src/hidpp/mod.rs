pub mod features;
pub mod protocol;
pub mod worker;

pub const SHORT_REPORT_ID: u8 = 0x10;
pub const LONG_REPORT_ID: u8 = 0x11;
pub const SHORT_REPORT_LEN: usize = 7;
pub const LONG_REPORT_LEN: usize = 20;

/// Device index for directly connected USB devices.
pub const DIRECT_DEVICE_INDEX: u8 = 0xFF;

/// Logitech's own tooling and g203-led / g102-lightsync-control use software ID 0x0B.
pub const HOST_SOFTWARE_ID: u8 = 0x0B;

#[derive(Debug, Clone)]
pub enum HidppError {
    Io(String),
    Timeout,
    NotConnected,
    UnsupportedFeature(u16),
    DeviceError { code: u8, message: &'static str },
    InvalidResponse(String),
}

impl std::fmt::Display for HidppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(msg) => write!(f, "Mouse communication error: {msg}"),
            Self::Timeout => write!(f, "The mouse took too long to respond."),
            Self::NotConnected => write!(f, "No Logitech G102 connected."),
            Self::UnsupportedFeature(id) => write!(f, "This mouse does not support feature 0x{id:04X}"),
            Self::DeviceError { code, message } => {
                write!(f, "Mouse error 0x{code:02X}: {message}")
            }
            Self::InvalidResponse(msg) => write!(f, "Invalid response from the mouse: {msg}"),
        }
    }
}

impl std::error::Error for HidppError {}

pub fn decode_error_code(code: u8) -> &'static str {
    match code {
        0x00 => "No error",
        0x01 => "Unknown",
        0x02 => "Invalid argument",
        0x03 => "Out of range",
        0x04 => "Hardware error",
        0x05 => "Logitech internal error",
        0x06 => "Invalid feature index",
        0x07 => "Invalid function ID",
        0x08 => "Device busy",
        0x09 => "Unsupported operation",
        _ => "Unrecognized HID++ error",
    }
}

/// Builds a 20-byte HID++ 2.0 long request packet.
pub fn encode_long_request(
    device_index: u8,
    feature_index: u8,
    function_id: u8,
    params: &[u8],
) -> [u8; LONG_REPORT_LEN] {
    let mut buf = [0u8; LONG_REPORT_LEN];
    buf[0] = LONG_REPORT_ID;
    buf[1] = device_index;
    buf[2] = feature_index;
    buf[3] = ((function_id & 0x0F) << 4) | (HOST_SOFTWARE_ID & 0x0F);
    let copy_len = params.len().min(LONG_REPORT_LEN - 4);
    buf[4..4 + copy_len].copy_from_slice(&params[..copy_len]);
    buf
}

/// Parses a HID++ 2.0 reply, returning `Err(HidppError::DeviceError)` if the packet is a `0xFF` error frame.
pub fn check_error_frame(buf: &[u8]) -> Result<(), HidppError> {
    if buf.len() >= 6 && (buf[0] == SHORT_REPORT_ID || buf[0] == LONG_REPORT_ID) {
        if buf[2] == 0xFF {
            let code = buf[5];
            return Err(HidppError::DeviceError {
                code,
                message: decode_error_code(code),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_long_request_with_sw_id_0b() {
        let pkt = encode_long_request(0xFF, 0x00, 0x00, &[0x22, 0x01]);
        assert_eq!(pkt.len(), 20);
        assert_eq!(pkt[0], 0x11);
        assert_eq!(pkt[1], 0xFF);
        assert_eq!(pkt[2], 0x00);
        assert_eq!(pkt[3], 0x0B);
        assert_eq!(pkt[4], 0x22);
        assert_eq!(pkt[5], 0x01);
    }

    #[test]
    fn detects_hidpp_error_frame() {
        let mut frame = [0u8; LONG_REPORT_LEN];
        frame[0] = LONG_REPORT_ID;
        frame[2] = 0xFF;
        frame[5] = 0x07;
        let err = check_error_frame(&frame).unwrap_err();
        assert!(format!("{err}").contains("Invalid function ID"));
    }
}
