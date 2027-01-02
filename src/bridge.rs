use crate::pad::{self, Frame};
#[cfg(not(windows))]
use evdev::{uinput::VirtualDevice, *};
use serde::{Deserialize, Serialize};
#[cfg(not(windows))]
use std::os::fd::AsRawFd;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

pub const SRC: [&str; 18] = [
    "Square",
    "Cross",
    "Circle",
    "Triangle",
    "L1",
    "R1",
    "L2",
    "R2",
    "Share",
    "Options",
    "L3",
    "R3",
    "PS",
    "Touch click",
    "Up",
    "Right",
    "Down",
    "Left",
];
pub const DEST: [&str; 82] = [
    "A",
    "B",
    "X",
    "Y",
    "LB",
    "RB",
    "Back",
    "Start",
    "Guide",
    "LS",
    "RS",
    "Up",
    "Right",
    "Down",
    "Left",
    "LT",
    "RT",
    "Off",
    "Mouse left",
    "Mouse right",
    "Mouse middle",
    "Mouse back",
    "Mouse forward",
    "Key Space",
    "Key Enter",
    "Key Esc",
    "Key Tab",
    "Key Shift",
    "Key Ctrl",
    "Key Alt",
    "Key Up",
    "Key Down",
    "Key Left",
    "Key Right",
    "Key A",
    "Key B",
    "Key C",
    "Key D",
    "Key E",
    "Key F",
    "Key G",
    "Key H",
    "Key I",
    "Key J",
    "Key K",
    "Key L",
    "Key M",
    "Key N",
    "Key O",
    "Key P",
    "Key Q",
    "Key R",
    "Key S",
    "Key T",
    "Key U",
    "Key V",
    "Key W",
    "Key X",
    "Key Y",
    "Key Z",
    "Key 1",
    "Key 2",
    "Key 3",
    "Key 4",
    "Key 5",
    "Key 6",
    "Key 7",
    "Key 8",
    "Key 9",
    "Key 0",
    "Key F1",
    "Key F2",
    "Key F3",
    "Key F4",
    "Key F5",
    "Key F6",
    "Key F7",
    "Key F8",
    "Key F9",
    "Key F10",
    "Key F11",
    "Key F12",
];
#[cfg(not(windows))]
const BTN: [u16; 11] = [304, 305, 307, 308, 310, 311, 314, 315, 316, 317, 318];
#[cfg(not(windows))]
const AXES: [u16; 8] = [0, 1, 3, 4, 2, 5, 16, 17];
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Profile {
    #[serde(default)]
    pub uid: String,
    #[serde(default = "no_extra")]
    pub extra: [usize; 5],
    #[serde(default)]
    pub menu: crate::menu::Menu,
    #[serde(default)]
    pub layout: crate::layers::Layout,
    #[serde(default)]
    pub join: bool,
    #[serde(default)]
    pub force: [u8; 2],
    #[serde(default)]
    pub waveform: u8,
    #[serde(default)]
    pub shape: [u16; 4],
    #[serde(default)]
    pub texture: usize,
    #[serde(default)]
    pub tactile: bool,
    #[serde(default = "start_position")]
    pub onset: [u8; 2],
    #[serde(default)]
    pub persistent: bool,
    #[serde(default)]
    pub reserve: bool,
    #[serde(default)]
    pub output_mode: usize,
    #[serde(default)]
    pub native_click: bool,
    #[serde(default)]
    pub dpad_stick: bool,
    #[serde(default)]
    pub tuning: crate::tuning::Tuning,
    #[serde(default)]
    pub actions: crate::actions::Actions,
    pub name: String,
    pub map: [usize; 18],
    pub zone: [u8; 2],
    pub flip: [bool; 2],
    pub swap: bool,
    #[serde(default)]
    pub lighting: crate::lighting::Settings,
    pub rgb: [u8; 3],
    pub gain: [u8; 2],
    #[serde(default)]
    pub swap_motors: bool,
    #[serde(default)]
    pub cutoff: u16,
    pub grab: bool,
    #[serde(default)]
    pub curves: [i16; 2],
    #[serde(default)]
    pub flip_x: [bool; 2],
    #[serde(default)]
    pub center: [i8; 4],
}
fn no_extra() -> [usize; 5] {
    [17; 5]
}
fn start_position() -> [u8; 2] {
    [35; 2]
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            uid: String::new(),
            extra: no_extra(),
            menu: Default::default(),
            layout: Default::default(),
            join: false,
            force: [0; 2],
            waveform: 0,
            shape: [0; 4],
            texture: 0,
            tactile: false,
            onset: start_position(),
            persistent: false,
            reserve: false,
            name: "Standard".into(),
            output_mode: if cfg!(windows) { 2 } else { 0 },
            native_click: false,
            dpad_stick: false,
            tuning: crate::tuning::Tuning::current(),
            actions: Default::default(),
            map: [2, 0, 1, 3, 4, 5, 15, 16, 6, 7, 9, 10, 8, 17, 11, 12, 13, 14],
            zone: [10; 2],
            flip: [false; 2],
            swap: false,
            lighting: Default::default(),
            rgb: [20, 110, 190],
            gain: [70; 2],
            swap_motors: false,
            cutoff: 0,
            grab: !cfg!(windows),
            curves: [0; 2],
            flip_x: [false; 2],
            center: [0; 4],
        }
    }
}
#[derive(Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Bank {
    pub list: Vec<Profile>,
    pub index: usize,
}
impl Bank {
    pub fn named_target(&self, name: &str) -> Option<usize> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let mut found = self
            .list
            .iter()
            .enumerate()
            .filter(|(_, p)| p.name.trim() == name);
        let (idx, _) = found.next()?;
        found.next().is_none().then_some(idx)
    }
    pub fn rules_for(&self, slot: usize) -> Self {
        let mut b = self.clone();
        for p in &mut b.list {
            if p.actions.player != 0 && p.actions.player as usize != slot + 1 {
                p.actions.game.clear()
            }
        }
        b
    }
    pub fn conflict(&self) -> Option<String> {
        let mut games = std::collections::HashSet::new();
        for p in &self.list {
            if !p.layout.valid() {
                return Some(format!(
                    "{} has invalid or duplicate tap and hold bindings",
                    p.name
                ));
            }
            if p.menu.mode == 2 && p.actions.pointer == 5 {
                return Some(format!(
                    "{} uses both absolute pointer and touch grid. Choose one.",
                    p.name
                ));
            }
            let mut used = std::collections::HashSet::new();
            let mut shared = std::collections::HashSet::new();
            for s in &p.actions.sequences {
                if s.steps.is_empty() && s.trigger.special == 0 {
                    continue;
                }
                if !p.actions.overlap && !shared.insert((s.source, s.trigger.modifier)) {
                    return Some(format!("{} shares {} across actions. Enable overlapping actions explicitly or change the trigger.",p.name,SRC[s.source]));
                }
                if !used.insert((
                    s.source,
                    s.trigger.modifier,
                    s.trigger.long,
                    s.trigger.double,
                )) {
                    return Some(format!(
                        "{} has multiple sequences on {}. Choose different triggers.",
                        p.name, SRC[s.source]
                    ));
                }
            }
            for g in p
                .actions
                .game
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
            {
                let mut rule = g.to_lowercase();
                if let Some(part) = rule.strip_prefix("title:") {
                    if part.trim().is_empty() {
                        return Some("Enter a window title after title:".into());
                    }
                    rule = format!("title:{}", part.trim());
                }
                if (1..=4)
                    .filter(|i| p.actions.player == 0 || *i == p.actions.player)
                    .any(|i| !games.insert((i, rule.clone())))
                {
                    return Some(format!(
                        "Duplicate game rule for {g}. Remove one under Auto Profiles."
                    ));
                }
            }
        }
        None
    }

    pub fn path() -> io::Result<PathBuf> {
        #[cfg(windows)]
        {
            std::env::var_os("APPDATA")
                .map(|d| PathBuf::from(d).join("DS4Linux/profiles.json"))
                .ok_or(io::Error::other("Missing APPDATA"))
        }
        #[cfg(not(windows))]
        let p = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .ok_or(io::Error::other("No config directory"))?;
        #[cfg(not(windows))]
        Ok(p.join("padscope/profiles.json"))
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        Self::checked(serde_json::from_slice(&fs::read(path)?)?)
    }
    pub fn checked(mut b: Self) -> io::Result<Self> {
        for p in &mut b.list {
            p.tuning.upgrade();
            // Before 4.0, omitted temporary-profile timers deserialized as zero.
            if p.actions.seconds == 0 && p.actions.temporary.is_empty() {
                p.actions.seconds = 10;
            }
            for (field, value, min, max) in [
                ("cutoff", p.cutoff, 0, 5000),
                ("actions.hold_ms", p.actions.hold_ms, 100, 2000),
                ("actions.double_ms", p.actions.double_ms, 100, 800),
                ("actions.seconds", p.actions.seconds, 1, 600),
            ] {
                if !(min..=max).contains(&value) {
                    return Err(io::Error::other(format!(
                        "{} / {field} = {value}, expected {min}–{max}",
                        p.name
                    )));
                }
            }
        }
        if b.index >= b.list.len()
            || b.list.iter().any(|p| {
                p.extra.iter().any(|&x| x >= DEST.len())
                    || !p.menu.valid()
                    || (p.menu.mode == 2 && p.actions.pointer == 5)
                    || !p.layout.valid()
                    || p.shape[..2]
                        .iter()
                        .any(|&x| x != 0 && !(35..=200).contains(&x))
                    || p.shape[2..].iter().any(|&x| x > 100)
                    || p.waveform > 100
                    || p.texture > 2
                    || p.force.iter().any(|&x| x > 100)
                    || p.curves.iter().any(|n| !(-75..=150).contains(n))
                    || p.center.iter().any(|v| v.unsigned_abs() > 24)
                    || p.output_mode > 4
                    || !p.tuning.valid()
                    || !p.actions.valid()
                    || p.map.iter().any(|&v| v >= DEST.len())
                    || p.zone.iter().any(|&v| v > 50)
                    || p.gain.iter().any(|&v| v > 100)
            })
        {
            return Err(io::Error::other("Invalid profile settings"));
        }
        Ok(b)
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        Self::checked(self.clone())?;
        if let Some(msg) = self.conflict() {
            return Err(io::Error::other(msg));
        }
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
        let mut file = fs::File::create_new(&tmp)?;
        let result = (|| {
            file.write_all(&serde_json::to_vec_pretty(self)?)?;
            file.sync_all()?;
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}
impl Profile {
    pub fn desktop() -> Self {
        let mut p = Self {
            name: "Desktop".to_owned(),
            output_mode: 2,
            ..Self::default()
        };
        p.actions.pointer = 2;
        p.map[1] = 18;
        p.map[2] = 19;
        p.map[14..18].copy_from_slice(&[30, 33, 31, 32]);
        p
    }
    pub fn link_key(&self) -> String {
        if self.uid.is_empty() {
            self.name.clone()
        } else {
            format!("id:{}", self.uid)
        }
    }
    pub fn ensure_id(&mut self) {
        if self.uid.is_empty() {
            #[cfg(windows)]
            {
                self.uid = format!(
                    "{:x}-{:x}",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos()
                );
            }
            #[cfg(not(windows))]
            {
                self.uid = std::fs::read_to_string("/proc/sys/kernel/random/uuid")
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
            }
        }
    }

    #[cfg(test)]
    pub fn output(&self, f: Frame) -> [i32; 19] {
        self.mapped(f).0
    }
    pub fn corrected(&self, f: Frame, i: usize) -> [f32; 2] {
        std::array::from_fn(|j| {
            let k = i * 2 + j;
            let c = 127.5 + self.center[k] as f32;
            let d = f.axis[k] as f32 - c;
            if d.abs() <= 0.5 {
                return 0.;
            }
            d / if d < 0. { c } else { 255. - c }
        })
    }
    pub fn mapped(&self, f: Frame) -> ([i32; 19], u64) {
        self.with_map(f, self.tuning.bindings(self, f))
    }
    pub fn with_map(&self, f: Frame, map: [usize; 18]) -> ([i32; 19], u64) {
        let mut out = [0; 19];
        let mut b = [0; DEST.len()];
        for (i, k) in self.extra.iter().enumerate() {
            if f.buttons & (1 << (22 + i)) != 0 {
                b[*k] = 255;
            }
        }
        for i in 0..2 {
            if self.tuning.outer[i] != 17 {
                let [x, y] = self.tuning.precise[i].stick(self, i, f);
                if x.hypot(y) >= self.tuning.radius[i] as f32 / 100. {
                    b[self.tuning.outer[i]] = 255;
                }
            }
        }
        for (i, &dst) in map.iter().enumerate() {
            let v = match i {
                6 | 7 => {
                    let j = i - 6;
                    let v = self.tuning.trigger(j, f.trigger[j]);
                    if v == 255 && !self.tuning.muted(i, f) && !self.layout.consumes_trigger(i) {
                        b[self.tuning.full[j]] = 255
                    }
                    if v == 255
                        && matches!(
                            self.tuning.precise[j].stage,
                            crate::precision::Stage::Exclusive | crate::precision::Stage::Hip
                        )
                        && self.tuning.full[j] != 17
                    {
                        0
                    } else if matches!(dst, 15 | 16) {
                        (v as i32 * self.tuning.precise[j].trigger_limit as i32 + 50) / 100
                    } else if v >= self.tuning.threshold[j] {
                        255
                    } else {
                        0
                    }
                }
                14..=17 => {
                    let k = (i - 14) * 2;
                    if [k, (k + 7) % 8, (k + 1) % 8]
                        .iter()
                        .any(|j| f.buttons & (1 << (14 + j)) != 0)
                    {
                        255
                    } else {
                        0
                    }
                }
                _ => {
                    if f.buttons & (1 << i) != 0 {
                        255
                    } else {
                        0
                    }
                }
            };
            b[dst] = b[dst].max(v);
        }
        for i in 0..11 {
            out[i] = (b[i] >= 128) as i32
        }
        for i in 0..2 {
            let [x, y] = self.tuning.precise[i].stick(self, i, f);
            let k = 32767.;
            let j = 11 + 2 * (i ^ self.swap as usize);
            out[j] = (x * k).round() as i32 * if self.flip_x[i] { -1 } else { 1 };
            out[j + 1] = (y * k).round() as i32 * if self.flip[i] { -1 } else { 1 };
        }
        out[15] = b[15];
        out[16] = b[16];
        out[17] = (b[12] / 128) - (b[14] / 128);
        out[18] = (b[13] / 128) - (b[11] / 128);
        let mut keys = 0u64;
        for (i, &v) in b[18..].iter().enumerate() {
            if v >= 128 {
                keys |= 1 << i
            }
        }
        (out, keys)
    }
}
#[cfg(not(windows))]
pub const MODES: [&str; 5] = [
    "Xbox 360",
    "DualShock 4 (evdev)",
    "Keyboard / mouse only",
    "Native passthrough",
    "Extended USB HID (experimental)",
];
#[cfg(test)]
#[cfg(not(windows))]
fn xbox() -> io::Result<VirtualDevice> {
    gamepad(false)
}
#[cfg(not(windows))]
fn virtual_pad(mode: usize) -> io::Result<Option<VirtualDevice>> {
    if mode > 1 {
        Ok(None)
    } else {
        gamepad(mode == 1).map(Some)
    }
}
#[cfg(not(windows))]
pub(crate) fn ps4_product() -> u16 {
    // SDL can discard an evdev pad when HIDAPI already handles its USB ID.
    // Prefer the original virtual identity unless a real V2 is attached.
    let v2 = fs::read_dir("/sys/class/hidraw")
        .into_iter()
        .flatten()
        .flatten()
        .any(|node| {
            fs::read_to_string(node.path().join("device/uevent")).is_ok_and(|s| {
                s.lines()
                    .any(|l| l.starts_with("HID_ID=") && l.ends_with(":0000054C:000009CC"))
            })
        });
    if v2 {
        0x05c4
    } else {
        0x09cc
    }
}
#[cfg(not(windows))]
fn gamepad(ds4: bool) -> io::Result<VirtualDevice> {
    let keys = AttributeSet::from_iter(BTN.map(KeyCode));
    let mut v = VirtualDevice::builder()?
        .name(if ds4 {
            "DS4Linux Wireless Controller"
        } else {
            "DS4Linux Xbox 360 Controller"
        })
        .input_id(if ds4 {
            InputId::new(BusType::BUS_USB, 0x54c, ps4_product(), 0x8111)
        } else {
            InputId::new(BusType::BUS_USB, 0x45e, 0x28e, 0x114)
        })
        .with_keys(&keys)?
        .with_ff(&AttributeSet::from_iter([FFEffectCode::FF_RUMBLE]))?
        .with_ff_effects_max(8);
    for code in AXES {
        let (min, max) = match code {
            2 | 5 => (0, 255),
            16 | 17 => (-1, 1),
            _ if ds4 => (0, 255),
            _ => (-32767, 32767),
        };
        v = v.with_absolute_axis(&UinputAbsSetup::new(
            AbsoluteAxisCode(code),
            AbsInfo::new(
                if ds4 && matches!(code, 0 | 1 | 3 | 4) {
                    128
                } else {
                    0
                },
                min,
                max,
                0,
                0,
                0,
            ),
        ))?;
    }
    v.build()
}
#[cfg(not(windows))]
fn readback(v: &mut VirtualDevice, reader: &mut Option<Device>) -> io::Result<[i32; 19]> {
    if reader.is_none() {
        let path = v
            .enumerate_dev_nodes_blocking()?
            .next()
            .ok_or(io::Error::other("No evdev node yet"))??;
        let dev = Device::open(path)?;
        if !dev.name().unwrap_or("").starts_with("DS4Linux ") {
            return Err(io::Error::other("Output changed"));
        }
        *reader = Some(dev);
    }
    let d = reader.as_ref().unwrap();
    let abs = d.get_abs_state()?;
    let keys = d.get_key_state()?;
    Ok(std::array::from_fn(|i| {
        if i < 11 {
            i32::from(keys.contains(KeyCode(BTN[i])))
        } else {
            abs[AXES[i - 11] as usize].value
        }
    }))
}
#[cfg(not(windows))]
fn send_virtual(
    v: &mut Option<VirtualDevice>,
    mode: usize,
    mut state: [i32; 19],
    prev: &mut [i32; 19],
) -> io::Result<()> {
    if let Some(v) = v {
        if mode == 1 {
            for n in &mut state[11..15] {
                *n = ((*n + 32767) * 255 + 32767) / 65534;
            }
        }
        emit(v, state, prev)?;
    }
    Ok(())
}
#[cfg(not(windows))]
fn emit(v: &mut VirtualDevice, state: [i32; 19], prev: &mut [i32; 19]) -> io::Result<()> {
    if *prev == state {
        return Ok(());
    }
    let mut events = [InputEvent::new(0, 0, 0); 19];
    let mut count = 0;
    for (i, &value) in state.iter().enumerate() {
        if value != prev[i] {
            events[count] = if i < 11 {
                InputEvent::new(1, BTN[i], value)
            } else {
                InputEvent::new(3, AXES[i - 11], value)
            };
            count += 1;
        }
    }
    v.emit(&events[..count])?;
    *prev = state;
    Ok(())
}
#[cfg(not(windows))]
pub(crate) fn physical(d: &pad::Device) -> io::Result<Device> {
    for dir in fs::read_dir(d.sys.join("input"))?.flatten() {
        for node in fs::read_dir(dir.path())?.flatten() {
            if node.file_name().to_string_lossy().starts_with("event") {
                if let Ok(dev) = Device::open(PathBuf::from("/dev/input").join(node.file_name())) {
                    if dev
                        .supported_keys()
                        .is_some_and(|k| k.contains(KeyCode::BTN_SOUTH))
                        && dev.input_id().vendor() == crate::hardware::vendor(d.pid)
                        && dev.input_id().product() == d.pid
                    {
                        return Ok(dev);
                    }
                }
            }
        }
    }
    Err(io::Error::other("No matching gamepad event node"))
}
#[cfg(not(windows))]
fn wait_input(raw: &pad::Device, v: Option<&VirtualDevice>) -> io::Result<bool> {
    let mut fds = [raw.input_fd(), v.map_or(-1, AsRawFd::as_raw_fd)].map(|fd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    });
    // Both descriptors remain borrowed until poll returns. Bound the wait for stop and profile updates.
    let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, 8) };
    if n < 0 {
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
    if fds[1].revents & (libc::POLLNVAL | libc::POLLERR | libc::POLLHUP) != 0 {
        return Err(io::Error::other("Virtual output disconnected"));
    }
    Ok(fds[1].revents & libc::POLLIN != 0)
}
#[cfg(not(windows))]
struct FeedbackSlot {
    data: FFEffectData,
    kernel: Option<FFEffect>,
    until: Option<Instant>,
    original: FFEffectData,
}
#[cfg(not(windows))]
fn scale_feedback(data: &mut FFEffectData, p: &Profile) {
    if let FFEffectKind::Rumble {
        strong_magnitude: a,
        weak_magnitude: b,
    } = &mut data.kind
    {
        if p.swap_motors {
            std::mem::swap(a, b);
        }
        if p.cutoff > 0 && (data.replay.length == 0 || data.replay.length > p.cutoff) {
            data.replay.length = p.cutoff;
        }
        *a = (*a as u32 * p.gain[0] as u32 / 100) as u16;
        *b = (*b as u32 * p.gain[1] as u32 / 100) as u16;
    }
}
#[cfg(not(windows))]
fn deadline(data: FFEffectData, n: i32) -> Instant {
    let ms = if data.replay.length == 0 {
        5000
    } else {
        u32::from(data.replay.length)
            .saturating_mul(n as u32)
            .min(5000)
    };
    Instant::now() + Duration::from_millis((ms + u32::from(data.replay.delay)).into())
}
#[cfg(not(windows))]
fn play_wave(w: &crate::haptics::Stream, i: usize, data: FFEffectData, count: i32) {
    if let FFEffectKind::Rumble {
        strong_magnitude,
        weak_magnitude,
    } = data.kind
    {
        let ms = if data.replay.length == 0 {
            5000
        } else {
            u32::from(data.replay.length)
        };
        w.repeat(
            i,
            [strong_magnitude, weak_magnitude].map(|n| n as f32 / 65535.),
            data.replay.delay,
            ms,
            count.max(1) as u32,
        );
    }
}
#[cfg(not(windows))]
fn feedback(
    wave: Option<&crate::haptics::Stream>,
    v: &mut VirtualDevice,
    d: &mut Device,
    slots: &mut [Option<FeedbackSlot>; 8],
    p: &Profile,
) -> io::Result<()> {
    let events: Vec<_> = v.fetch_events()?.collect();
    for e in events {
        match e.destructure() {
            EventSummary::UInput(ev, UInputCode::UI_FF_UPLOAD, ..) => {
                let mut request = v.process_ff_upload(ev)?;
                request.set_retval(-libc::EINVAL);
                let id = if request.effect_id() < 0 {
                    slots.iter().position(Option::is_none)
                } else {
                    Some(request.effect_id() as usize)
                };
                let Some(i) = id.filter(|&i| i < 8) else {
                    continue;
                };
                let original = request.effect();
                let mut data = original;
                if matches!(data.kind, FFEffectKind::Rumble { .. }) {
                    scale_feedback(&mut data, p);
                    let until = slots[i]
                        .as_ref()
                        .and_then(|s| s.until)
                        .filter(|t| Instant::now() < *t);
                    let kernel = if wave.is_none() {
                        if let Some(e) = slots[i].as_mut().and_then(|s| s.kernel.as_mut()) {
                            if e.update(data).is_err() {
                                continue;
                            }
                            slots[i].as_mut().unwrap().kernel.take()
                        } else {
                            let Ok(e) = d.upload_ff_effect(data) else {
                                continue;
                            };
                            Some(e)
                        }
                    } else {
                        None
                    };
                    slots[i] = Some(FeedbackSlot {
                        data,
                        kernel,
                        until: until.map(|_| deadline(data, 1)),
                        original,
                    });
                    if let Some(w) = wave.filter(|_| until.is_some()) {
                        play_wave(w, i, data, 1);
                    }
                    request.set_effect_id(i as i16);
                    request.set_retval(0)
                }
            }
            EventSummary::UInput(ev, UInputCode::UI_FF_ERASE, ..) => {
                let mut req = v.process_ff_erase(ev)?;
                if let Some(slot) = slots.get_mut(req.effect_id() as usize) {
                    if let Some(w) = wave {
                        w.stop(req.effect_id() as usize);
                    }
                    *slot = None;
                    req.set_retval(0)
                }
            }
            EventSummary::ForceFeedback(_, id, n) => {
                if let Some(Some(effect)) = slots.get_mut(id.0 as usize) {
                    let count = if p.cutoff > 0 { 1 } else { n };
                    effect.until = if n > 0 {
                        Some(deadline(effect.data, count))
                    } else {
                        None
                    };
                    if let Some(w) = wave {
                        if n > 0 {
                            play_wave(
                                w,
                                id.0 as usize,
                                effect.data,
                                if p.cutoff > 0 { 1 } else { n },
                            );
                        } else {
                            w.stop(id.0 as usize);
                        }
                    } else if n > 0 {
                        if effect.kernel.is_none() {
                            effect.kernel = Some(d.upload_ff_effect(effect.data)?);
                        }
                        if let Some(e) = effect.kernel.as_mut() {
                            e.play(if p.cutoff > 0 { 1 } else { n })?;
                        }
                    } else if let Some(e) = effect.kernel.as_mut() {
                        e.stop()?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}
#[cfg(windows)]
#[path = "win_bridge.rs"]
mod win;
#[cfg(windows)]
pub use win::{pulse, Light, WindowsPulse, MODES};
pub struct Bridge {
    pub events: mpsc::Receiver<usize>,
    pub stats: std::sync::Arc<std::sync::Mutex<crate::scope::Live>>,
    watch: Option<mpsc::Sender<()>>,
    pub switched: Option<mpsc::Receiver<usize>>,

    pub changes: mpsc::Sender<Profile>,
    stop: mpsc::Sender<()>,
    handle: Option<thread::JoinHandle<io::Result<()>>>,
}
impl Bridge {
    pub fn configured(src: &pad::Device, bank: &Bank) -> io::Result<Self> {
        if let Some(msg) = bank.conflict() {
            return Err(io::Error::other(msg));
        }
        Self::configured_slot(src, bank, 0)
    }
    pub fn configured_slot(src: &pad::Device, bank: &Bank, slot: usize) -> io::Result<Self> {
        let mut worker = if slot == 0 {
            Self::start(src, bank.list[bank.index].clone())?
        } else {
            Self::slot(src, bank.list[bank.index].clone(), slot)?
        };
        if bank.list.iter().any(|p| !p.actions.game.trim().is_empty()) {
            let bank = bank.rules_for(slot);
            let changes = worker.changes.clone();
            let (tx, rx) = mpsc::channel();
            let (notify, events) = mpsc::channel();
            worker.watch = Some(tx);
            worker.switched = Some(events);
            thread::Builder::new()
                .name("game-profiles".into())
                .spawn(move || {
                    if bank
                        .list
                        .iter()
                        .any(|p| p.actions.game.to_lowercase().contains("steam:"))
                    {
                        #[cfg(not(windows))]
                        let _ = crate::games::steam();
                    }
                    let mut current = bank.index;
                    loop {
                        let next = crate::actions::match_running(&bank.list, bank.index);
                        if current != next {
                            if changes.send(bank.list[next].clone()).is_err()
                                || notify.send(next).is_err()
                            {
                                break;
                            }
                            current = next;
                        }
                        if !matches!(
                            rx.recv_timeout(Duration::from_millis(1000)),
                            Err(mpsc::RecvTimeoutError::Timeout)
                        ) {
                            break;
                        }
                    }
                })?;
        }
        Ok(worker)
    }

    pub fn start(src: &pad::Device, p: Profile) -> io::Result<Self> {
        Self::slot(src, p, 0)
    }
    #[cfg(not(windows))]
    pub fn slot(src: &pad::Device, p: Profile, slot: usize) -> io::Result<Self> {
        let stats = std::sync::Arc::new(std::sync::Mutex::new(crate::scope::Live::default()));
        let meter = stats.clone();
        let (send, events) = mpsc::sync_channel(128);
        let mut lights = crate::lighting::Driver::default();
        let mut raw = pad::Device::select(Some(&src.identity))?;
        raw.lock_output()?;
        if raw.node != src.node || raw.pid != src.pid {
            return Err(io::Error::other("Controller changed"));
        }
        let mut pair = if p.join && p.output_mode != 3 {
            Some(crate::hardware::Pair::new(&raw, p.grab)?)
        } else {
            None
        };
        let mut resistance = crate::hardware::Resistance::set(&raw, p.force, p.onset)?;
        let mut aux = crate::aux::Output::default();
        if p.output_mode != 3 {
            aux.configure(&p)?;
        }
        let mut d = physical(src)?;
        let mut v = virtual_pad(p.output_mode)?;
        let mut ext = crate::extended::Extended::open(&raw, slot, p.output_mode)?;
        if p.grab && p.output_mode != 3 {
            d.grab()?
        }
        let (changes, updates) = mpsc::channel::<Profile>();
        let (stop, rx) = mpsc::channel();
        let handle = thread::Builder::new()
            .name("ds4linux-input".into())
            .spawn(move || {
                let mut p = p;
                let mut haptic = crate::haptics::Driver::default();
                haptic.configure(&raw, &p);
                let mut engine = crate::actions::Engine::default();
                let mut slots: [Option<FeedbackSlot>; 8] = std::array::from_fn(|_| None);
                let mut reader = None;
                let mut check = Instant::now();
                let mut macro_fx = None;
                let mut prev = [i32::MIN; 19];
                let mut last = Instant::now();
                while let Err(mpsc::TryRecvError::Empty) = rx.try_recv() {
                    while let Ok(next) = updates.try_recv() {
                        send_virtual(&mut v, p.output_mode, [0; 19], &mut prev)?;
                        if next.output_mode == 3 {
                            aux.release_all()?
                        } else {
                            aux.configure(&next)?
                        }
                        if next.shape != p.shape
                            || next.waveform != p.waveform
                            || next.texture != p.texture
                            || next.gain != p.gain
                            || next.cutoff != p.cutoff
                            || next.swap_motors != p.swap_motors
                        {
                            for e in slots.iter_mut().flatten() {
                                e.until = None;
                                e.data = e.original;
                                scale_feedback(&mut e.data, &next);
                                if let Some(fx) = e.kernel.as_mut() {
                                    let _ = fx.stop();
                                }
                                e.kernel = None;
                            }
                        }
                        if next.output_mode != p.output_mode {
                            slots = std::array::from_fn(|_| None);
                            reader = None;
                            meter.lock().unwrap().readback = None;
                            v = virtual_pad(next.output_mode)?;
                            ext = crate::extended::Extended::open(&raw, slot, next.output_mode)?;
                            prev = [i32::MIN; 19];
                        }
                        if (p.grab && p.output_mode != 3) != (next.grab && next.output_mode != 3) {
                            if next.grab && next.output_mode != 3 {
                                d.grab()?
                            } else {
                                d.ungrab()?
                            }
                        }
                        if next.force != p.force || next.onset != p.onset {
                            drop(resistance.take());
                            resistance =
                                crate::hardware::Resistance::set(&raw, next.force, next.onset)?;
                        }
                        if next.join != p.join
                            || next.grab != p.grab
                            || next.output_mode != p.output_mode
                        {
                            pair = None;
                            if next.join && next.output_mode != 3 {
                                pair = Some(crate::hardware::Pair::new(&raw, next.grab)?)
                            }
                        }
                        drop(macro_fx.take());
                        engine = crate::actions::Engine::default();
                        lights = Default::default();
                        if let Ok(mut m) = meter.lock() {
                            m.mapped = [0; 19];
                            m.gyro = None;
                            m.error = None;
                            m.audio_error = None;
                            m.waveform = false;
                            m.test_wave = None;
                            m.readback = None;
                        }
                        p = next;
                        haptic.configure(&raw, &p);
                    }
                    for _ in 0..32 {
                        let f = match raw.next() {
                            Ok(Some(f)) => f,
                            Ok(None) if last.elapsed() <= Duration::from_millis(500) => break,
                            err => {
                                if !p.persistent || p.output_mode > 1 || p.join {
                                    return Err(err.err().unwrap_or(io::Error::other(
                                        "Controller stopped reporting",
                                    )));
                                }
                                send_virtual(&mut v, p.output_mode, [0; 19], &mut prev)?;
                                aux.release_all()?;
                                engine = Default::default();
                                lights = Default::default();
                                slots = std::array::from_fn(|_| None);
                                drop(macro_fx.take());
                                drop(resistance.take());
                                haptic = Default::default();
                                let id = raw.identity.clone();
                                let pid = raw.pid;
                                drop(raw);
                                drop(d);
                                let wait = Instant::now();
                                loop {
                                    if !matches!(
                                        rx.recv_timeout(Duration::from_millis(150)),
                                        Err(mpsc::RecvTimeoutError::Timeout)
                                    ) {
                                        return Ok(());
                                    }
                                    if let Ok(mut m) = meter.try_lock() {
                                        m.waiting = Some(wait.elapsed().as_secs());
                                        m.gyro = None;
                                        m.error = None;
                                        m.audio_error = None;
                                        m.waveform = false;
                                        m.test_wave = None;
                                        m.color = None;
                                        m.readback = None;
                                        m.mapped = [0; 19];
                                    }
                                    if !p.reserve && wait.elapsed() > Duration::from_secs(30) {
                                        return Err(io::Error::other(
                                            "Controller unavailable after 30 seconds",
                                        ));
                                    }
                                    if let Ok(mut new) = pad::Device::select(Some(&id)) {
                                        if new.pid != pid || new.lock_output().is_err() {
                                            continue;
                                        }
                                        if let Ok(mut ev) = physical(&new) {
                                            if p.grab && ev.grab().is_err() {
                                                continue;
                                            }
                                            raw = new;
                                            d = ev;
                                            resistance = crate::hardware::Resistance::set(
                                                &raw, p.force, p.onset,
                                            )?;
                                            haptic.configure(&raw, &p);
                                            meter.lock().unwrap().waiting = None;
                                            last = Instant::now();
                                            break;
                                        }
                                    }
                                }
                                break;
                            }
                        };
                        let f = if let Some(pair) = pair.as_mut() {
                            pair.merge(f)?
                        } else {
                            f
                        };
                        let now = Instant::now();
                        let gap = now.duration_since(last);
                        last = now;
                        let color = engine.led.or_else(|| {
                            if p.lighting.mode == crate::lighting::Mode::Game {
                                ext.as_ref().and_then(|e| e.game)
                            } else {
                                None
                            }
                        });
                        haptic.tick(f.buttons, &p);
                        lights.tick(&raw, &p, f, (now, gap), slot, color);
                        if let Ok(mut m) = meter.try_lock() {
                            m.add(gap.as_micros() as u64);
                            m.color = lights.last();
                            m.error.clone_from(&lights.error);
                            m.audio_error.clone_from(&haptic.error);
                            m.waveform = haptic.stream.is_some();
                            m.underruns = haptic.stream.as_ref().map_or(0, |w| {
                                w.underruns.load(std::sync::atomic::Ordering::Relaxed)
                            });
                            if let (Some(w), Some(g)) = (&haptic.stream, m.test_wave.take()) {
                                w.play(9, g.map(|x| x as f32 / 100.), 0, 300);
                            }
                        }
                        if p.output_mode == 3 {
                            continue;
                        }
                        let out = engine.process(&p, f, last);
                        if let Some((mut levels, ms)) = engine.rumble {
                            if p.swap_motors {
                                levels.swap(0, 1)
                            }
                            for (i, n) in levels.iter_mut().enumerate() {
                                *n = (*n as u16 * p.gain[i] as u16 / 100) as u8;
                            }
                            drop(macro_fx.take());
                            if let Some(w) = &haptic.stream {
                                w.play(
                                    8,
                                    levels.map(|l| l as f32 / 100.),
                                    0,
                                    u32::from(if p.cutoff > 0 { ms.min(p.cutoff) } else { ms }),
                                );
                            } else {
                                macro_fx = pulse_for(
                                    &raw,
                                    levels,
                                    if p.cutoff > 0 { ms.min(p.cutoff) } else { ms },
                                )
                                .ok();
                            }
                        }
                        if !engine.vibrating {
                            if let Some(w) = &haptic.stream {
                                w.stop(8);
                            }
                            drop(macro_fx.take());
                        }
                        for &action in &engine.events {
                            let _ = send.try_send(action);
                        }
                        if let Some(x) = ext.as_mut() {
                            x.tick(raw.usb, out, &p)?;
                        }
                        send_virtual(&mut v, p.output_mode, out, &mut prev)?;
                        if p.actions.pointer == 5 {
                            aux.absolute(p.actions.motion.absolute(f))?;
                        }
                        aux.apply(engine.keys, engine.delta)?;
                        aux.scroll(engine.wheel)?;
                        if let Ok(mut m) = meter.try_lock() {
                            m.mapped = out;
                            m.record(f, out);
                            m.gyro = Some(p.actions.gyro ^ engine.gyro_override);
                        }
                    }
                    let feedback_ready = wait_input(&raw, v.as_ref())?;
                    if let Some(dev) = v.as_mut() {
                        if feedback_ready {
                            feedback(haptic.stream.as_ref(), dev, &mut d, &mut slots, &p)?;
                        }
                        if check.elapsed() >= Duration::from_millis(100) {
                            check = Instant::now();
                            let snapshot = readback(dev, &mut reader)
                                .map(|state| (state, prev))
                                .map_err(|e| e.to_string());
                            if snapshot.is_err() {
                                reader = None;
                            }
                            if let Ok(mut m) = meter.try_lock() {
                                m.readback = Some(snapshot);
                            }
                        }
                    }
                }
                send_virtual(&mut v, p.output_mode, [0; 19], &mut prev)?;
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
    #[cfg(not(windows))]
    pub fn preview_wave(&self, gain: [u8; 2]) -> bool {
        let mut m = self.stats.lock().unwrap();
        if !m.waveform {
            return false;
        }
        m.test_wave = Some(gain);
        true
    }
    pub fn finished(&self) -> bool {
        self.handle.as_ref().unwrap().is_finished()
    }
    pub fn end(&mut self) -> io::Result<()> {
        self.watch = None;
        let _ = self.stop.send(());
        if let Some(h) = self.handle.take() {
            h.join()
                .map_err(|_| io::Error::other("Input worker stopped"))??
        }
        Ok(())
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.end();
    }
}
#[cfg(not(windows))]
pub fn pulse(src: &pad::Device, gain: [u8; 2]) -> io::Result<FFEffect> {
    pulse_for(src, gain, 300)
}
#[cfg(not(windows))]
fn pulse_for(src: &pad::Device, gain: [u8; 2], length: u16) -> io::Result<FFEffect> {
    let mut dev = physical(src)?;
    let mut fx = dev.upload_ff_effect(FFEffectData {
        direction: 0,
        trigger: FFTrigger::default(),
        replay: FFReplay { length, delay: 0 },
        kind: FFEffectKind::Rumble {
            strong_magnitude: gain[0] as u16 * 655,
            weak_magnitude: gain[1] as u16 * 655,
        },
    })?;
    fx.play(1)?;
    Ok(fx)
}
#[cfg(not(windows))]
pub struct Light {
    dual: bool,
    bt: bool,
    file: fs::File,
    original: [u8; 3],
}
fn light_packet(bt: bool, rgb: [u8; 3]) -> Vec<u8> {
    if bt {
        let mut data = vec![0; 78];
        data[0] = 0x11;
        data[1] = 0xc0;
        data[3] = 2;
        data[8..11].copy_from_slice(&rgb);
        let checksum = pad::crc(0xa2, &data[..74]);
        data[74..].copy_from_slice(&checksum.to_le_bytes());
        data
    } else {
        let mut data = vec![0; 32];
        data[0] = 5;
        data[1] = 2;
        data[6..9].copy_from_slice(&rgb);
        data
    }
}
#[cfg(not(windows))]
impl Light {
    pub fn open(d: &pad::Device) -> io::Result<Self> {
        if !matches!(d.pid, 0x5c4 | 0x9cc | 0xce6 | 0xdf2) {
            return Err(io::Error::other(
                "Light control is available on DualShock 4 and DualSense",
            ));
        }
        let original = light_state(&d.sys.join("leds"))?;
        Ok(Self {
            dual: matches!(d.pid, 0xce6 | 0xdf2),
            bt: d.bt,
            file: fs::OpenOptions::new().write(true).open(&d.node)?,
            original,
        })
    }
    pub fn set(&mut self, rgb: [u8; 3]) -> io::Result<()> {
        let report = if self.dual {
            crate::hardware::dual_light(self.bt, rgb)
        } else {
            light_packet(self.bt, rgb)
        };
        if self.file.write(&report)? != report.len() {
            return Err(io::Error::other("Short LED write"));
        }
        Ok(())
    }
}
#[cfg(not(windows))]
impl Drop for Light {
    fn drop(&mut self) {
        let _ = self.set(self.original);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mapping() {
        let mut p = Profile::default();
        let mut f = Frame {
            axis: [128; 4],
            buttons: (1 << 1) | (1 << 15),
            trigger: [32, 201],
            ..Default::default()
        };
        let o = p.output(f);
        assert_eq!(o[0], 1);
        assert_eq!(&o[11..], &[0, 0, 0, 0, 32, 201, 1, -1]);
        p.map[1] = 1;
        p.map[7] = 17;
        p.flip[0] = true;
        p.swap = true;
        f.axis[1] = 0;
        let o = p.output(f);
        assert_eq!(&o[..2], &[0, 1]);
        assert!(o[14] > 32760);
        assert_eq!(o[16], 0);
        p.map[1] = 15;
        assert_eq!(p.output(f)[15], 255);
    }
    #[test]
    fn storage() {
        let tmp = std::env::temp_dir().join(format!("padscope-test-{}", std::process::id()));
        fs::create_dir(&tmp).unwrap();
        let file = tmp.join("settings");
        let mut b = Bank {
            index: 1,
            list: vec![Profile::default(); 2],
        };
        b.list[1].name = "Racing".into();
        b.save(&file).unwrap();
        assert_eq!(Bank::load(&file).unwrap().list, b.list);
        b.list[1].map[0] = 123;
        assert!(b.save(&file).is_err());
        assert_ne!(Bank::load(&file).unwrap().list[1].map[0], 123);
        fs::write(&file, serde_json::to_vec(&b).unwrap()).unwrap();
        assert!(Bank::load(&file).is_err());
        fs::remove_file(file).unwrap();
        fs::remove_dir(tmp).unwrap();
    }
    #[cfg(not(windows))]
    fn wait() {
        thread::sleep(Duration::from_millis(350))
    }
    #[test]
    #[ignore]
    #[cfg(not(windows))]
    fn live_bridge() -> io::Result<()> {
        let src = pad::Device::open()?;
        let mut physical_pad = physical(&src)?;
        let mut worker = Bridge::start(&src, Profile::default())?;
        wait();
        assert!(physical_pad.grab().is_err());
        let (_, mut device) = evdev::enumerate()
            .find(|(_, d)| d.name() == Some("DS4Linux Xbox 360 Controller"))
            .expect("virtual pad missing");
        assert_eq!(device.input_id().vendor(), 0x45e);
        let changed = Profile {
            grab: false,
            ..Default::default()
        };
        worker.changes.send(changed).unwrap();
        wait();
        physical_pad.grab()?;
        physical_pad.ungrab()?;
        worker.changes.send(Profile::default()).unwrap();
        wait();
        assert!(physical_pad.grab().is_err());
        assert_eq!(device.input_id().vendor(), 0x45e);
        assert_eq!(device.get_abs_state()?[0].maximum, 32767);
        assert!(device
            .supported_keys()
            .unwrap()
            .contains(KeyCode::BTN_SOUTH));
        let mut data = FFEffectData {
            direction: 0,
            trigger: FFTrigger::default(),
            replay: FFReplay {
                length: 150,
                delay: 0,
            },
            kind: FFEffectKind::Rumble {
                strong_magnitude: 20000,
                weak_magnitude: 0,
            },
        };
        let mut fx = device.upload_ff_effect(data)?;
        fx.play(1)?;
        wait();
        fx.stop()?;
        data.kind = FFEffectKind::Rumble {
            strong_magnitude: 0,
            weak_magnitude: 22000,
        };
        fx.update(data)?;
        fx.play(1)?;
        wait();
        fx.stop()?;
        drop(fx);
        drop(device);
        worker.end()?;
        physical_pad.grab()?;
        physical_pad.ungrab()?;
        let mut light = Light::open(&src)?;
        light.set([12, 80, 55])?;
        wait();
        drop(light);
        let _pulse = pulse(&src, [25, 0])?;
        wait();
        Ok(())
    }
    #[test]
    #[ignore]
    #[cfg(not(windows))]
    fn virtual_axis() -> io::Result<()> {
        let mut v = xbox()?;
        wait();
        let path = v.enumerate_dev_nodes_blocking()?.next().unwrap()?;
        let reader = Device::open(path)?;
        let mut prev = [0; 19];
        let mut state = prev;
        state[15] = 63;
        emit(&mut v, state, &mut prev)?;
        assert_eq!(reader.get_abs_state()?[2].value, 63);
        emit(&mut v, [0; 19], &mut prev)?;
        assert_eq!(reader.get_abs_state()?[2].value, 0);
        Ok(())
    }
}

#[test]
fn bt_light() {
    assert_eq!(
        light_packet(true, [12, 45, 90]),
        [
            17, 192, 0, 2, 0, 0, 0, 0, 12, 45, 90, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 76, 221, 92, 147
        ]
    );
}
#[test]
#[ignore]
#[cfg(not(windows))]
fn simultaneous_outputs() -> io::Result<()> {
    let mut devices = (0..4).map(|_| xbox()).collect::<io::Result<Vec<_>>>()?;
    thread::sleep(Duration::from_millis(350));
    let mut readers = vec![];
    for (i, v) in devices.iter_mut().enumerate() {
        let path = v.enumerate_dev_nodes_blocking()?.next().unwrap()?;
        readers.push(Device::open(path)?);
        let mut state = [0; 19];
        state[15] = 10 * (i + 1) as i32;
        emit(v, state, &mut [0; 19])?;
    }
    for (i, d) in readers.iter().enumerate() {
        assert_eq!(d.get_abs_state()?[2].value, 10 * (i + 1) as i32);
    }
    for (i, v) in devices.iter_mut().enumerate() {
        let mut prev = [0; 19];
        prev[15] = 10 * (i + 1) as i32;
        emit(v, [0; 19], &mut prev)?;
    }
    Ok(())
}
#[test]
#[ignore]
#[cfg(not(windows))]
fn game_watcher_switches_and_restores() {
    let d = pad::Device::open().unwrap();
    let name = format!("ds4-{}", std::process::id());
    let file = std::env::temp_dir().join(&name);
    std::os::unix::fs::symlink(std::env::current_exe().unwrap(), &file).unwrap();
    let mut b = Bank {
        index: 0,
        list: vec![Profile::default(); 2],
    };
    b.list[1].actions.game = name;
    let mut worker = Bridge::configured(&d, &b).unwrap();
    let mut child = std::process::Command::new(&file)
        .args(["--ignored", "--exact", "tests::timed_live_sample"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    fs::remove_file(file).unwrap();
    let rx = worker.switched.as_ref().unwrap();
    let selected = rx.recv_timeout(Duration::from_secs(4));
    assert!(child.try_wait().unwrap().is_none());
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(selected.unwrap(), 1);
    assert_eq!(rx.recv_timeout(Duration::from_secs(4)).unwrap(), 0);
    worker.end().unwrap();
}
#[test]
#[ignore]
#[cfg(not(windows))]
fn playstation_slot() -> io::Result<()> {
    assert!(virtual_pad(2)?.is_none() && virtual_pad(3)?.is_none());
    let mut v = virtual_pad(1)?;
    thread::sleep(Duration::from_millis(400));
    let path = v
        .as_mut()
        .unwrap()
        .enumerate_dev_nodes_blocking()?
        .next()
        .unwrap()?;
    let r = Device::open(path)?;
    assert_eq!(r.input_id().product(), ps4_product());
    let mut prev = [i32::MIN; 19];
    let mut out = [0; 19];
    out[11] = -32767;
    send_virtual(&mut v, 1, out, &mut prev)?;
    assert_eq!(r.get_abs_state()?[0].value, 0);
    out[11] = 32767;
    send_virtual(&mut v, 1, out, &mut prev)?;
    assert_eq!(r.get_abs_state()?[0].value, 255);
    send_virtual(&mut v, 1, [0; 19], &mut prev)?;
    assert_eq!(r.get_abs_state()?[0].value, 128);
    Ok(())
}
#[test]
fn backup_restore() -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("ds4linux-{}-backup", std::process::id()));
    fs::create_dir(&path)?;
    let b = Bank {
        index: 0,
        list: vec![Profile::default()],
    };
    let p = path.join("profiles.backup.json");
    b.save(&p)?;
    assert!(Bank::load(&p)? == b);
    fs::write(&p, "{}")?;
    assert!(Bank::load(&p).is_err());
    fs::remove_file(p)?;
    fs::remove_dir(path)
}
#[test]
#[ignore]
#[cfg(not(windows))]
fn sdl_client() -> io::Result<()> {
    use std::process::Command;
    let dir = std::env::temp_dir().join(format!("ds4linux-sdl-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let exe = dir.join("game");
    assert!(Command::new("cc")
        .args(["tests/sdl.c", "-lSDL2", "-o"])
        .arg(&exe)
        .status()?
        .success());
    for (mode, hidapi) in [(0, "1"), (1, "0"), (1, "1")] {
        let mut v = virtual_pad(mode)?;
        thread::sleep(Duration::from_millis(500));
        let mut game = Command::new(&exe)
            .env("SDL_JOYSTICK_HIDAPI_PS4", hidapi)
            .arg(
                v.as_mut()
                    .unwrap()
                    .enumerate_dev_nodes_blocking()?
                    .next()
                    .unwrap()?,
            )
            .spawn()?;
        let mut prev = [i32::MIN; 19];
        for on in [false, true, false] {
            let mut out = [0; 19];
            if on {
                out[11] = 32767;
                out[0] = 1;
            }
            send_virtual(&mut v, mode, out, &mut prev)?;
            thread::sleep(Duration::from_millis(300));
        }
        assert!(game.wait()?.success());
    }
    fs::remove_file(exe)?;
    fs::remove_dir(dir)
}

#[test]
fn rename_link() {
    let mut p = Profile::default();
    p.ensure_id();
    let k = p.link_key();
    p.name = "Changed".into();
    assert_eq!(k, p.link_key());
}

#[test]
fn outer_key() {
    let mut p = Profile::default();
    p.tuning.outer[0] = 81;
    assert_eq!(
        p.mapped(Frame {
            axis: [255, 128, 128, 128],
            ..Default::default()
        })
        .1,
        1u64 << 63
    );
}

#[test]
#[ignore]
#[cfg(not(windows))]
fn independent_evdev() -> io::Result<()> {
    for mode in [0, 1] {
        let mut v = virtual_pad(mode)?;
        let mut reader = None;
        let mut prev = [i32::MIN; 19];
        thread::sleep(Duration::from_millis(400));
        for value in [1, 0] {
            let mut o = [0; 19];
            o[0] = value;
            o[11] = value * 19000;
            o[15] = value * 197;
            o[17] = value;
            send_virtual(&mut v, mode, o, &mut prev)?;
            assert_eq!(readback(v.as_mut().unwrap(), &mut reader)?, prev);
        }
    }
    Ok(())
}

#[test]
fn old_settings_and_new_keys() {
    let p = Profile::default();
    let mut v = serde_json::to_value(&p).unwrap();
    let t = v["tuning"].as_object_mut().unwrap();
    t.remove("extended_keys");
    for key in ["alternate", "layer"] {
        t.insert(key.into(), serde_json::json!(vec![70; 18]));
    }
    for k in ["onset", "uid", "reserve", "swap_motors", "cutoff"] {
        v.as_object_mut().unwrap().remove(k);
    }
    let dir = std::env::temp_dir().join(format!("ds4linux-upgrade-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("profile.json");
    std::fs::write(
        &path,
        serde_json::to_vec(&serde_json::json!({"index":0,"list":[v]})).unwrap(),
    )
    .unwrap();
    let mut b = Bank::load(&path).unwrap();
    assert_eq!(b.list[0], p);
    b.list[0].tuning.layer[0] = 70;
    b.save(&path).unwrap();
    assert_eq!(Bank::load(&path).unwrap().list[0].tuning.layer[0], 70);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn player_rules() {
    let mut b = Bank {
        index: 0,
        list: vec![Profile::default(); 2],
    };
    for (i, p) in b.list.iter_mut().enumerate() {
        p.actions.game = "same.exe".into();
        p.actions.player = (i + 1) as u8;
    }
    assert!(b.conflict().is_none());
    assert!(b.rules_for(0).list[1].actions.game.is_empty());
    assert_eq!(b.rules_for(1).list[1].actions.game, "same.exe");
    b.list[0].actions.player = 0;
    assert!(b.conflict().is_some());
}

#[test]
fn title_conflicts() {
    let mut bank = Bank {
        list: vec![Profile::default(); 2],
        index: 0,
    };
    bank.list[0].actions.game = "Title: ".into();
    assert!(bank.conflict().is_some());
    bank.list[0].actions.game = "Title: game".into();
    bank.list[1].actions.game = "title:GAME".into();
    assert!(bank.conflict().is_some());
    bank.list[1].actions.game = "title:other".into();
    assert!(bank.conflict().is_none());
}

#[cfg(all(test, not(windows)))]
#[test]
#[ignore]
fn feedback_roundtrip() -> io::Result<()> {
    let src = pad::Device::open()?;
    let mut worker = Bridge::start(
        &src,
        Profile {
            gain: [0; 2],
            ..Default::default()
        },
    )?;
    thread::sleep(Duration::from_millis(400));
    let (_, mut game) = evdev::enumerate()
        .find(|(_, d)| d.name() == Some("DS4Linux Xbox 360 Controller"))
        .ok_or(io::Error::other("no virtual pad"))?;
    let data = FFEffectData {
        direction: 0,
        trigger: FFTrigger::default(),
        replay: FFReplay {
            length: 40,
            delay: 0,
        },
        kind: FFEffectKind::Rumble {
            strong_magnitude: 1200,
            weak_magnitude: 1000,
        },
    };
    for _ in 0..12 {
        let mut effect = game.upload_ff_effect(data)?;
        effect.update(data)?;
        effect.play(1)?;
        effect.stop()?;
    }
    for mode in [3, 1, 0, 3, 0] {
        worker
            .changes
            .send(Profile {
                output_mode: mode,
                ..Default::default()
            })
            .unwrap();
        thread::sleep(Duration::from_millis(250));
        assert!(!worker.finished());
        let m = worker.stats.lock().unwrap();
        if mode == 3 {
            assert!(m.gyro.is_none() && m.readback.is_none());
        } else {
            assert!(matches!(m.readback, Some(Ok(_))));
        }
    }
    worker.end()
}

#[cfg(not(windows))]
fn light_state(dir: &Path) -> io::Result<[u8; 3]> {
    let invalid = || io::Error::other("Invalid RGB brightness");
    let read = |p: &Path| {
        fs::read_to_string(p)?
            .trim()
            .parse::<u8>()
            .map_err(|_| invalid())
    };
    let mut rgb = [None; 3];
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.join("multi_index").exists() {
            let order = fs::read_to_string(path.join("multi_index"))?;
            let intensity = fs::read_to_string(path.join("multi_intensity"))?;
            let level = read(&path.join("brightness"))? as u16;
            let max = read(&path.join("max_brightness"))? as u16;
            if max == 0 || level > max {
                return Err(invalid());
            }
            let mut channels = [None; 3];
            for (name, value) in order.split_whitespace().zip(intensity.split_whitespace()) {
                if let Some(i) = ["red", "green", "blue"].iter().position(|v| *v == name) {
                    let n = value.parse::<u8>().map_err(|_| invalid())?;
                    channels[i] = Some((n as u16 * level / max) as u8);
                }
            }
            if let [Some(r), Some(g), Some(b)] = channels {
                return Ok([r, g, b]);
            }
        } else if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            for (i, tag) in [":red", ":green", ":blue"].iter().enumerate() {
                if name.ends_with(tag) {
                    rgb[i] = Some(read(&path.join("brightness"))?);
                }
            }
        }
    }
    if let [Some(r), Some(g), Some(b)] = rgb {
        Ok([r, g, b])
    } else {
        Err(io::Error::other("Missing RGB light bar"))
    }
}
#[cfg(all(test, not(windows)))]
#[test]
fn multicolor_restore() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("ds4linux-led-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let path = dir.join("indicator");
    fs::create_dir(&path)?;
    for (name, text) in [
        ("multi_index", "blue red green"),
        ("multi_intensity", "255 128 0"),
        ("brightness", "128"),
        ("max_brightness", "255"),
    ] {
        fs::write(path.join(name), text)?;
    }
    assert_eq!(light_state(&dir)?, [64, 0, 128]);
    fs::write(path.join("multi_intensity"), "255 128")?;
    assert!(light_state(&dir).is_err());
    fs::remove_dir_all(&dir)
}
#[cfg(all(test, not(windows)))]
#[test]
#[ignore]
fn mixed_usb_pair() -> io::Result<()> {
    let first = pad::Device::open()?;
    let second = pad::Device::matching(|id| id != first.identity)?;
    let (a, b) = if first.pid == 0xce6 {
        (second, first)
    } else {
        (first, second)
    };
    if a.bt || b.bt || !matches!(a.pid, 0x05c4 | 0x09cc) || b.pid != 0xce6 {
        println!("Needs DS4 and DualSense on USB");
        return Ok(());
    }
    let mut left = Bridge::slot(&a, Profile::default(), 0)?;
    let mut right = Bridge::slot(
        &b,
        Profile {
            output_mode: 1,
            ..Default::default()
        },
        1,
    )?;
    println!("slots DS4 {:?}, DualSense {:?}", a.power(), b.power());
    for d in [&a, &b] {
        let mut led = Light::open(d)?;
        println!("PID {:04x} original {:?}", d.pid, led.original);
        led.set([0, 40, 48])?;
        thread::sleep(Duration::from_millis(350));
        led.set(led.original)?;
    }
    let status = || -> io::Result<[u8; 2]> {
        let mut input = pad::Device::select(Some(&b.identity))?;
        for _ in 0..60 {
            if let Some(frame) = input.next()? {
                assert!(!frame.basic);
                return Ok([input.usb[42], input.usb[43]]);
            }
            thread::sleep(Duration::from_millis(2));
        }
        Err(io::Error::other("no trigger report"))
    };
    let before = status()?;
    let effect = crate::hardware::Resistance::set(&b, [20, 20], [90, 90])?;
    thread::sleep(Duration::from_millis(400));
    let during = status()?;
    drop(effect);
    thread::sleep(Duration::from_millis(300));
    let after = status()?;
    println!("trigger bytes {before:?} -> {during:?} -> {after:?}");
    for worker in [&left, &right] {
        let m = worker.stats.lock().unwrap();
        println!("reports {} readback {:?}", m.n, m.readback);
        assert!(m.n > 200);
        assert!(matches!(m.readback, Some(Ok(_))));
    }
    left.end()?;
    let n = right.stats.lock().unwrap().n;
    thread::sleep(Duration::from_millis(500));
    assert!(right.stats.lock().unwrap().n > n + 60);
    right.end()
}

#[cfg(all(test, not(windows)))]
#[test]
#[ignore]
fn game_waveform() -> io::Result<()> {
    let mut d = pad::Device::open()?;
    if d.pid != 0xce6 {
        let Ok(other) = pad::Device::matching(|id| id != d.identity) else {
            return Ok(());
        };
        d = other;
    }
    if d.pid != 0xce6 || d.bt {
        return Ok(());
    }
    let p = Profile {
        waveform: 35,
        gain: [100, 100],
        ..Default::default()
    };
    let mut worker = Bridge::slot(&d, p.clone(), 1)?;
    thread::sleep(Duration::from_millis(450));
    let (_, mut game) = evdev::enumerate()
        .find(|(_, d)| d.name() == Some("DS4Linux Xbox 360 Controller"))
        .ok_or(io::Error::other("No virtual Xbox pad"))?;
    let sample = || -> io::Result<f32> {
        let mut x = pad::Device::select(Some(&d.identity))?;
        let mut values = Vec::new();
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(220) {
            if let Some(f) = x.next()? {
                values.push(f.motion[5] as f32);
            } else {
                thread::sleep(Duration::from_millis(1));
            }
        }
        assert!(values.len() > 20);
        let avg = values.iter().sum::<f32>() / values.len() as f32;
        Ok((values.iter().map(|n| (n - avg).powi(2)).sum::<f32>() / values.len() as f32).sqrt())
    };
    assert!(worker.stats.lock().unwrap().waveform);
    let data = FFEffectData {
        direction: 0,
        trigger: FFTrigger::default(),
        replay: FFReplay {
            length: 420,
            delay: 0,
        },
        kind: FFEffectKind::Rumble {
            strong_magnitude: 0,
            weak_magnitude: 54000,
        },
    };
    let mut fx = game.upload_ff_effect(data)?;
    let before = sample()?;
    fx.play(1)?;
    thread::sleep(Duration::from_millis(80));
    let during = sample()?;
    fx.stop()?;
    thread::sleep(Duration::from_millis(150));
    let after = sample()?;
    println!("game FF vertical acceleration deviation {before:.1} -> {during:.1} -> {after:.1}");
    worker
        .changes
        .send(Profile {
            gain: [0; 2],
            ..Default::default()
        })
        .unwrap();
    thread::sleep(Duration::from_millis(180));
    assert!(!worker.stats.lock().unwrap().waveform);
    fx.play(1)?;
    thread::sleep(Duration::from_millis(70));
    fx.stop()?;
    worker.changes.send(p).unwrap();
    thread::sleep(Duration::from_millis(200));
    assert!(worker.stats.lock().unwrap().waveform);
    drop(fx);
    worker.end()
}

#[test]
fn timing_limits() {
    let original: serde_json::Value =
        serde_json::from_str(include_str!("../tests/legacy-1.4.1.json")).unwrap();
    for (key, n) in [
        ("hold_ms", 0),
        ("double_ms", 5000),
        ("seconds", 65535),
        ("cutoff", 60000),
        ("texture", 3),
        ("waveform", 101),
    ] {
        let mut doc = original.clone();
        let p = &mut doc["list"][0];
        if matches!(key, "seconds" | "hold_ms" | "double_ms") {
            p["actions"][key] = n.into()
        } else {
            p[key] = n.into()
        }
        assert!(
            Bank::checked(serde_json::from_value(doc).unwrap()).is_err(),
            "{key}"
        );
    }
    assert_eq!(
        Bank::checked(serde_json::from_value(original).unwrap())
            .unwrap()
            .list[0]
            .actions
            .seconds,
        10
    );
}
