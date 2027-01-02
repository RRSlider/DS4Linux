#[cfg(not(windows))]
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
};

pub const KEYS: [&str; 22] = [
    "Square", "Cross", "Circle", "Triangle", "L1", "R1", "L2", "R2", "Share", "Options", "L3",
    "R3", "PS", "Pad", "N", "NE", "E", "SE", "S", "SW", "W", "NW",
];
#[derive(Clone, Copy, Default, Debug)]
pub struct Frame {
    pub basic: bool,
    pub axis: [u8; 4],
    pub trigger: [u8; 2],
    pub buttons: u32,
    pub motion: [i16; 6],
    pub touch: [Option<(u16, u16)>; 2],
}
pub fn crc(seed: u8, data: &[u8]) -> u32 {
    let mut hash = crc32fast::Hasher::new();
    hash.update(&[seed]);
    hash.update(data);
    hash.finalize()
}
impl Frame {
    pub fn parse(b: &[u8]) -> Option<Self> {
        if b.len() == 78 && b[0] == 0x11 {
            if crc(0xa1, &b[..74]).to_le_bytes() != b[74..] {
                return None;
            }
            if b[35] > 4 {
                return None;
            }
            let mut usb = [0u8; 64];
            usb[0] = 1;
            usb[1..34].copy_from_slice(&b[3..36]);
            if b[35] > 0 {
                let idx = 36 + (b[35] as usize - 1) * 9;
                usb[34..43].copy_from_slice(&b[idx..idx + 9]);
                usb[33] = 1;
            }
            return Self::parse(&usb);
        }
        if b.len() == 10 && b[0] == 1 {
            let mut usb = [0u8; 64];
            usb[..10].copy_from_slice(b);
            return Self::parse(&usb).map(|mut f| {
                f.basic = true;
                f
            });
        }
        if b.len() != 64 || b[0] != 1 || b[33] > 3 {
            return None;
        }
        let base = 35 + (b[33].saturating_sub(1) as usize) * 9;
        let hat = b[5] & 15;
        let mut buttons = (b[5] >> 4) as u32 | (b[6] as u32) << 4 | ((b[7] & 3) as u32) << 12;
        if hat < 8 {
            buttons |= 1 << (14 + hat)
        }
        Some(Self {
            basic: false,
            axis: b[1..5].try_into().ok()?,
            trigger: [b[8], b[9]],
            buttons,
            motion: std::array::from_fn(|i| i16::from_le_bytes([b[13 + 2 * i], b[14 + 2 * i]])),
            touch: [base, base + 4].map(|i| {
                (b[33] > 0 && b[i] & 128 == 0).then(|| {
                    (
                        b[i + 1] as u16 + 256 * (b[i + 2] & 15) as u16,
                        (b[i + 2] >> 4) as u16 + 16 * b[i + 3] as u16,
                    )
                })
            }),
        })
    }
    pub fn offset(&self, i: usize) -> f32 {
        (self.axis[i * 2] as f32 - 127.5).hypot(self.axis[2 * i + 1] as f32 - 127.5) / 1.275
    }
}
#[derive(Debug)]
pub struct History {
    pub n: u64,
    pub low: [u8; 4],
    pub high: [u8; 4],
    pub peak: [u8; 2],
    pub radius: [f32; 2],
    pub seen: u32,
    pub touched: bool,
}
impl Default for History {
    fn default() -> Self {
        Self {
            n: 0,
            low: [255; 4],
            high: [0; 4],
            peak: [0; 2],
            radius: [0.; 2],
            seen: 0,
            touched: false,
        }
    }
}
impl History {
    pub fn push(&mut self, f: Frame) {
        self.n += 1;
        self.seen |= f.buttons;
        self.touched |= f.touch.iter().any(Option::is_some);
        for i in 0..4 {
            self.low[i] = self.low[i].min(f.axis[i]);
            self.high[i] = self.high[i].max(f.axis[i]);
        }
        for i in 0..2 {
            self.peak[i] = self.peak[i].max(f.trigger[i]);
            self.radius[i] = self.radius[i].max(f.offset(i));
        }
    }
}
pub fn model(pid: u16) -> Option<&'static str> {
    match pid {
        0x268 => Some("DualShock 3"),
        0x1000 | 0x1007 | 0x1004 => Some("Razer Raiju"),
        0xd01 | 0xd02 | 0xd08 => Some("Nacon Revolution"),
        0xee | 0x84 => Some("Hori PS4"),
        0x2009 => Some("Switch Pro"),
        0x2006 => Some("Joy-Con L"),
        0x2007 => Some("Joy-Con R"),
        0x5c4 => Some("DualShock 4 V1"),
        0x9cc => Some("DualShock 4 V2"),
        0xce6 => Some("DualSense"),
        0xdf2 => Some("DualSense Edge"),
        _ => None,
    }
}
fn wireless(pid: u16, b: &[u8]) -> Option<Frame> {
    match (b.first(), b.len()) {
        (Some(1), 10 | 64) | (Some(0x11 | 0x31), 78) => parse_for(pid, b),
        _ => None,
    }
}
fn parse_for(pid: u16, b: &[u8]) -> Option<Frame> {
    if pid == 0x268 {
        return crate::hardware::ds3(b);
    }
    if matches!(pid, 0x2006 | 0x2007 | 0x2009) {
        if b.len() < 13 || !matches!(b[0], 0x30 | 0x21) {
            return None;
        }
        let bits = u32::from_le_bytes([b[3], b[4], b[5], 0]);
        let mut buttons = 0u32;
        for (i, bit) in [0, 2, 3, 1, 22, 6, 23, 7, 8, 9, 11, 10, 12, 13]
            .into_iter()
            .enumerate()
        {
            buttons |= ((bits >> bit) & 1) << i
        }
        let h = match (bits >> 16) & 15 {
            2 => 0,
            6 => 1,
            4 => 2,
            5 => 3,
            1 => 4,
            9 => 5,
            8 => 6,
            10 => 7,
            _ => 8,
        };
        if h < 8 {
            buttons |= 1 << (14 + h)
        }
        let mut axis = [128; 4];
        for i in 0..2 {
            if pid == 0x2006 && i == 1 || pid == 0x2007 && i == 0 {
                continue;
            }
            let j = 6 + 3 * i;
            axis[2 * i] = (b[j] >> 4) | (b[j + 1] << 4);
            axis[2 * i + 1] = 255 - b[j + 2];
        }
        return Some(Frame {
            basic: true,
            axis,
            buttons,
            trigger: [
                if bits & (1 << 23) != 0 { 255 } else { 0 },
                if bits & 128 != 0 { 255 } else { 0 },
            ],
            ..Default::default()
        });
    }
    if !matches!(pid, 0xce6 | 0xdf2) {
        return Frame::parse(b);
    }
    let c = match (b.len(), b.first().copied()) {
        (64, Some(1)) => &b[1..],
        (78, Some(0x31)) if crc(0xa1, &b[..74]).to_le_bytes() == b[74..] => &b[2..],
        (10, Some(1)) => return Frame::parse(b),
        _ => return None,
    };
    let mut normalized = [0u8; 64];
    normalized[0] = 1;
    normalized[1..5].copy_from_slice(&c[0..4]);
    normalized[5..8].copy_from_slice(&c[7..10]);
    normalized[8..10].copy_from_slice(&c[4..6]);
    normalized[13..25].copy_from_slice(&c[15..27]);
    normalized[33] = 1;
    normalized[35..43].copy_from_slice(&c[32..40]);
    let mut frame = Frame::parse(&normalized)?;
    // Full DualSense reports expose microphone and, on Edge, Fn and paddle buttons.
    frame.buttons |= u32::from((c[9] >> 2) & 1) << 22;
    if pid == 0xdf2 {
        frame.buttons |= u32::from(c[9] >> 4) << 23;
    }
    Some(frame)
}
#[cfg(not(windows))]
pub struct Device {
    pub rejected: u64,
    pub usb: [u8; 64],
    pub pid: u16,
    pub bt: bool,
    pub identity: String,
    pub node: PathBuf,
    pub sys: PathBuf,
    file: File,
    battery: Option<PathBuf>,
}
#[cfg(not(windows))]
impl Device {
    pub fn input_fd(&self) -> std::os::fd::RawFd {
        use std::os::fd::AsRawFd;
        self.file.as_raw_fd()
    }
    pub fn lock_output(&mut self) -> io::Result<()> {
        self.file
            .try_lock()
            .map_err(|e| io::Error::other(format!("Controller output lock unavailable: {e}")))
    }

    #[cfg(test)]
    pub fn open() -> io::Result<Self> {
        Self::select(None)
    }
    pub fn select(want: Option<&str>) -> io::Result<Self> {
        Self::matching(|id| want.is_none_or(|w| w == id))
    }
    pub fn matching(accept: impl Fn(&str) -> bool) -> io::Result<Self> {
        let mut inaccessible = None;
        let mut nodes = fs::read_dir("/sys/class/hidraw")?
            .flatten()
            .collect::<Vec<_>>();
        nodes.sort_by_key(|e| e.file_name());
        for entry in nodes {
            let path = entry.path().join("device");
            let id = fs::read_to_string(path.join("uevent"))
                .unwrap_or_default()
                .lines()
                .find(|l| l.starts_with("HID_ID="))
                .unwrap_or_default()
                .to_owned();
            let bt = id.starts_with("HID_ID=0005:");
            if !bt
                && path
                    .canonicalize()
                    .is_ok_and(|p| p.starts_with("/sys/devices/virtual/misc/uhid"))
            {
                continue;
            }
            if !bt && !id.starts_with("HID_ID=0003:") {
                continue;
            }
            let Some(pid) = id
                .rsplit(':')
                .next()
                .and_then(|p| u16::from_str_radix(p, 16).ok())
                .filter(|p| {
                    model(*p).is_some()
                        && id.contains(&format!(":{:08X}:", crate::hardware::vendor(*p)))
                })
            else {
                continue;
            };
            let identity = fs::read_to_string(path.join("uevent"))
                .unwrap_or_default()
                .lines()
                .find_map(|s| s.strip_prefix("HID_UNIQ="))
                .filter(|s| !s.is_empty())
                .map(|s| s.to_lowercase())
                .unwrap_or_else(|| {
                    path.canonicalize()
                        .unwrap_or(path.clone())
                        .display()
                        .to_string()
                });
            if !accept(&identity) {
                continue;
            }
            let file = match OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(PathBuf::from("/dev").join(entry.file_name()))
            {
                Ok(file) => file,
                Err(e) => {
                    inaccessible = Some(e);
                    continue;
                }
            };
            let battery = fs::read_dir(path.join("power_supply"))
                .ok()
                .and_then(|mut d| d.next()?.ok().map(|e| e.path()));
            return Ok(Self {
                rejected: 0,
                usb: [0; 64],
                pid,
                identity,
                bt,
                file,
                battery,
                node: PathBuf::from("/dev").join(entry.file_name()),
                sys: path,
            });
        }
        if let Some(e) = inaccessible {
            return Err(e);
        }
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Connect a DualShock 4 or DualSense via USB or Bluetooth",
        ))
    }
    pub fn disconnect_bt(&self) -> io::Result<()> {
        if !self.bt
            || self.identity.len() != 17
            || !self
                .identity
                .split(':')
                .all(|x| x.len() == 2 && x.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(io::Error::other("Bluetooth address unavailable"));
        }
        let addr = self.identity.to_uppercase();
        std::thread::spawn(move || {
            let _ = std::process::Command::new("/usr/bin/bluetoothctl")
                .args(["--timeout", "5", "disconnect", &addr])
                .output();
        });
        Ok(())
    }
    pub fn power(&self) -> Option<String> {
        let p = self.battery.as_ref()?;
        Some(format!(
            "{}%   {}",
            fs::read_to_string(p.join("capacity")).ok()?.trim(),
            fs::read_to_string(p.join("status")).ok()?.trim()
        ))
    }
    pub fn next(&mut self) -> io::Result<Option<Frame>> {
        let mut b = [0; 128];
        let res = self.file.read(&mut b);
        if matches!(res, Ok(64)) {
            self.usb.copy_from_slice(&b[..64]);
        }
        match res {
            Ok(n) if n > 0 && self.pid >= 0x2000 && !matches!(b[0], 0x21 | 0x30) => Ok(None),
            Ok(n) if self.bt && n > 0 && matches!(self.pid, 0x5c4 | 0x9cc | 0xce6 | 0xdf2) => {
                let f = wireless(self.pid, &b[..n]);
                if f.is_none() {
                    self.rejected += 1;
                }
                Ok(f)
            }
            Ok(n) => parse_for(self.pid, &b[..n]).map(Some).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "Lost HID report stream")
            }),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(None),
            Err(e) => Err(e),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed() {
        assert!(Frame::parse(&[1; 63]).is_none());
        assert!(Frame::parse(&[0; 64]).is_none())
    }
    #[test]
    fn controls() {
        let mut b = [0; 64];
        b[0] = 1;
        b[5] = 0x21;
        b[6] = 1;
        b[7] = 252;
        b[13] = 255;
        b[14] = 255;
        b[33] = 1;
        b[36] = 100;
        b[37] = 32;
        b[38] = 10;
        b[39] = 128;
        let f = Frame::parse(&b).unwrap();
        assert_eq!(f.motion[0], -1);
        assert_eq!(f.touch, [Some((100, 162)), None]);
        assert_eq!(f.buttons, 2 + 16 + (1 << 15));
    }
    #[test]
    fn ranges() {
        let mut h = History::default();
        for x in [120, 121] {
            h.push(Frame {
                axis: [129, 125, x, 119],
                trigger: [x, 0],
                ..Default::default()
            })
        }
        assert_eq!(h.low[2], 120);
        assert_eq!(h.peak[0], 121);
        assert!((h.radius[1] - 8.89).abs() < 0.01);
    }
}

#[test]
fn bt_input() {
    let mut b = [
        17, 0, 0, 128, 129, 130, 131, 40, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 100, 32, 10, 0, 0, 0, 0, 0, 0, 198, 76, 47, 100,
    ];
    let f = Frame::parse(&b).unwrap();
    assert_eq!(f.axis, [128, 129, 130, 131]);
    assert_eq!(f.buttons, 2);
    assert_eq!(f.touch[0], Some((100, 162)));
    b[4] ^= 1;
    assert!(Frame::parse(&b).is_none());
    assert!(Frame::parse(&[1; 10]).is_some());
}
#[test]
fn sony_models() {
    assert_eq!(model(0x5c4), Some("DualShock 4 V1"));
    assert_eq!(model(0xdead), None);
    let mut b = [0u8; 64];
    b[0] = 1;
    b[1..5].fill(127);
    b[5] = 88;
    b[8] = 40;
    b[16] = 64;
    b[33] = 128;
    b[37] = 128;
    let f = parse_for(0xce6, &b).unwrap();
    assert_eq!(f.buttons, 2);
    assert_eq!(f.trigger, [88, 0]);
    assert_eq!(f.motion[0], 64);
    assert_eq!(f.touch, [None, None]);
    let mut bt = [0; 78];
    bt[0] = 0x31;
    bt[2..65].copy_from_slice(&b[1..]);
    let check = crc(0xa1, &bt[..74]);
    bt[74..].copy_from_slice(&check.to_le_bytes());
    assert_eq!(parse_for(0xdf2, &bt).unwrap().buttons, 2);
    bt[9] ^= 1;
    assert!(parse_for(0xce6, &bt).is_none());
}
#[test]
fn nintendo() {
    let mut b = [0; 49];
    b[0] = 0x30;
    b[3] = 4;
    b[5] = 2;
    b[6..12].copy_from_slice(&[0, 8, 128, 0, 8, 128]);
    let f = parse_for(0x2009, &b).unwrap();
    assert_eq!(f.buttons, 2 | (1 << 14));
    assert_eq!(f.axis, [128, 127, 128, 127]);
    assert!(f.basic)
}

#[cfg(windows)]
#[path = "win_pad.rs"]
mod windows_hid;
#[cfg(windows)]
pub use windows_hid::Device;
impl Device {
    pub fn rejected_count(&self) -> u64 {
        #[cfg(windows)]
        {
            self.rejected.get()
        }
        #[cfg(not(windows))]
        {
            self.rejected
        }
    }
}
#[test]
fn wireless_recovery() {
    for (pid, id) in [(0x9cc, 0x11), (0xce6, 0x31)] {
        let mut b = [0; 78];
        b[0] = id;
        let sum = crc(0xa1, &b[..74]);
        b[74..].copy_from_slice(&sum.to_le_bytes());
        for n in 0..78 {
            assert!(wireless(pid, &b[..n]).is_none());
        }
        for i in 1..78 {
            b[i] ^= 1;
            assert!(wireless(pid, &b).is_none());
            b[i] ^= 1;
            assert!(!wireless(pid, &b).unwrap().basic);
        }
        let mut basic = [0; 10];
        basic[0] = 1;
        assert!(wireless(pid, &basic).unwrap().basic);
    }
}

#[test]
fn edge_transport() {
    let mut wired = [0_u8; 64];
    wired[0] = 1;
    wired[8] = 8;
    wired[10] = 0xf4;
    assert_eq!(parse_for(0xce6, &wired).unwrap().buttons, 1 << 22);
    let mut p = crate::bridge::Profile::default();
    p.extra[4] = 3;
    let mut packet = [0u8; 78];
    packet[0] = 0x31;
    packet[2..65].copy_from_slice(&wired[1..]);
    for i in 0..30000u32 {
        packet[9] = 8;
        packet[8] = i as u8;
        let sum = crc(0xa1, &packet[..74]);
        packet[74..].copy_from_slice(&sum.to_le_bytes());
        let f = wireless(0xdf2, &packet).unwrap();
        assert_eq!(f.buttons, 31 << 22);
        assert_eq!(p.output(f)[3], 1);
        packet[11] ^= 1;
        assert!(wireless(0xdf2, &packet).is_none());
        packet[11] ^= 1;
    }
}
