#[cfg(not(windows))]
use crate::pad::Device;
use crate::pad::{crc, Frame};
#[cfg(not(windows))]
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    time::Instant,
};
#[cfg(not(windows))]
pub fn vendor(pid: u16) -> u16 {
    match pid {
        0x2006 | 0x2007 | 0x2009 => 0x57e,
        0x1000 | 0x1007 | 0x1004 => 0x1532,
        0xd01 | 0xd02 | 0xd08 => 0x146b,
        0xee | 0x84 => 0xf0d,
        _ => 0x54c,
    }
}
pub fn ds3(b: &[u8]) -> Option<Frame> {
    if b.len() < 26 || b[0] != 1 {
        return None;
    }
    let mut buttons = (b[2] as u32 & 15) << 8 | ((b[4] & 1) as u32) << 12;
    for (i, j) in [7, 6, 5, 4, 2, 3, 0, 1].into_iter().enumerate() {
        buttons |= (((b[3] >> j) & 1) as u32) << i
    }
    if let Some(n) = [1, 3, 2, 6, 4, 12, 8, 9]
        .iter()
        .position(|v| *v == b[2] >> 4)
    {
        buttons |= 1 << (14 + n)
    }
    Some(Frame {
        buttons,
        axis: b[6..10].try_into().ok()?,
        trigger: [b[18], b[19]],
        basic: true,
        ..Default::default()
    })
}
pub fn dual(bt: bool, rgb: Option<[u8; 3]>, force: Option<[u8; 2]>, start: [u8; 2]) -> Vec<u8> {
    let mut b = vec![0; if bt { 78 } else { 48 }];
    let n = if bt {
        b[..3].copy_from_slice(&[0x31, 0, 0x10]);
        2
    } else {
        b[0] = 2;
        0
    };
    if let Some(c) = rgb {
        b[n + 2] = 4;
        b[n + 45..n + 48].copy_from_slice(&c);
    }
    if let Some(v) = force {
        b[n + 1] = 12;
        for (i, j) in [22, 11].into_iter().enumerate() {
            b[n + j] = if v[i] == 0 { 5 } else { 1 };
            b[n + j + 1] = if v[i] == 0 { 0 } else { start[i] };
            b[n + j + 2] = v[i].min(100);
        }
    }
    if bt {
        let check = crc(0xa2, &b[..74]);
        b[74..].copy_from_slice(&check.to_le_bytes())
    }
    b
}
pub fn dual_light(bt: bool, rgb: [u8; 3]) -> Vec<u8> {
    dual(bt, Some(rgb), None, [0; 2])
}
#[cfg(not(windows))]
pub struct Resistance(File, bool);
#[cfg(not(windows))]
impl Resistance {
    pub fn set(d: &Device, v: [u8; 2], start: [u8; 2]) -> io::Result<Option<Self>> {
        if v == [0; 2] || !matches!(d.pid, 0xce6 | 0xdf2) {
            return Ok(None);
        }
        let mut file = OpenOptions::new().write(true).open(&d.node)?;
        file.write_all(&dual(d.bt, None, Some(v), start))?;
        Ok(Some(Self(file, d.bt)))
    }
}
#[cfg(not(windows))]
impl Drop for Resistance {
    fn drop(&mut self) {
        let _ = self.0.write_all(&dual(self.1, None, Some([0; 2]), [0; 2]));
    }
}
#[cfg(not(windows))]
pub fn join(a: Frame, b: Frame) -> Frame {
    Frame {
        buttons: a.buttons | b.buttons,
        axis: [a.axis[0], a.axis[1], b.axis[2], b.axis[3]],
        trigger: [a.trigger[0], b.trigger[1]],
        ..a
    }
}
#[cfg(not(windows))]
pub struct Pair {
    raw: Device,
    _grab: evdev::Device,
    other: Frame,
    last: Instant,
    left: bool,
}
#[cfg(not(windows))]
impl Pair {
    pub fn new(d: &Device, grab: bool) -> io::Result<Self> {
        let want = match d.pid {
            0x2006 => 0x2007,
            0x2007 => 0x2006,
            _ => return Err(io::Error::other("Select an individual Joy-Con first")),
        };
        let mut found = vec![];
        let mut ids = std::collections::HashSet::new();
        while let Ok(other) = Device::matching(|id| !ids.contains(id)) {
            ids.insert(other.identity.clone());
            if other.pid == want {
                found.push(other)
            }
        }
        if found.len() != 1 {
            return Err(io::Error::other("Connect exactly one opposite Joy-Con"));
        }
        let mut raw = found.pop().unwrap();
        raw.lock_output()?;
        let mut physical = crate::bridge::physical(&raw)?;
        if grab {
            physical.grab()?
        }
        Ok(Self {
            raw,
            _grab: physical,
            other: Frame {
                axis: [128; 4],
                ..Default::default()
            },
            last: Instant::now(),
            left: d.pid == 0x2006,
        })
    }
    pub fn merge(&mut self, f: Frame) -> io::Result<Frame> {
        for _ in 0..16 {
            if let Some(next) = self.raw.next()? {
                self.other = next;
                self.last = Instant::now()
            } else {
                break;
            }
        }
        if self.last.elapsed().as_millis() > 500 {
            return Err(io::Error::other("Other Joy-Con stopped reporting"));
        }
        Ok(if self.left {
            join(f, self.other)
        } else {
            join(self.other, f)
        })
    }
}
#[cfg(not(windows))]
pub fn descriptor(d: &Device) -> io::Result<Vec<u8>> {
    fs::read(d.sys.join("report_descriptor"))
}
#[test]
#[cfg(not(windows))]
fn packets() {
    let mut b = [0; 49];
    b[0] = 1;
    b[2] = 0x30;
    b[3] = 64;
    b[18] = 134;
    let f = ds3(&b).unwrap();
    assert_eq!(f.buttons, 2 | (1 << 15));
    assert_eq!(f.trigger[0], 134);
    let b = dual(true, Some([4, 5, 6]), Some([25, 70]), [42, 53]);
    assert_eq!((b[25], b[14]), (42, 53));
    assert_eq!(&b[47..50], &[4, 5, 6]);
    assert_eq!((b[26], b[15]), (25, 70));
    assert_eq!(crc(0xa2, &b[..74]).to_le_bytes(), b[74..]);
    let a = Frame {
        axis: [1, 2, 0, 0],
        ..f
    };
    let b = Frame {
        axis: [0, 0, 3, 4],
        ..f
    };
    assert_eq!(join(a, b).axis, [1, 2, 3, 4]);
}
#[test]
fn trigger_off() {
    for bt in [false, true] {
        let n = if bt { 2 } else { 0 };
        let reset = dual(bt, None, Some([0, 0]), [255, 255]);
        for side in [11, 22] {
            assert_eq!(&reset[n + side..n + side + 3], &[5, 0, 0]);
        }
        if bt {
            assert_eq!(crc(0xa2, &reset[..74]).to_le_bytes(), reset[74..]);
        }
    }
}
