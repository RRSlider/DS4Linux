pub fn mapped(mut b: [u8; 64], v: [i32; 19], native_click: bool) -> [u8; 64] {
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

use std::time::{Duration, Instant};
#[derive(Default)]
pub struct Feedback {
    since: Option<Instant>,
    pub levels: [u8; 2],
}
impl Feedback {
    pub fn sample(&mut self, raw: [u8; 2], p: &crate::bridge::Profile, now: Instant) {
        let mut v = raw;
        if p.swap_motors {
            v.swap(0, 1)
        }
        for (n, g) in v.iter_mut().zip(p.gain) {
            *n = (*n as u16 * g as u16 / 100) as u8;
        }
        if raw == [0; 2] {
            self.since = None;
        } else {
            self.since.get_or_insert(now);
        }
        self.levels = v;
        self.expire(p, now);
    }
    pub fn expire(&mut self, p: &crate::bridge::Profile, now: Instant) -> bool {
        if p.cutoff != 0
            && self.levels != [0; 2]
            && self
                .since
                .is_some_and(|t| now.duration_since(t) >= Duration::from_millis(p.cutoff.into()))
        {
            self.levels = [0; 2];
            true
        } else {
            false
        }
    }
}
#[test]
fn feedback_limit() {
    let p = crate::bridge::Profile {
        swap_motors: true,
        gain: [50, 100],
        cutoff: 20,
        ..Default::default()
    };
    let mut f = Feedback::default();
    let t = Instant::now();
    for (ms, x, want) in [
        (0, 100, [50, 40]),
        (19, 100, [50, 40]),
        (20, 100, [0, 0]),
        (40, 100, [0, 0]),
        (41, 0, [0, 0]),
        (42, 100, [50, 40]),
    ] {
        f.sample(
            if x == 0 { [0, 0] } else { [40, x] },
            &p,
            t + Duration::from_millis(ms),
        );
        assert_eq!(f.levels, want)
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

#[cfg(any(windows, test))]
pub fn extended(
    f: crate::pad::Frame,
    v: [i32; 19],
    click: bool,
    count: u8,
    elapsed: Duration,
) -> [u8; 63] {
    let mut b = mapped([0; 64], v, false);
    b[7] |= count << 2;
    if click && f.buttons & (1 << 13) != 0 {
        b[7] |= 2;
    }
    b[10..12].copy_from_slice(&((elapsed.as_micros() * 3 / 16) as u16).to_le_bytes());
    for (pair, value) in b[13..25].as_chunks_mut::<2>().0.iter_mut().zip(f.motion) {
        pair.copy_from_slice(&value.to_le_bytes())
    }
    b[30] = 0x1a;
    b[33] = 1;
    b[34] = count;
    for (id, point) in f.touch.iter().enumerate() {
        let n = 35 + id * 4;
        if let Some((x, y)) = *point {
            b[n..n + 4].copy_from_slice(&[
                id as u8,
                x as u8,
                ((x >> 8) & 15) as u8 | (y as u8) << 4,
                (y >> 4) as u8,
            ]);
        } else {
            b[n] = 128;
        }
    }
    b[1..].try_into().unwrap()
}
#[test]
fn extended_roundtrip() {
    use crate::pad::Frame;
    let f = Frame {
        buttons: 8192,
        motion: [-32768, 32767, -5, 4, 7, 2],
        touch: [Some((1919, 941)), Some((345, 678))],
        ..Default::default()
    };
    let mut v = [0; 19];
    v[0] = 1;
    v[15] = 246;
    let mut b = [1; 64];
    b[1..].copy_from_slice(&extended(f, v, true, 255, Duration::from_micros(160)));
    let decoded = Frame::parse(&b).unwrap();
    assert_eq!(decoded.touch, f.touch);
    assert_eq!(decoded.motion, f.motion);
    assert_eq!(decoded.trigger, [246, 0]);
    assert_eq!(decoded.buttons & 8194, 8194);
    assert_eq!(b[10], 30);
    assert_eq!(extended(f, v, false, 0, Duration::ZERO)[6] & 2, 0);
}
