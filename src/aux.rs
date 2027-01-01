use evdev::{uinput::VirtualDevice, AttributeSet, InputEvent, KeyCode, RelativeAxisCode};
use std::io;
pub const CODES: &[u16] = &[
    272, 273, 274, 275, 276, 57, 28, 1, 15, 42, 29, 56, 103, 108, 105, 106, 30, 48, 46, 32, 18, 33,
    34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44, 2, 3, 4, 5, 6,
    7, 8, 9, 10, 11, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 87, 88,
];
#[derive(Default)]
pub struct Output {
    keyboard: Option<VirtualDevice>,
    mouse: Option<VirtualDevice>,
    previous: u64,
    tablet: Option<VirtualDevice>,
    last: Option<[i32; 2]>,
}
pub fn events(old: u64, new: u64, xy: [i32; 2]) -> [Vec<InputEvent>; 2] {
    let mut batches = [vec![], vec![]];
    for (i, &code) in CODES.iter().enumerate() {
        if (old ^ new) & (1 << i) != 0 {
            batches[(i < 5) as usize].push(InputEvent::new(1, code, ((new >> i) & 1) as i32))
        }
    }
    // Finish the previous chord before starting the next one.
    batches[0].sort_by_key(
        |e| match (e.value() != 0, matches!(e.code(), 29 | 42 | 56)) {
            (false, false) => 0,
            (false, true) => 1,
            (true, true) => 2,
            (true, false) => 3,
        },
    );
    for (i, v) in xy.into_iter().enumerate() {
        if v != 0 {
            batches[1].push(InputEvent::new(2, i as u16, v))
        }
    }
    batches
}
impl Output {
    fn needs(p: &crate::bridge::Profile) -> (bool, bool) {
        let keys = p
            .map
            .iter()
            .chain(
                p.tuning
                    .layer
                    .iter()
                    .filter(|&&v| v < crate::bridge::DEST.len()),
            )
            .chain(
                p.tuning
                    .alternate
                    .iter()
                    .filter(|&&v| v < crate::bridge::DEST.len()),
            )
            .chain(p.tuning.full.iter())
            .chain(p.tuning.outer.iter())
            .chain(p.actions.motion.taps.iter())
            .chain(p.actions.motion.swipe.iter())
            .chain(p.actions.touch.iter())
            .chain(p.actions.sequences.iter().flat_map(|s| {
                s.steps
                    .iter()
                    .flat_map(|k| std::iter::once(&k.key).chain(k.chord.iter()))
            }));
        let mut keyboard = false;
        let mut mouse = matches!(p.actions.pointer, 1..=3) || p.actions.motion.flick;
        for &key in keys {
            keyboard |= key >= 23;
            mouse |= (18..23).contains(&key)
        }
        (keyboard, mouse)
    }
    fn prepare(&mut self, p: &crate::bridge::Profile) -> io::Result<()> {
        let (keyboard, mouse) = Self::needs(p);
        if keyboard && self.keyboard.is_none() {
            self.keyboard = Some(
                VirtualDevice::builder()?
                    .name("DS4Linux Keyboard")
                    .with_keys(&AttributeSet::from_iter(
                        CODES[5..].iter().copied().map(KeyCode),
                    ))?
                    .build()?,
            )
        }
        if mouse && self.mouse.is_none() {
            self.mouse = Some(
                VirtualDevice::builder()?
                    .name("DS4Linux Pointer")
                    .with_keys(&AttributeSet::from_iter(
                        CODES[..5].iter().copied().map(KeyCode),
                    ))?
                    .with_relative_axes(&AttributeSet::from_iter([
                        RelativeAxisCode::REL_X,
                        RelativeAxisCode::REL_Y,
                        RelativeAxisCode::REL_WHEEL,
                    ]))?
                    .build()?,
            )
        }
        Ok(())
    }
    pub fn absolute(&mut self, xy: Option<[i32; 2]>) -> io::Result<()> {
        if self.last != xy {
            if let Some(t) = self.tablet.as_mut() {
                if let Some([x, y]) = xy {
                    t.emit(&[
                        InputEvent::new(1, 320, 1),
                        InputEvent::new(3, 0, x),
                        InputEvent::new(3, 1, y),
                    ])?;
                } else {
                    t.emit(&[InputEvent::new(1, 320, 0)])?;
                }
            }
            self.last = xy;
        }
        Ok(())
    }
    pub fn release_all(&mut self) -> io::Result<()> {
        self.absolute(None)?;
        self.apply(0, [0; 2])
    }
    pub fn configure(&mut self, p: &crate::bridge::Profile) -> io::Result<()> {
        self.release_all()?;
        if p.actions.pointer == 5 && self.tablet.is_none() {
            use evdev::{AbsInfo, AbsoluteAxisCode, UinputAbsSetup};
            let mut b = VirtualDevice::builder()?
                .name("DS4Linux Absolute Pen")
                .with_keys(&AttributeSet::from_iter([
                    KeyCode::BTN_TOOL_PEN,
                    KeyCode::BTN_TOUCH,
                ]))?;
            for (axis, res) in [
                (AbsoluteAxisCode::ABS_X, 650),
                (AbsoluteAxisCode::ABS_Y, 1300),
            ] {
                b = b.with_absolute_axis(&UinputAbsSetup::new(
                    axis,
                    AbsInfo::new(0, 0, 65535, 0, 0, res),
                ))?;
            }
            self.tablet = Some(b.build()?);
        }
        self.prepare(p)
    }
    pub fn scroll(&mut self, n: i32) -> io::Result<()> {
        if n != 0 {
            if let Some(d) = self.mouse.as_mut() {
                d.emit(&[InputEvent::new(2, 8, n)])?;
            }
        }
        Ok(())
    }
    pub fn apply(&mut self, mask: u64, xy: [i32; 2]) -> io::Result<()> {
        if self.previous == mask && xy == [0; 2] {
            return Ok(());
        }
        let batches = events(self.previous, mask, xy);
        self.previous = mask;
        for (i, dev) in [&mut self.keyboard, &mut self.mouse]
            .into_iter()
            .enumerate()
        {
            if !batches[i].is_empty() {
                if let Some(d) = dev {
                    d.emit(&batches[i])?
                }
            }
        }
        Ok(())
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        let _ = self.absolute(None);
        let _ = self.apply(0, [0; 2]);
    }
}
#[test]
fn transitions() {
    assert_eq!(crate::bridge::DEST.len(), 18 + CODES.len());
    let mask = 1 | (1 << 5);
    let [k, m] = events(0, mask, [4, -3]);
    assert_eq!((k[0].code(), k[0].value()), (57, 1));
    assert_eq!(m.len(), 3);
    assert_eq!(m[0].code(), 272);
    assert_eq!(m[2].value(), -3);
    assert!(events(mask, mask, [0; 2]).iter().all(Vec::is_empty));
    assert!(events(mask, 0, [0; 2])
        .iter()
        .flatten()
        .all(|e| e.value() == 0));
}
#[test]
#[ignore]
fn virtual_peripherals() {
    let mut p = crate::bridge::Profile::default();
    p.map[0] = 23;
    p.actions.pointer = 1;
    let mut out = Output::default();
    out.configure(&p).unwrap();
    p.actions.pointer = 5;
    out.configure(&p).unwrap();
    for (device, key) in [
        (out.tablet.as_mut().unwrap(), 320),
        (out.keyboard.as_mut().unwrap(), 57),
        (out.mouse.as_mut().unwrap(), 272),
    ] {
        let path = device
            .enumerate_dev_nodes_blocking()
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        let supported =
            std::fs::read_to_string(device.get_syspath().unwrap().join("capabilities/key"))
                .unwrap();
        assert!(!supported.trim().is_empty());
        println!("{} registered for class code {key}", path.display());
    }
}

#[test]
fn alternate_only() {
    let mut p = crate::bridge::Profile::default();
    p.tuning.second = 4;
    for (key, expected) in [(23, (true, false)), (18, (false, true))] {
        p.tuning.alternate[1] = key;
        assert_eq!(Output::needs(&p), expected);
    }
}
#[test]
fn modifier_order() {
    let keys = (1 << 10) | (1 << 5);
    let codes = |a, b| {
        events(a, b, [0; 2])[0]
            .iter()
            .map(|x| x.code())
            .collect::<Vec<_>>()
    };
    assert_eq!(codes(0, keys), [29, 57]);
    assert_eq!(codes(keys, 0), [57, 29]);
}

#[test]
fn release_resets_pen_and_keys() {
    let mut out = Output {
        last: Some([200, 100]),
        previous: 0x180,
        mouse: None,
        keyboard: None,
        tablet: None,
    };
    out.release_all().unwrap();
    assert_eq!(out.last, None);
    assert_eq!(out.previous, 0);
}
