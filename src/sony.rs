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
