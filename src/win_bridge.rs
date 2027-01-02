use super::*;
use vigem_client::{Client, TargetId, XButtons, XGamepad, XTarget};
pub const MODES: [&str; 5] = [
    "Xbox 360 (ViGEmBus)",
    "PS4 basic (ViGEmBus)",
    "Keyboard / mouse only",
    "Native passthrough",
    "PS4 extended (ViGEmBus, experimental)",
];
fn xbox(v: [i32; 19]) -> XGamepad {
    let mut b = 0;
    for (i, bit) in [
        0x1000, 0x2000, 0x4000, 0x8000, 0x100, 0x200, 0x20, 0x10, 0x400, 0x40, 0x80,
    ]
    .into_iter()
    .enumerate()
    {
        if v[i] != 0 {
            b |= bit
        }
    }
    b |= match v[17] {
        1 => 8,
        -1 => 4,
        _ => 0,
    } | match v[18] {
        1 => 2,
        -1 => 1,
        _ => 0,
    };
    XGamepad {
        buttons: XButtons(b),
        left_trigger: v[15] as u8,
        right_trigger: v[16] as u8,
        thumb_lx: v[11] as i16,
        thumb_ly: -v[12] as i16,
        thumb_rx: v[13] as i16,
        thumb_ry: -v[14] as i16,
    }
}

use vigem_client::{DS4Report, DualShock4Wired, XRequestNotification};
enum Target {
    Xbox(
        std::pin::Pin<Box<XRequestNotification>>,
        XTarget,
        Option<u32>,
    ),
    Sony(DualShock4Wired<Client>),
}
fn report(v: [i32; 19]) -> DS4Report {
    let r = crate::sony::mapped([0; 64], v, false);
    DS4Report {
        thumb_lx: r[1],
        thumb_ly: r[2],
        thumb_rx: r[3],
        thumb_ry: r[4],
        buttons: u16::from_le_bytes([r[5], r[6]]),
        special: r[7],
        trigger_l: r[8],
        trigger_r: r[9],
    }
}
impl Target {
    fn send(&mut self, v: [i32; 19], ex: Option<[u8; 63]>) -> io::Result<()> {
        match self {
            Self::Xbox(_, x, _) => x.update(&xbox(v)),
            Self::Sony(x) => {
                if let Some(bytes) = ex {
                    x.update_ex(&bytes)
                } else {
                    x.update(&report(v))
                }
            }
        }
        .map_err(io::Error::other)
    }
    fn feedback(&mut self) -> io::Result<Option<[u8; 2]>> {
        if let Self::Xbox(q, _, _) = self {
            if let Some(n) = q.as_mut().poll(false).map_err(io::Error::other)? {
                q.as_mut().request();
                return Ok(Some(
                    [n.large_motor, n.small_motor].map(|v| ((v as u16 * 100 + 127) / 255) as u8),
                ));
            }
        }
        Ok(None)
    }
}
fn target(mode: usize) -> io::Result<Option<Target>> {
    match mode {
        0 => {
            let c=Client::connect().map_err(|e|io::Error::other(format!("Xbox needs an existing ViGEmBus installation ({e}). Choose keyboard / mouse or native output.")))?;
            let mut x = XTarget::new(c, TargetId::XBOX360_WIRED);
            x.plugin().map_err(io::Error::other)?;
            x.wait_ready().map_err(io::Error::other)?;
            let mut q = Box::pin(x.request_notification().map_err(io::Error::other)?);
            q.as_mut().request();
            let index = x.get_user_index().ok().filter(|i| *i < 4);
            Ok(Some(Target::Xbox(q, x, index)))
        }
        1 | 4 => {
            let mut x = DualShock4Wired::new(
                Client::connect().map_err(io::Error::other)?,
                TargetId::DUALSHOCK4_WIRED,
            );
            x.plugin().map_err(io::Error::other)?;
            x.wait_ready().map_err(io::Error::other)?;
            Ok(Some(Target::Sony(x)))
        }
        2 | 3 => Ok(None),
        _ => Err(io::Error::other(
            "Choose a Windows output in Profiles → Controls",
        )),
    }
}
struct TriggerGuard<'a>(&'a pad::Device, bool);
impl TriggerGuard<'_> {
    fn apply(&mut self, p: &Profile) -> io::Result<()> {
        if !matches!(self.0.pid, 0xce6 | 0xdf2) {
            return Ok(());
        }
        let active = p.force != [0; 2];
        if active || self.1 {
            self.1 = true;
            write(
                self.0,
                &crate::hardware::dual(self.0.bt, None, Some(p.force), p.onset),
            )?;
            self.1 = active;
        }
        Ok(())
    }
}
impl Drop for TriggerGuard<'_> {
    fn drop(&mut self) {
        if self.1 {
            let _ = write(
                self.0,
                &crate::hardware::dual(self.0.bt, None, Some([0; 2]), [0; 2]),
            );
        }
    }
}
fn write(d: &pad::Device, bytes: &[u8]) -> io::Result<()> {
    // Native hidapi can report zero on synchronous success or include HID padding.
    let written = match d.hid.write(bytes) {
        Ok(n) => n,
        Err(e) => {
            return d
                .hid
                .send_output_report(bytes)
                .map_err(|other| io::Error::other(format!("HID output failed ({e}, {other})")))
        }
    };
    if written != 0 && written < bytes.len() {
        #[cfg(test)]
        println!(
            "Short HID write {written} of {}. Trying output report",
            bytes.len()
        );
        return d.hid.send_output_report(bytes).map_err(|e| {
            io::Error::other(format!(
                "HID output short ({written} bytes), retry failed ({e})"
            ))
        });
    }
    Ok(())
}
pub struct Light(pad::Device);
impl Light {
    pub fn open(d: &pad::Device) -> io::Result<Self> {
        Ok(Self(pad::Device::select(Some(&d.identity))?))
    }
    pub fn set(&mut self, c: [u8; 3]) -> io::Result<()> {
        write(
            &self.0,
            &if matches!(self.0.pid, 0xce6 | 0xdf2) {
                crate::hardware::dual_light(self.0.bt, c)
            } else {
                light_packet(self.0.bt, c)
            },
        )
    }
}
impl Drop for Light {
    fn drop(&mut self) {
        let _ = self.set([0, 0, 0]);
    }
}
fn motors(d: &pad::Device, gain: [u8; 2]) -> io::Result<()> {
    let dual = matches!(d.pid, 0xce6 | 0xdf2);
    let mut b = if dual {
        crate::hardware::dual_light(d.bt, [0; 3])
    } else {
        light_packet(d.bt, [0; 3])
    };
    let offset = if d.bt { 2 } else { 0 };
    b[1 + offset] = if dual { 3 } else { 1 };
    if dual {
        b[2 + offset] = 0;
    }
    for i in 0..2 {
        b[offset + 4 + i] = (gain[1 - i] as u16 * 255 / 100) as u8;
    }
    if d.bt {
        let sum = pad::crc(0xa2, &b[..74]);
        b[74..].copy_from_slice(&sum.to_le_bytes());
    }
    write(d, &b)
}
pub struct WindowsPulse(mpsc::Sender<()>, Option<thread::JoinHandle<()>>);
impl Drop for WindowsPulse {
    fn drop(&mut self) {
        let _ = self.0.send(());
        if let Some(h) = self.1.take() {
            let _ = h.join();
        }
    }
}
pub fn pulse(src: &pad::Device, gain: [u8; 2]) -> io::Result<WindowsPulse> {
    let d = pad::Device::select(Some(&src.identity))?;
    let (tx, rx) = mpsc::channel();
    motors(&d, gain)?;
    Ok(WindowsPulse(
        tx,
        Some(thread::spawn(move || {
            let _ = rx.recv_timeout(Duration::from_millis(300));
            let _ = motors(&d, [0, 0]);
        })),
    ))
}
struct MotorGuard<'a>(&'a pad::Device, bool);
impl Drop for MotorGuard<'_> {
    fn drop(&mut self) {
        if self.1 {
            let _ = motors(self.0, [0, 0]);
        }
    }
}
impl Bridge {
    pub fn slot(src: &pad::Device, mut p: Profile, slot: usize) -> io::Result<Self> {
        let d = pad::Device::select(Some(&src.identity))?;
        let folder = Bank::path()?.with_file_name("locks");
        fs::create_dir_all(&folder)?;
        let lock = fs::File::create(folder.join(format!(
            "{:08x}.lock",
            crc32fast::hash(d.identity.as_bytes())
        )))?;
        lock.try_lock()
            .map_err(|_| io::Error::other("Controller already in use by DS4Linux"))?;
        let mut gamepad = target(p.output_mode)?;
        let stats = std::sync::Arc::new(std::sync::Mutex::new(crate::scope::Live::default()));
        let meter = stats.clone();
        let (send, events) = mpsc::sync_channel(128);
        let (changes, updates) = mpsc::channel::<Profile>();
        let (stop, rx) = mpsc::channel();
        let handle = thread::Builder::new()
            .name("windows-controller".into())
            .spawn(move || {
                let _lock = lock;
                let mut engine = crate::actions::Engine::default();
                let mut aux = crate::aux::Output::default();
                let mut lights = crate::lighting::Driver::default();
                let mut last = Instant::now();
                let epoch = last;
                let mut sampled = last;
                let mut readback = None;
                let mut count = 0u8;
                let mut until = None;
                let mut game = crate::sony::Feedback::default();
                let mut sent = [0; 2];
                let mut guard = MotorGuard(&d, false);
                let mut triggers = TriggerGuard(&d, false);
                triggers.apply(&p)?;
                while let Err(mpsc::TryRecvError::Empty) = rx.try_recv() {
                    while let Ok(next) = updates.try_recv() {
                        aux.apply(0, [0; 2], 0)?;
                        if let Some(x) = gamepad.as_mut() {
                            x.send([0; 19], None)?;
                        }
                        if next.output_mode != p.output_mode {
                            gamepad = target(next.output_mode)?;
                            readback = None;
                        }
                        if guard.1 {
                            motors(&d, [0; 2])?;
                            guard.1 = false;
                        }
                        until = None;
                        game = Default::default();
                        sent = [0; 2];
                        engine = Default::default();
                        lights = Default::default();
                        if p.force != next.force || p.onset != next.onset {
                            triggers.apply(&next)?;
                        }
                        p = next;
                    }
                    if until.is_some_and(|t| Instant::now() >= t) {
                        motors(&d, [0; 2])?;
                        sent = [0; 2];
                        guard.1 = false;
                        until = None;
                    }
                    let Some(f) = d.next()? else {
                        if last.elapsed() > Duration::from_secs(1) {
                            return Err(io::Error::other("Controller stopped reporting"));
                        }
                        thread::sleep(Duration::from_millis(1));
                        continue;
                    };
                    let now = Instant::now();
                    let gap = now.duration_since(last);
                    last = now;
                    let mut out = [0; 19];
                    if p.output_mode != 3 {
                        out = engine.process(&p, f, now);
                        if let Some(x) = gamepad.as_mut() {
                            count = count.wrapping_add(1);
                            if p.output_mode == 4 && f.basic {
                                return Err(io::Error::other(
                                    "Extended PS4 requires full sensor reports",
                                ));
                            }
                            x.send(
                                out,
                                (p.output_mode == 4).then(|| {
                                    crate::sony::extended(
                                        f,
                                        out,
                                        p.native_click,
                                        count,
                                        epoch.elapsed(),
                                    )
                                }),
                            )?;
                            if let Some(raw) = x.feedback()? {
                                game.sample(raw, &p, now);
                            }
                        }
                        if p.actions.pointer == 5 {
                            aux.absolute(p.actions.motion.absolute(f))?;
                        }
                        aux.apply(engine.keys, engine.delta, engine.wheel)?;
                        for &event in &engine.events {
                            let _ = send.try_send(event);
                        }
                        game.expire(&p, now);
                        if let Some((mut levels, ms)) = engine.rumble {
                            if p.swap_motors {
                                levels.swap(0, 1)
                            }
                            for (i, v) in levels.iter_mut().enumerate() {
                                *v = (*v as u16 * p.gain[i] as u16 / 100) as u8;
                            }
                            motors(&d, levels)?;
                            sent = levels;
                            guard.1 = true;
                            until = Some(
                                now + Duration::from_millis(if p.cutoff > 0 {
                                    ms.min(p.cutoff)
                                } else {
                                    ms
                                }
                                    as u64),
                            );
                        } else if !engine.vibrating && sent != game.levels {
                            motors(&d, game.levels)?;
                            sent = game.levels;
                            guard.1 = sent != [0; 2];
                            until = None;
                        }
                    }
                    if now.duration_since(sampled) >= Duration::from_millis(100) {
                        sampled = now;
                        if let Some(Target::Xbox(_, _, index)) = &gamepad {
                            readback = Some(xinput_sample(*index, out));
                        }
                    }
                    lights.tick(&d, &p, f, (now, gap), slot, engine.led);
                    if let Ok(mut m) = meter.try_lock() {
                        m.add(gap.as_micros() as u64);
                        m.mapped = out;
                        m.record(f, out);
                        m.readback.clone_from(&readback);
                        m.gyro = Some(p.actions.gyro ^ engine.gyro_override);
                        m.color = lights.last();
                        m.error = lights.error.clone();
                    }
                }
                Ok(())
            })?;
        Ok(Self {
            stats,
            events,
            watch: None,
            switched: None,
            changes,
            stop,
            handle: Some(handle),
        })
    }
}
#[test]
fn axes() {
    let mut o = [0; 19];
    o[0] = 1;
    o[12] = -32767;
    o[15] = 237;
    o[17] = 1;
    o[18] = -1;
    let v = xbox(o);
    assert_eq!(v.buttons, XButtons(0x1009));
    assert_eq!(v.thumb_ly, 32767);
    assert_eq!(v.left_trigger, 237);
}
#[test]
fn sony_virtual_report() {
    assert_eq!(report([0; 19]), DS4Report::default());
    let mut v = [0; 19];
    v[0] = 1;
    v[8] = 1;
    v[16] = 200;
    v[17] = 1;
    v[18] = -1;
    let r = report(v);
    assert_eq!((r.buttons, r.special, r.trigger_r), (0x821, 1, 200));
}

use windows_sys::Win32::UI::Input::XboxController::{XInputGetState, XINPUT_GAMEPAD, XINPUT_STATE};
fn xinput_sample(index: Option<u32>, mut sent: [i32; 19]) -> crate::scope::Snapshot {
    let i = index.ok_or_else(|| "No XInput slot reported by driver".to_string())?;
    let mut s = XINPUT_STATE::default();
    // XInput fills the caller-owned state synchronously for a validated 0–3 slot.
    let status = unsafe { XInputGetState(i, &mut s) };
    if status != 0 {
        return Err(format!("XInput slot {} • error {status}", i + 1));
    }
    sent[8] = 0;
    Ok((decode_xinput(s.Gamepad), sent))
}
fn decode_xinput(g: XINPUT_GAMEPAD) -> [i32; 19] {
    let mut v = [0; 19];
    let pressed = |mask: u16| i32::from(g.wButtons & mask != 0);
    for (i, mask) in [4096, 8192, 16384, 32768, 256, 512, 32, 16, 0, 64, 128]
        .into_iter()
        .enumerate()
    {
        v[i] = pressed(mask);
    }
    v[11..].copy_from_slice(&[
        g.sThumbLX as i32,
        -(g.sThumbLY as i32),
        g.sThumbRX as i32,
        -(g.sThumbRY as i32),
        g.bLeftTrigger as i32,
        g.bRightTrigger as i32,
        pressed(8) - pressed(4),
        pressed(2) - pressed(1),
    ]);
    v
}
#[test]
fn readback_layout() {
    let mut expected = [1; 19];
    expected[8] = 0;
    expected[11..].copy_from_slice(&[-120, 345, 987, -32767, 60, 255, -1, 1]);
    let x = xbox(expected);
    assert_eq!(
        decode_xinput(XINPUT_GAMEPAD {
            wButtons: x.buttons.raw,
            bLeftTrigger: x.left_trigger,
            bRightTrigger: x.right_trigger,
            sThumbLX: x.thumb_lx,
            sThumbLY: x.thumb_ly,
            sThumbRX: x.thumb_rx,
            sThumbRY: x.thumb_ry
        }),
        expected
    );
    assert!(xinput_sample(None, expected).is_err());
}
