// Windows uses a separate shared HID handle for each reader.
use super::{crc, parse_for, Frame};
use hidapi::{BusType, HidApi, HidDevice};
use std::{io, path::PathBuf};
pub struct Device {
    pub identity: String,
    pub node: PathBuf,
    pub pid: u16,
    pub bt: bool,
    pub rejected: std::cell::Cell<u64>,
    pub hid: HidDevice,
    power: std::cell::RefCell<Option<String>>,
}
impl Device {
    #[cfg(test)]
    pub fn open() -> io::Result<Self> {
        Self::select(None)
    }
    pub fn select(want: Option<&str>) -> io::Result<Self> {
        Self::matching(|id| want.is_none_or(|w| w == id))
    }
    pub fn matching(accept: impl Fn(&str) -> bool) -> io::Result<Self> {
        let api = HidApi::new().map_err(io::Error::other)?;
        let mut error =
            io::Error::other("Connect a Sony DualShock 4 or DualSense by USB or Bluetooth");
        for info in api.device_list() {
            let pid = info.product_id();
            if info.vendor_id() != 0x054c
                || !matches!(pid, 0x5c4 | 0x9cc | 0xce6 | 0xdf2)
                || info.usage_page() != 1
                || !matches!(info.usage(), 4 | 5)
            {
                continue;
            }
            let path = info.path().to_string_lossy();
            if !accept(&path) || virtual_bus(&path) {
                continue;
            }
            let bt = matches!(info.bus_type(), BusType::Bluetooth)
                || path.to_lowercase().contains("00001124");
            let hid = match info.open_device(&api) {
                Ok(v) => v,
                Err(e) => {
                    error = io::Error::other(e);
                    continue;
                }
            };
            if bt {
                let mut calibration = [0u8; 41];
                calibration[0] = if matches!(pid, 0x5c4 | 0x9cc) { 2 } else { 5 };
                let _ = hid.get_feature_report(&mut calibration);
            }
            return Ok(Self {
                identity: path.into_owned(),
                node: format!("Sony {pid:04X}").into(),
                bt,
                pid,
                hid,
                power: Default::default(),
                rejected: Default::default(),
            });
        }
        Err(error)
    }
    pub fn power(&self) -> Option<String> {
        self.power.borrow().clone()
    }
    pub fn next(&self) -> io::Result<Option<Frame>> {
        let mut b = [0u8; 1024];
        let n = self.hid.read_timeout(&mut b, 0).map_err(io::Error::other)?;
        if n == 0 {
            return Ok(None);
        }
        let size = match b[0] {
            0x11 | 0x31 if n >= 78 => 78,
            1 if self.bt && n >= 10 => 10,
            1 if n >= 64 => 64,
            _ => {
                self.rejected.set(self.rejected.get() + 1);
                return Ok(None);
            }
        };
        if size == 78 && crc(0xa1, &b[..74]).to_le_bytes() != b[74..78] {
            self.rejected.set(self.rejected.get() + 1);
            return Ok(None);
        }
        let Some(f) = parse_for(self.pid, &b[..size]) else {
            self.rejected.set(self.rejected.get() + 1);
            return Ok(None);
        };
        if !f.basic {
            let dual = matches!(self.pid, 0xce6 | 0xdf2);
            let raw = b[if dual {
                53 + usize::from(size == 78)
            } else {
                30 + 2 * usize::from(size == 78)
            }];
            let level = raw & 15;
            let status = if dual {
                raw >> 4
            } else if raw & 16 == 0 {
                0
            } else if level >= 11 {
                2
            } else {
                1
            };
            *self.power.borrow_mut() = Some(format!(
                "{}%   {}",
                (level.min(10)) * 10,
                match status {
                    0 => "Discharging",
                    1 => "Charging",
                    2 => "Full",
                    _ => "Unknown",
                }
            ));
        }
        Ok(Some(f))
    }
}

// Reject children of the virtual bus even when they share Sony USB identifiers.
fn virtual_bus(path: &str) -> bool {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    let Some((id, _)) = path.rsplit_once("#{") else {
        return false;
    };
    let id: Vec<u16> = id
        .trim_start_matches(r"\\?\")
        .replace('#', r"\")
        .encode_utf16()
        .chain([0])
        .collect();
    let mut node = 0;
    // Configuration Manager copies into the caller's bounded buffers.
    unsafe {
        if CM_Locate_DevNodeW(&mut node, id.as_ptr(), 0) != 0 {
            return false;
        }
        for _ in 0..10 {
            let mut parent = 0;
            if CM_Get_Parent(&mut parent, node, 0) != 0 {
                break;
            }
            let mut name = [0; 256];
            if CM_Get_Device_IDW(parent, name.as_mut_ptr(), 256, 0) == 0
                && String::from_utf16_lossy(&name)
                    .to_ascii_uppercase()
                    .contains("VIGEM")
            {
                return true;
            }
            node = parent;
        }
    }
    false
}
