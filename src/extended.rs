// Linux UHID short events. Only a wired DS4's input descriptor and read-only
// calibration/version replies are used. Never forward arbitrary feature writes.
use crate::{bridge::Profile, pad::Device};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::unix::{fs::OpenOptionsExt, io::AsRawFd},
};
pub struct Extended {
    file: File,
    source: File,
    mac: [u8; 6],
    pub game: Option<[u8; 3]>,
    rumbling: bool,
}
fn mapped(mut b: [u8; 64], v: [i32; 19], native_click: bool) -> [u8; 64] {
    for i in 0..4 {
        b[i + 1] = (((v[11 + i] + 32767) * 255 + 32767) / 65534) as u8;
    }
    b[5] = match (v[17], v[18]) {
        (0, -1) => 0,
        (1, -1) => 1,
        (1, 0) => 2,
        (1, 1) => 3,
        (0, 1) => 4,
        (-1, 1) => 5,
        (-1, 0) => 6,
        (-1, -1) => 7,
        _ => 8,
    };
    for (i, k) in [2, 0, 1, 3].iter().enumerate() {
        b[5] |= (v[*k] as u8) << (i + 4)
    }
    b[6] = 0;
    for (i, k) in [4, 5, 15, 16, 6, 7, 9, 10].iter().enumerate() {
        b[6] |= u8::from(v[*k] != 0) << i
    }
    b[7] = (b[7] & if native_click { !1 } else { !3 }) | v[8] as u8;
    b[8] = v[15] as u8;
    b[9] = v[16] as u8;
    b
}
impl Extended {
    pub fn open(d: &Device, slot: usize, mode: usize) -> io::Result<Option<Self>> {
        if mode != 4 {
            return Ok(None);
        }
        if d.bt || !matches!(d.pid, 0x5c4 | 0x9cc) {
            return Err(io::Error::other("Extended HID requires a wired DS4"));
        }
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open("/dev/uhid")
            .map_err(|e| {
                io::Error::other(format!(
                    "UHID unavailable ({e}). Select DualShock 4 (evdev)."
                ))
            })?;
        let source = OpenOptions::new().read(true).write(true).open(&d.node)?;
        let desc = crate::hardware::descriptor(d)?;
        if desc.is_empty() || desc.len() > 4096 {
            return Err(io::Error::other("Invalid DS4 descriptor"));
        }
        let mut packet = vec![0; 280 + desc.len()];
        packet[..4].copy_from_slice(&11u32.to_le_bytes());
        let name = b"DS4Linux Extended";
        packet[4..4 + name.len()].copy_from_slice(name);
        packet[132..140].copy_from_slice(b"ds4linux");
        packet[260..262].copy_from_slice(&(desc.len() as u16).to_le_bytes());
        packet[262..264].copy_from_slice(&3u16.to_le_bytes());
        packet[264..268].copy_from_slice(&0x54cu32.to_le_bytes());
        packet[268..272].copy_from_slice(&(d.pid as u32).to_le_bytes());
        packet[272..276].copy_from_slice(&0x100u32.to_le_bytes());
        packet[280..].copy_from_slice(&desc);
        file.write_all(&packet)?;
        Ok(Some(Self {
            file,
            source,
            mac: [slot as u8 + 1, 0, 0, 0, 0, 2],
            game: None,
            rumbling: false,
        }))
    }
    fn feature(&self, id: u8) -> Option<Vec<u8>> {
        if id == 0x12 {
            let mut b = vec![0; 16];
            b[0] = id;
            b[1..7].copy_from_slice(&self.mac);
            return Some(b);
        }
        let len = match id {
            2 => 37,
            0xa3 => 49,
            _ => return None,
        };
        let mut data = vec![0u8; len];
        data[0] = id;
        // HIDIOCGFEATURE on Linux x86-64. Buffer and request have identical sizes.
        let n = unsafe {
            libc::ioctl(
                self.source.as_raw_fd(),
                0xc0004807 | ((len as libc::c_ulong) << 16),
                data.as_mut_ptr(),
            )
        };
        (n == len as i32).then_some(data)
    }
    pub fn tick(&mut self, input: [u8; 64], out: [i32; 19], p: &Profile) -> io::Result<()> {
        let mut request = [0u8; 4380];
        for _ in 0..12 {
            let n = match self.file.read(&mut request) {
                Ok(0) => return Err(io::Error::other("UHID stopped")),
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            };
            match u32::from_le_bytes(request[..4].try_into().unwrap()) {
                9 | 13 if n >= 10 => {
                    let get = request[0] == 9;
                    let b = if get { self.feature(request[8]) } else { None };
                    let mut r = vec![0; 12];
                    r[0] = if get { 10 } else { 14 };
                    r[4..8].copy_from_slice(&request[4..8]);
                    if let Some(bytes) = b {
                        r[10..12].copy_from_slice(&(bytes.len() as u16).to_le_bytes());
                        r.extend(bytes)
                    } else {
                        r[8] = libc::EIO as u8
                    }
                    self.file.write_all(&r)?;
                }
                6 if n >= 4103
                    && request[4] == 5
                    && u16::from_le_bytes([request[4100], request[4101]]) >= 9 =>
                {
                    if request[5] & 2 != 0 {
                        self.game = Some(request[10..13].try_into().unwrap());
                    }
                    if request[5] & 1 != 0 {
                        let mut rumble = [0u8; 32];
                        rumble[..2].copy_from_slice(&[5, 1]);
                        for i in 0..2 {
                            rumble[4 + i] =
                                (request[8 + i] as u16 * p.gain[1 - i] as u16 / 100) as u8;
                        }
                        self.source.write_all(&rumble)?;
                        self.rumbling = rumble[4] != 0 || rumble[5] != 0;
                    }
                }
                _ => {}
            }
        }
        let mut r = [0; 70];
        r[0] = 12;
        r[4] = 64;
        r[6..].copy_from_slice(&mapped(input, out, p.native_click));
        self.file.write_all(&r)
    }
}
impl Drop for Extended {
    fn drop(&mut self) {
        if self.rumbling {
            let mut b = [0; 32];
            b[..2].copy_from_slice(&[5, 1]);
            let _ = self.source.write(&b);
        }
        let _ = self.file.write(&1u32.to_le_bytes());
    }
}
#[test]
fn usb_mapping() {
    let mut b = [0; 64];
    b[0] = 1;
    b[7] = 0xfe;
    b[13] = 42;
    b[35] = 77;
    let mut v = [0; 19];
    v[0] = 1;
    v[11] = -32767;
    v[14] = 32767;
    v[16] = 90;
    v[17] = -1;
    v[18] = -1;
    let r = mapped(b, v, true);
    assert_eq!(mapped(b, v, false)[7], 252);
    v[3] = 1;
    assert_eq!(mapped(b, v, false)[5] & 128, 128);
    assert_eq!(mapped(b, v, false)[7] & 2, 0);
    assert_eq!(&r[1..10], &[0, 128, 128, 255, 39, 8, 254, 0, 90]);
    assert_eq!(&b[10..], &r[10..]);
}
