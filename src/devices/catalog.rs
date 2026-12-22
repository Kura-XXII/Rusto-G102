pub const LOGITECH_VID: u16 = 0x046D;

#[derive(Debug, Clone, Copy)]
pub struct KnownDevice {
    pub pid: u16,
    pub name: &'static str,
    pub default_min_dpi: u16,
    pub default_max_dpi: u16,
    pub default_buttons: u8,
}

/// Strictly Logitech G102 only (G203 excluded).
pub const KNOWN_DEVICES: &[KnownDevice] = &[
    KnownDevice {
        pid: 0xC092,
        name: "Logitech G102 LIGHTSYNC",
        default_min_dpi: 200,
        default_max_dpi: 8000,
        default_buttons: 6,
    },
    KnownDevice {
        pid: 0xC093,
        name: "Logitech G102 LIGHTSYNC",
        default_min_dpi: 200,
        default_max_dpi: 8000,
        default_buttons: 6,
    },
];

pub fn lookup_g102_by_pid(pid: u16) -> Option<&'static KnownDevice> {
    KNOWN_DEVICES.iter().find(|d| d.pid == pid)
}
