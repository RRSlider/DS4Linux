#[cfg(windows)]
pub use crate::games::match_running;
#[cfg(windows)]
pub use crate::games::running;
use crate::{
    bridge::{Profile, DEST, SRC},
    pad::Frame,
};
use serde::{Deserialize, Serialize};
#[cfg(not(windows))]
use std::fs;
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Step {
    #[serde(default)]
    pub rumble: [u8; 2],
    #[serde(default)]
    pub led: Option<[u8; 3]>,
    #[serde(default)]
    pub chord: Vec<usize>,
    pub key: usize,
    pub ms: u64,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
pub struct Trigger {
    pub modifier: Option<usize>,
    pub long: bool,
    pub double: bool,
    pub special: usize,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Sequence {
    #[serde(default)]
    pub trigger: Trigger,
    pub source: usize,
    #[serde(default)]
    pub mode: u8,
    pub steps: Vec<Step>,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Actions {
    #[serde(default = "hold_default")]
    pub hold_ms: u16,
    #[serde(default = "double_default")]
    pub double_ms: u16,
    #[serde(default)]
    pub overlap: bool,
    #[serde(default)]
    pub motion: crate::motion::Motion,
    pub game: String,
    #[serde(default)]
    pub temporary: String,
    #[serde(default = "seconds_default")]
    pub seconds: u16,
    #[serde(default)]
    pub player: u8,
    #[serde(default)]
    pub foreground: bool,
    pub gyro: bool,
    #[serde(default)]
    pub pointer: usize,
    pub gate: usize,
    pub speed: u16,
    pub threshold: u16,
    pub invert: bool,
    #[serde(default)]
    pub roll_bias: i16,
    pub bias: [i16; 2],
    pub touch: [usize; 6],
    pub sequences: Vec<Sequence>,
}
fn seconds_default() -> u16 {
    10
}
fn hold_default() -> u16 {
    450
}
fn double_default() -> u16 {
    300
}
impl Default for Actions {
    fn default() -> Self {
        Self {
            hold_ms: 450,
            double_ms: 300,
            overlap: false,
            foreground: false,
            game: String::new(),
            temporary: String::new(),
            seconds: 10,
            player: 0,
            motion: Default::default(),
            gyro: false,
            pointer: 0,
            gate: 6,
            speed: 100,
            threshold: 24,
            invert: false,
            roll_bias: 0,
            bias: [0; 2],
            touch: [17; 6],
            sequences: vec![],
        }
    }
}
impl Actions {
    pub fn valid(&self) -> bool {
        self.player <= 4
            && self.motion.valid()
            && self.pointer <= 5
            && self.gate <= 14
            && self.threshold <= 500
            && self.speed <= 400
            && self.touch.iter().all(|&v| v < DEST.len())
            && self.sequences.len() <= 16
            && self.sequences.iter().all(|s| {
                s.mode <= 3
                    && s.source < 18
                    && s.trigger.modifier.is_none_or(|i| i < 18 && i != s.source)
                    && s.trigger.special <= 8
                    && s.steps.len() <= 128
                    && s.steps.iter().all(|k| {
                        k.rumble.iter().all(|&v| v <= 100)
                            && k.chord.len() < 18
                            && k.chord.iter().all(|v| *v < DEST.len())
                            && k.key < DEST.len()
                            && (20..=60000).contains(&k.ms)
                    })
            })
    }
}
#[cfg(not(windows))]
pub fn running() -> HashSet<String> {
    let mut names = HashSet::new();
    if let Ok(dirs) = fs::read_dir("/proc") {
        for d in dirs
            .flatten()
            .filter(|d| d.file_name().to_string_lossy().parse::<u32>().is_ok())
        {
            crate::games::process(&d.path(), &mut names);
        }
    }
    names
}
pub fn choose(list: &[Profile], names: &HashSet<String>, fallback: usize) -> usize {
    list.iter()
        .position(|p| {
            p.actions.game.split(',').map(str::trim).any(|s| {
                let rule = s.to_lowercase();
                if let Some(part) = rule.strip_prefix("title:") {
                    let part = part.trim();
                    !part.is_empty()
                        && names
                            .iter()
                            .filter_map(|v| v.strip_prefix("\0"))
                            .any(|title| title.contains(part))
                } else {
                    !s.is_empty() && names.contains(&rule)
                }
            })
        })
        .unwrap_or(fallback)
}
fn press(o: &mut [i32; 19], keys: &mut u64, key: usize) {
    match key {
        0..=10 => o[key] = 1,
        11 => o[18] = -1,
        12 => o[17] = 1,
        13 => o[18] = 1,
        14 => o[17] = -1,
        15 | 16 => o[key] = 255,
        18.. => *keys |= 1 << (key - 18),
        _ => {}
    }
}
type Contact = ((i32, i32), (i32, i32), Instant);
#[derive(Default)]
pub struct Engine {
    pub menu: crate::menu::State,
    pub layers: crate::layers::State,
    filter: crate::precision::Filter,
    pub wheel: i32,
    pub gyro_override: bool,
    swiped: [bool; 2],
    swipe_pulse: [Option<(usize, Instant)>; 2],
    last_tap: Option<Instant>,
    dragging: bool,
    scroll: Option<i32>,
    travel: i32,
    drift: [f32; 2],
    velocity: [f32; 2],
    consumed: [bool; 16],
    pressed: [Option<Instant>; 16],
    tapped: [Option<Instant>; 16],
    pub events: Vec<usize>,
    pub rumble: Option<([u8; 2], u16)>,
    pub vibrating: bool,
    previous_step: Option<(usize, usize, Instant, u64)>,
    pub led: Option<[u8; 3]>,
    latched: bool,
    flick: crate::motion::Flick,
    last_axis: [i32; 4],
    guard: [Option<(Instant, i32)>; 4],
    pub keys: u64,
    pub delta: [i32; 2],
    fraction: [f32; 2],
    touch_prev: Option<(u16, u16)>,
    last: Option<u32>,
    playing: Vec<(usize, Instant)>,
    cancelled: bool,
    excursion: i32,
    finger: Option<Contact>,
    pulse: Option<(usize, Instant)>,
    smooth: [f32; 2],
    time: Option<Instant>,
}
impl Engine {
    pub fn process(&mut self, p: &Profile, f: Frame, now: Instant) -> [i32; 19] {
        let mut f = self.filter.apply(p, f, now);
        let menu = self.menu.update(&p.menu, &mut f, now);
        let a = &p.actions;
        let old = self.last.replace(f.buttons).unwrap_or(f.buttons);
        let gate = |b| a.motion.gate(a.gate, b);
        self.events.clear();
        self.led = None;
        let down = |bits: u32, i: usize| {
            if i < 14 {
                bits & (1 << i) != 0
            } else {
                let k = (i - 14) * 2;
                [k, (k + 7) % 8, (k + 1) % 8]
                    .iter()
                    .any(|n| bits & (1 << (14 + n)) != 0)
            }
        };
        let mut held = [false; 16];
        if gate(f.buttons) && !gate(old) {
            self.latched = !self.latched
        }
        let mut input = f;
        for (i, s) in a.sequences.iter().enumerate() {
            if s.steps.is_empty() && s.trigger.special == 0 {
                continue;
            }
            let active =
                |bits| down(bits, s.source) && s.trigger.modifier.is_none_or(|j| down(bits, j));
            let on = active(f.buttons);
            let was = active(old);
            held[i] = on;
            // Never re-emit the base binding when the modifier is released first.
            self.consumed[i] = on || (self.consumed[i] && down(f.buttons, s.source));
            if self.consumed[i] || s.trigger.modifier.is_none_or(|j| down(f.buttons, j)) {
                if s.source < 14 {
                    input.buttons &= !(1 << s.source);
                } else if self.consumed[i] {
                    let remaining = (14..18).find(|&k| k != s.source && down(input.buttons, k));
                    input.buttons &= (1 << 14) - 1;
                    if let Some(k) = remaining {
                        input.buttons |= 1 << (14 + (k - 14) * 2);
                    }
                }
                if matches!(s.source, 6 | 7) {
                    input.trigger[s.source - 6] = 0
                }
            }
            let mut fire = if s.mode == 3 { was && !on } else { on && !was };
            if s.trigger.long {
                if on && !was {
                    self.pressed[i] = Some(now)
                }
                fire = on
                    && self.pressed[i].is_some_and(|t| {
                        now.duration_since(t) >= Duration::from_millis(a.hold_ms.into())
                    });
                if !on || fire {
                    self.pressed[i] = None
                }
            } else if s.trigger.double && fire {
                fire = self.tapped[i].is_some_and(|t| {
                    now.duration_since(t) <= Duration::from_millis(a.double_ms.into())
                });
                self.tapped[i] = if fire { None } else { Some(now) };
            }
            if fire {
                if s.trigger.special != 0 {
                    self.events.push(s.trigger.special);
                    continue;
                }
                let playing = self.playing.iter().any(|(j, _)| *j == i);
                self.playing.retain(|(j, _)| *j != i);
                if playing && s.mode == 2 {
                    continue;
                }
                self.playing.push((i, now));
            }
        }
        let map = self.layers.map(p, input, old, now);
        let (mut o, mut keys) = p.with_map(input, map);
        self.layers.emit(p, now, |k| press(&mut o, &mut keys, k));
        for j in 0..4 {
            let i = (j / 2) ^ (p.swap as usize);
            let val = o[11 + j];
            let ms = p.tuning.snap[i];
            if ms > 0 {
                if self.last_axis[j].abs() > 20000 && val.abs() < 6000 {
                    self.guard[j] = Some((
                        now + Duration::from_millis(ms as u64),
                        self.last_axis[j].signum(),
                    ));
                }
                if let Some((until, dir)) = self.guard[j] {
                    if now >= until || val.abs() > 14500 {
                        self.guard[j] = None
                    } else if val.signum() == -dir {
                        o[11 + j] = 0;
                    }
                }
            }
            self.last_axis[j] = val;
        }
        self.delta = [0; 2];
        self.rumble = None;
        let mut step = None;
        self.playing.retain(|&(i, start)| {
            let mut elapsed = now.duration_since(start).as_millis() as u64;
            let seq = &a.sequences[i];
            if seq.mode == 1 && !held[i] {
                return false;
            }
            if matches!(seq.mode, 1 | 2) {
                elapsed %= seq.steps.iter().map(|s| s.ms).sum::<u64>().max(1);
            }
            for (j, k) in seq.steps.iter().enumerate() {
                if elapsed < k.ms {
                    if k.rumble != [0; 2] {
                        let id = (
                            i,
                            j,
                            start,
                            now.duration_since(start).as_millis() as u64
                                / seq.steps.iter().map(|s| s.ms).sum::<u64>().max(1),
                        );
                        step = Some(id);
                        if self.previous_step != step {
                            self.rumble = Some((k.rumble, (k.ms - elapsed) as u16));
                        }
                    }
                    if k.led.is_some() {
                        self.led = k.led;
                    }
                    press(&mut o, &mut keys, k.key);
                    for &key in &k.chord {
                        press(&mut o, &mut keys, key);
                    }
                    return true;
                }
                elapsed -= k.ms;
            }
            false
        });
        self.previous_step = step;
        self.vibrating = step.is_some();
        let dt = self.time.replace(now).map_or(0.004, |t| {
            now.duration_since(t).as_secs_f32().clamp(0.001, 0.05)
        });
        let turn = self.flick.update(&a.motion, f, &mut o, dt);
        if !f.basic
            && (a.gyro ^ self.gyro_override)
            && ((a.gate == 14 && a.motion.second_gate == 14)
                || if a.motion.toggle {
                    self.latched
                } else {
                    gate(f.buttons)
                })
        {
            for i in 0..2 {
                let raw = if i == 0 && a.motion.roll {
                    f.motion[2] as f32 - a.roll_bias as f32
                } else {
                    f.motion[1 - i] as f32 - a.bias[i] as f32
                };
                if a.motion.axis != 0 && a.motion.axis != i + 1 {
                    self.smooth[i] = 0.;
                    continue;
                }
                let at = a.motion.swipe_at as f32;
                if raw.abs() >= at && !self.swiped[i] {
                    let k = a.motion.swipe[2 * i + usize::from(raw < 0.)];
                    if k != 17 {
                        self.swipe_pulse[i] = Some((k, now + Duration::from_millis(90)));
                    }
                    self.swiped[i] = true;
                } else if raw.abs() < at * 0.55 {
                    self.swiped[i] = false;
                }
                if let Some((k, end)) = self.swipe_pulse[i] {
                    if now < end {
                        press(&mut o, &mut keys, k);
                    }
                }
                let value =
                    raw.signum() * (raw.abs() - a.threshold as f32).max(0.) * a.speed as f32 * 0.13;
                let value = if i == 1 {
                    value * a.motion.pitch as f32 / 100.
                } else {
                    value
                };
                let alpha = if a.motion.smoothing == 0 {
                    1.
                } else {
                    1. - (-dt * 1000. / a.motion.smoothing as f32).exp()
                };
                let alpha = if a.motion.adaptive {
                    alpha + (1. - alpha) * (raw.abs() / 1800.).min(1.)
                } else {
                    alpha
                };
                self.smooth[i] += (value - self.smooth[i]) * alpha;
                let sign = if i == 1 && a.invert { 1 } else { -1 };
                if a.pointer == 1 {
                    self.fraction[i] += sign as f32 * self.smooth[i] * dt * 0.055;
                } else {
                    let j = if a.motion.left { 11 + i } else { 13 + i };
                    o[j] = (o[j] + sign * self.smooth[i].round() as i32).clamp(-32767, 32767);
                }
            }
        } else {
            self.swiped = [false; 2];
            if a.motion.finish_swipe {
                for &(k, end) in self.swipe_pulse.iter().flatten() {
                    if now < end {
                        press(&mut o, &mut keys, k);
                    }
                }
            } else {
                self.swipe_pulse = [None; 2];
            }
            self.smooth = [0.; 2]
        }
        if a.pointer == 3 && a.motion.drag {
            if f.touch[1].is_some() {
                self.dragging = false;
                self.last_tap = None;
            } else if f.touch[0].is_some() && self.touch_prev.is_none() {
                self.dragging = self
                    .last_tap
                    .take()
                    .is_some_and(|t| now.duration_since(t) <= Duration::from_millis(300));
            }
            if self.dragging && f.touch[0].is_some() {
                press(&mut o, &mut keys, 18);
            }
        }
        if self.finger.is_none() {
            self.excursion = 0;
        }
        if f.touch[1].is_some() {
            self.cancelled = true;
        }
        if self.cancelled {
            if f.touch == [None, None] {
                self.cancelled = false
            }
            self.finger = None
        } else if let Some((x, y)) = f.touch[0] {
            let point = (x as i32, y as i32);
            let prev = self.finger.get_or_insert((point, point, now));
            let (start_x, start_y) = prev.0;
            self.excursion = self
                .excursion
                .max((point.0 - start_x).abs())
                .max((point.1 - start_y).abs());
            prev.1 = point;
        } else if let Some(((x, y), (xx, yy), start)) = self.finger.take() {
            let (dx, dy) = (xx - x, yy - y);
            let age = now.duration_since(start).as_millis();
            if a.pointer == 3 && a.motion.drag {
                if !self.dragging && age <= 280 && self.excursion < 90 {
                    self.last_tap = Some(now);
                }
                self.dragging = false;
            }
            let key = if age <= 280 && self.excursion < 90 {
                Some(if x < 960 { 0 } else { 1 })
            } else if age <= 650 && (dx.abs() >= 310 || dy.abs() >= 200) {
                Some(if dx.abs() > dy.abs() {
                    if dx > 0 {
                        3
                    } else {
                        5
                    }
                } else if dy > 0 {
                    4
                } else {
                    2
                })
            } else {
                None
            };
            if let Some(i) = key.filter(|_| a.pointer < 3) {
                let key = if i < 2 && a.motion.regions {
                    a.motion.region(x, y)
                } else {
                    a.touch[i]
                };
                self.pulse = Some((key, now + Duration::from_millis(90)))
            }
        }
        if let Some((key, until)) = self.pulse {
            if now < until {
                press(&mut o, &mut keys, key)
            } else {
                self.pulse = None
            }
        }
        if a.pointer == 2 {
            for i in 0..2 {
                self.fraction[i] += o[13 + i] as f32 * dt * 0.04;
                o[13 + i] = 0
            }
        }
        self.wheel = 0;
        if let (3, Some((_, y)), Some((_, z))) = (a.pointer, f.touch[0], f.touch[1]) {
            let center = (y as i32 + z as i32) / 2;
            if let Some(old) = self.scroll.replace(center) {
                self.travel += old - center;
                self.wheel = (self.travel / 55).clamp(-5, 5);
                self.travel %= 55;
            }
            self.drift = [0.; 2];
            self.velocity = [0.; 2];
        } else {
            self.scroll = None;
            self.travel = 0;
        }
        if a.pointer == 4 {
            if let [Some((x, y)), None] = f.touch {
                o[13] = ((x as i32 - 960) * 34).clamp(-32767, 32767);
                o[14] = ((y as i32 - 471) * 69).clamp(-32767, 32767);
            }
        }
        if a.pointer == 3 && f.touch[1].is_none() {
            let mut advance = true;
            if let (Some((x, y)), Some((u, v))) = (f.touch[0], self.touch_prev) {
                let (dx, dy) = (x as f32 - u as f32, y as f32 - v as f32);
                let (s, c) = (a.motion.rotation as f32).to_radians().sin_cos();
                self.drift = if dx.hypot(dy) <= a.motion.jitter as f32 {
                    advance = false;
                    [0.; 2]
                } else {
                    [dx * c - dy * s, dx * s + dy * c]
                };
                for (i, d) in self.drift.iter_mut().enumerate() {
                    *d *= a.motion.touch_scale as f32
                        * if a.motion.invert_touch[i] {
                            -0.006
                        } else {
                            0.006
                        };
                }
                self.velocity = self.drift.map(|n| n / dt);
            } else if f.touch[0].is_none() && a.motion.trackball {
                let k = a.motion.friction.max(1) as f32;
                let decay = (-dt * k).exp();
                self.drift = self.velocity.map(|v| v * (1. - decay) / k);
                self.velocity = self.velocity.map(|v| v * decay);
            } else {
                self.velocity = [0.; 2];
                self.drift = [0.; 2];
            }
            for i in 0..2 {
                self.fraction[i] += self.drift[i];
            }
            if advance {
                self.touch_prev = f.touch[0];
            }
        } else {
            self.touch_prev = None
        }
        for i in 0..2 {
            let raw = self.fraction[i];
            let combined = raw.fract() + if i == 0 { turn } else { 0. };
            self.delta[i] = (raw as i32).clamp(-150, 150) + combined.trunc() as i32;
            self.fraction[i] = combined.fract();
        }
        for event in &self.events {
            if *event == 2 {
                self.gyro_override = !self.gyro_override;
            }
        }
        if let Some(key) = menu {
            press(&mut o, &mut keys, key);
        }
        self.keys = keys;
        if p.dpad_stick && (o[17] != 0 || o[18] != 0) {
            let scale = if o[17] != 0 && o[18] != 0 {
                23170
            } else {
                32767
            };
            o[11] = o[17] * scale;
            o[12] = o[18] * scale;
            o[17] = 0;
            o[18] = 0;
        }
        o
    }
}
pub fn editor(
    ui: &mut eframe::egui::Ui,
    a: &mut Actions,
    calibration: Option<[i16; 3]>,
    macros: bool,
) {
    use eframe::egui::*;
    if !macros {
        ui.horizontal_wrapped(|ui| {
            ui.label("Mouse source");
            for (i, t) in [
                "Off",
                "Gyro",
                "Right stick",
                "Touchpad",
                "Touch to stick",
                "Absolute touch",
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut a.pointer, i, *t);
            }
        });
        if a.pointer == 5 {
            ui.label("One finger positions the pointer. Two fingers suspend tracking. Linux requires compositor support for absolute pointers.");
        }
        ui.checkbox(&mut a.gyro, "Enable gyro aim");
        a.motion.edit(ui);
        ui.label("Gyro uses the selected stick unless Gyro is the mouse source. Touchpad uses two fingers to scroll.");
        ui.horizontal(|ui| {
            ui.label("Activate");
            ComboBox::from_id_salt("gate")
                .selected_text(if a.gate == 14 { "Always" } else { SRC[a.gate] })
                .show_ui(ui, |ui| {
                    for (i, name) in SRC[..14].iter().enumerate() {
                        ui.selectable_value(&mut a.gate, i, *name);
                    }
                    ui.selectable_value(&mut a.gate, 14, "Always");
                });
            ui.checkbox(&mut a.invert, "Invert pitch");
        });
        ui.add(
            Slider::new(&mut a.speed, 0..=400)
                .text("Sensitivity")
                .suffix("%"),
        );
        ui.add(Slider::new(&mut a.threshold, 0..=500).text("Noise threshold"));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(calibration.is_some(), Button::new("Use stationary sample"))
                .clicked()
            {
                let [y, p, r] = calibration.unwrap();
                a.bias = [y, p];
                a.roll_bias = r
            }
            if ui.button("Reset bias").clicked() {
                a.roll_bias = 0;
                a.bias = [0; 2]
            }
            ui.label(format!(
                "Yaw {}    Pitch {}    Roll {}",
                a.bias[0], a.bias[1], a.roll_bias
            ));
        });
        ui.label("Leave the pad still for one second before sampling. Save all to keep the bias.");
        ui.separator();
        ui.strong("Touchpad gestures");
        if a.pointer >= 3 {
            ui.label("This touch mode takes over taps and swipes. Select Off, Gyro or Right stick to enable gestures.");
            return;
        }
        Grid::new("gestures").show(ui, |ui| {
            for (i, s) in [
                "Left tap",
                "Right tap",
                "Swipe up",
                "Swipe right",
                "Swipe down",
                "Swipe left",
            ]
            .iter()
            .enumerate()
            {
                ui.label(*s);
                target(ui, ("touch", i), &mut a.touch[i]);
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        ui.label("Touch gestures send a 90 ms button press. Native mouse handling is separate.");
    } else {
        ui.strong("Button sequences");
        ui.horizontal_wrapped(|ui| {
            ui.add(Slider::new(&mut a.hold_ms, 100..=2000).text("Hold ms"));
            ui.add(Slider::new(&mut a.double_ms, 100..=800).text("Double tap ms"));
        });
        ui.checkbox(
            &mut a.overlap,
            "Allow normal and timed actions to fire together",
        );
        ui.label(
            "A sequence replaces its trigger. Hold repeats until release. Toggle repeats until the next press. Off adds a pause.",
        );
        let mut remove = None;
        for (i, seq) in a.sequences.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Trigger");
                    ComboBox::from_id_salt("source")
                        .selected_text(SRC[seq.source])
                        .show_ui(ui, |ui| {
                            for (j, name) in SRC.iter().enumerate() {
                                ui.selectable_value(&mut seq.source, j, *name);
                            }
                        });
                    for (i, m) in ["Once", "Hold", "Toggle", "On release"].iter().enumerate() {
                        ui.selectable_value(&mut seq.mode, i as u8, *m);
                    }
                    if ui.button("Remove sequence").clicked() {
                        remove = Some(i)
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ComboBox::from_id_salt("modifier")
                        .selected_text(
                            seq.trigger
                                .modifier
                                .map(|i| SRC[i])
                                .unwrap_or("No modifier"),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut seq.trigger.modifier, None, "No modifier");
                            for (i, k) in SRC.iter().enumerate() {
                                if i != seq.source {
                                    ui.selectable_value(&mut seq.trigger.modifier, Some(i), *k);
                                }
                            }
                        });
                    if seq.trigger.modifier == Some(seq.source) {
                        seq.trigger.modifier = None;
                    }
                    if ui.checkbox(&mut seq.trigger.long, "Long press").changed() {
                        seq.trigger.double = false;
                    }
                    if ui.checkbox(&mut seq.trigger.double, "Double tap").changed() {
                        seq.trigger.long = false;
                    }
                    if seq.trigger.long && seq.mode == 3 {
                        seq.mode = 0;
                    }
                    let special = [
                        "Sequence",
                        "Battery status",
                        "Toggle gyro",
                        "Next profile",
                        "Rumble pulse",
                        "Stop all outputs",
                        "Previous profile",
                        "Return to fallback",
                        "Timed profile",
                    ];
                    ComboBox::from_id_salt("special")
                        .selected_text(special[seq.trigger.special])
                        .show_ui(ui, |ui| {
                            for (j, k) in special.iter().enumerate() {
                                ui.selectable_value(&mut seq.trigger.special, j, *k);
                            }
                        });
                });
                if seq.trigger.special == 8 {
                    ui.label("Primary player • shared destination for timed shortcuts");
                    ui.text_edit_singleline(&mut a.temporary);
                    ui.add(Slider::new(&mut a.seconds, 1..=600).text("Return after seconds"));
                }
                if seq.trigger.special != 0 {
                    ui.label("Special action replaces the sequence.");
                    return;
                }
                let total = seq.steps.iter().map(|k| k.ms).sum::<u64>();
                ui.label(format!("Timeline   {total} ms"));
                let (r, g) = ui.allocate_painter(vec2(ui.available_width(), 16.), Sense::hover());
                let r = r.rect;
                let mut x = r.left();
                for (j, k) in seq.steps.iter().enumerate() {
                    let w = k.ms as f32 / total as f32 * r.width();
                    g.rect_filled(
                        Rect::from_min_size(pos2(x, r.top()), vec2((w - 1.).max(0.), 14.)),
                        2.,
                        if k.key == 17 {
                            crate::line()
                        } else if j % 2 == 0 {
                            crate::blue()
                        } else {
                            crate::mint()
                        },
                    );
                    x += w;
                }
                let mut up = None;
                let mut drop_step = None;
                for (j, k) in seq.steps.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{:02}", j + 1));
                        if j > 0 && ui.button("Up").clicked() {
                            up = Some(j)
                        }
                        if let Some(c) = &mut k.led {
                            ui.color_edit_button_srgb(c);
                            if ui.small_button("Clear LED").clicked() {
                                k.led = None;
                            }
                        } else if ui.button("+ LED").clicked() {
                            k.led = Some([50, 150, 220]);
                        }
                        target(ui, ("step", j), &mut k.key);
                        if k.chord.len() < 17 && ui.button("+ key").clicked() {
                            k.chord.push(17)
                        }
                        ui.add(DragValue::new(&mut k.ms).range(20..=60000).suffix(" ms"));
                        if ui.button("Remove").clicked() {
                            drop_step = Some(j)
                        }
                    });
                }
                for (j, k) in seq.steps.iter_mut().enumerate() {
                    ui.push_id(("rumble", j), |ui| {
                        ui.collapsing(format!("Step {} motors", j + 1), |ui| {
                            for (i, v) in k.rumble.iter_mut().enumerate() {
                                ui.add(
                                    Slider::new(v, 0..=100)
                                        .text(["Heavy", "Light"][i])
                                        .suffix("%"),
                                );
                            }
                        });
                    });
                    if !k.chord.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("With step {}", j + 1));
                            for (n, v) in k.chord.iter_mut().enumerate() {
                                target(ui, ("chord", j, n), v)
                            }
                            if ui.button("Remove last").clicked() {
                                k.chord.pop();
                            }
                        });
                    }
                }
                if let Some(j) = up {
                    seq.steps.swap(j, j - 1)
                }
                if let Some(j) = drop_step {
                    seq.steps.remove(j);
                }
                if ui
                    .add_enabled(seq.steps.len() < 128, Button::new("Add step"))
                    .clicked()
                {
                    seq.steps.push(Step {
                        led: None,
                        rumble: [0; 2],
                        chord: vec![],
                        key: 17,
                        ms: 100,
                    })
                }
            });
        }
        if let Some(i) = remove {
            a.sequences.remove(i);
        }
        ui.separator();
        if ui
            .add_enabled(a.sequences.len() < 16, Button::new("New sequence"))
            .clicked()
        {
            a.sequences.push(Sequence {
                trigger: Default::default(),
                mode: 0,
                source: 13,
                steps: vec![
                    Step {
                        led: None,
                        rumble: [0; 2],
                        chord: vec![],
                        key: 0,
                        ms: 100,
                    },
                    Step {
                        led: None,
                        rumble: [0; 2],
                        chord: vec![],
                        key: 17,
                        ms: 80,
                    },
                    Step {
                        led: None,
                        rumble: [0; 2],
                        chord: vec![],
                        key: 1,
                        ms: 100,
                    },
                ],
            });
        }
    }
    fn target(ui: &mut Ui, id: impl std::hash::Hash, key: &mut usize) {
        ComboBox::from_id_salt(id)
            .selected_text(DEST[*key])
            .show_ui(ui, |ui| {
                for (i, n) in DEST.iter().enumerate() {
                    ui.selectable_value(key, i, *n);
                }
            });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn idle() -> Frame {
        Frame {
            axis: [128; 4],
            ..Default::default()
        }
    }
    #[test]
    fn combo_timing_and_release() {
        let mut p = Profile::default();
        p.actions.sequences.push(Sequence {
            trigger: Default::default(),
            mode: 0,
            source: 1,
            steps: vec![
                Step {
                    led: None,
                    rumble: [0; 2],
                    chord: vec![],
                    key: 1,
                    ms: 50,
                },
                Step {
                    led: None,
                    rumble: [0; 2],
                    chord: vec![],
                    key: 17,
                    ms: 40,
                },
                Step {
                    led: None,
                    rumble: [0; 2],
                    chord: vec![],
                    key: 2,
                    ms: 80,
                },
            ],
        });
        let mut e = Engine::default();
        let t = Instant::now();
        let mut f = idle();
        e.process(&p, f, t);
        f.buttons = 2;
        for (ms, expected) in [
            (0, [0, 1, 0]),
            (49, [0, 1, 0]),
            (50, [0, 0, 0]),
            (90, [0, 0, 1]),
            (170, [0, 0, 0]),
            (300, [0, 0, 0]),
        ] {
            assert_eq!(
                &e.process(&p, f, t + Duration::from_millis(ms))[..3],
                &expected
            )
        }
    }
    #[test]
    fn motion_gate_bias_and_inversion() {
        let mut p = Profile::default();
        p.actions.gyro = true;
        p.actions.bias = [5, 12];
        let mut f = idle();
        f.motion[1] = 900;
        f.motion[0] = 400;
        let t = Instant::now();
        let mut e = Engine::default();
        assert_eq!(e.process(&p, f, t)[13], 0);
        f.buttons = 64;
        let o = e.process(&p, f, t);
        assert!(o[13] < 0 && o[14] < 0);
        p.actions.invert = true;
        assert!(e.process(&p, f, t)[14] > 0);
        f.motion[0] = 12;
        f.motion[1] = 5;
        assert_eq!(Engine::default().process(&p, f, t)[13], 0)
    }
    #[test]
    fn gestures() {
        let mut p = Profile::default();
        p.actions.touch = [0, 1, 2, 3, 4, 5];
        for (i, (x, y, xx, yy)) in [
            (100, 100, 110, 95),
            (1200, 400, 1210, 410),
            (400, 800, 400, 100),
            (200, 50, 590, 50),
            (300, 80, 300, 780),
            (900, 500, 200, 500),
        ]
        .into_iter()
        .enumerate()
        {
            let mut e = Engine::default();
            let t = Instant::now();
            let mut f = idle();
            f.touch[0] = Some((x, y));
            e.process(&p, f, t);
            f.touch[0] = Some((xx, yy));
            e.process(&p, f, t + Duration::from_millis(60));
            assert_eq!(e.process(&p, idle(), t + Duration::from_millis(70))[i], 1);
            assert_eq!(e.process(&p, idle(), t + Duration::from_millis(161))[i], 0);
        }
    }
    #[test]
    fn game_lifecycle() {
        let mut list = vec![Profile::default(); 3];
        list[1].actions.game = "Word.exe, GAME.EXE".into();
        list[2].actions.game = "game.exe".into();
        assert_eq!(choose(&list, &HashSet::from(["game.exe".into()]), 0), 1);
        assert_eq!(choose(&list, &HashSet::from(["mygame.exe".into()]), 0), 0);
        let name = std::env::current_exe()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_lowercase();
        assert!(running().contains(&name));
    }
    #[test]
    fn migrate() {
        let mut data = serde_json::to_value(Profile::default()).unwrap();
        data.as_object_mut().unwrap().remove("actions");
        let old: Profile = serde_json::from_value(data).unwrap();
        assert_eq!(old, Profile::default())
    }
}
#[test]
fn audit_p0() {
    use crate::bridge::Bank;
    let mut p = Profile::default();
    p.actions.touch[0] = 0;
    let t = Instant::now();
    let mut e = Engine::default();
    let mut f = Frame {
        axis: [128; 4],
        ..Default::default()
    };
    for x in [
        Some(100),
        Some(920),
        Some(230),
        Some(190),
        Some(140),
        Some(100),
        None,
    ] {
        f.touch[0] = x.map(|v| (v, 300));
        assert_eq!(e.process(&p, f, t)[0], 0);
    }
    let mut b = [0u8; 10];
    b[0] = 1;
    b[1..5].fill(128);
    b[5] = 8;
    let f = Frame::parse(&b).unwrap();
    assert!(f.basic);
    p.actions.gyro = true;
    p.actions.gate = 14;
    p.actions.threshold = 0;
    p.actions.bias = [40, 40];
    assert_eq!(&e.process(&p, f, t)[13..15], &[0, 0]);
    p.actions.game = "game.exe".into();
    let mut b = Bank {
        index: 0,
        list: vec![p.clone(), p],
    };
    assert!(b.conflict().is_some());
    b.list[1].actions.game.clear();
    assert!(b.conflict().is_none());
    b.list[1].actions.sequences = vec![
        Sequence {
            trigger: Default::default(),
            mode: 0,
            source: 1,
            steps: vec![Step {
                led: None,
                rumble: [0; 2],
                chord: vec![],
                key: 0,
                ms: 50
            }]
        };
        2
    ];
    assert!(b.conflict().is_some());
}

#[cfg(not(windows))]
pub fn match_running(list: &[Profile], fallback: usize) -> usize {
    if let Some(f) = crate::games::focus() {
        return choose(list, &f, fallback);
    }
    let names = running();
    let matches: Vec<_> = list
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.actions
                .game
                .split(',')
                .any(|g| names.contains(&g.trim().to_lowercase()))
        })
        .map(|(i, _)| i)
        .collect();
    if list
        .iter()
        .any(|p| p.actions.game.to_lowercase().contains("title:"))
        || matches.len() > 1
        || matches.iter().any(|i| list[*i].actions.foreground)
    {
        if let Some(focus) = focused_x11() {
            let hit = choose(list, &focus, usize::MAX);
            if hit != usize::MAX {
                return hit;
            }
        }
    }
    matches
        .into_iter()
        .find(|i| !list[*i].actions.foreground)
        .unwrap_or(fallback)
}
#[cfg(not(windows))]
fn focused_x11() -> Option<HashSet<String>> {
    let read = |args: &[&str]| {
        String::from_utf8(
            std::process::Command::new("/usr/bin/xprop")
                .args(args)
                .output()
                .ok()?
                .stdout,
        )
        .ok()
    };
    let window = read(&["-root", "_NET_ACTIVE_WINDOW"])?;
    let id = window.split_whitespace().last()?;
    if !id.starts_with("0x") || id == "0x0" {
        return None;
    }
    let value = read(&["-id", id, "_NET_WM_PID"])?;
    let pid = value.split_whitespace().last()?.parse::<u32>().ok()?;
    let dir = std::path::PathBuf::from(format!("/proc/{pid}"));
    let mut result = HashSet::new();
    crate::games::process(&dir, &mut result);
    if let Some(title) = read(&["-id", id, "_NET_WM_NAME"])
        .and_then(|v| v.split_once(" = ").map(|(_, t)| t.trim().to_lowercase()))
    {
        result.insert(format!("\0{title}"));
    }
    result.insert(
        fs::read_to_string(dir.join("comm"))
            .ok()?
            .trim()
            .to_lowercase(),
    );
    if let Ok(exe) = fs::read_link(dir.join("exe")) {
        result.insert(exe.file_name()?.to_string_lossy().to_lowercase());
    }
    Some(result)
}

#[derive(Default)]
pub struct Recorder {
    pub keyboard: bool,
    filter: crate::precision::Filter,
    pending: Option<(Vec<usize>, Instant)>,
    steps: Vec<Step>,
}
impl Recorder {
    pub fn feed(&mut self, p: &Profile, f: Frame, now: Instant) {
        let f = self.filter.apply(p, f, now);
        let (o, keys) = p.mapped(f);
        let next: Vec<_> = (0..DEST.len())
            .filter(|&k| match k {
                0..=10 | 15 | 16 => o[k] != 0,
                11 => o[18] < 0,
                12 => o[17] > 0,
                13 => o[18] > 0,
                14 => o[17] < 0,
                17 => false,
                _ => keys & (1 << (k - 18)) != 0,
            })
            .collect();
        self.capture(next, now)
    }
    pub fn keyboard_frame(&mut self, state: &eframe::egui::InputState) {
        use eframe::egui::Key;
        let mut keys = Vec::new();
        for (k, on) in [
            (27, state.modifiers.shift),
            (28, state.modifiers.ctrl),
            (29, state.modifiers.alt),
        ] {
            if on {
                keys.push(k);
            }
        }
        for key in &state.keys_down {
            let id = match key {
                Key::Space => 23,
                Key::Enter => 24,
                Key::Escape => 25,
                Key::Tab => 26,
                Key::ArrowUp => 30,
                Key::ArrowDown => 31,
                Key::ArrowLeft => 32,
                Key::ArrowRight => 33,
                _ => {
                    let name = format!("Key {}", key.name());
                    let Some(i) = DEST.iter().position(|s| *s == name) else {
                        continue;
                    };
                    i
                }
            };
            keys.push(id);
        }
        keys.sort_unstable();
        keys.truncate(18);
        self.capture(keys, Instant::now())
    }
    fn capture(&mut self, next: Vec<usize>, now: Instant) {
        if let Some((old, t)) = &self.pending {
            if next == *old {
                return;
            }
            if self.steps.len() < 128 {
                self.steps.push(Step {
                    led: None,
                    rumble: [0; 2],
                    key: old.first().copied().unwrap_or(17),
                    chord: old.iter().copied().skip(1).take(17).collect(),
                    ms: now
                        .saturating_duration_since(*t)
                        .as_millis()
                        .clamp(20, 60000) as u64,
                })
            }
        }
        if !next.is_empty() || !self.steps.is_empty() {
            self.pending = Some((next, now))
        }
    }
    pub fn finish(mut self, p: &Profile) -> Option<Sequence> {
        self.capture(vec![], Instant::now());
        while self.steps.last().is_some_and(|s| s.key == 17) {
            self.steps.pop();
        }
        let source = (0..14)
            .rev()
            .chain(14..18)
            .find(|s| !p.actions.sequences.iter().any(|seq| seq.source == *s))?;
        (!self.steps.is_empty()).then_some(Sequence {
            trigger: Default::default(),
            source,
            mode: 0,
            steps: self.steps,
        })
    }
}
#[test]
fn advanced() {
    let mut p = Profile::default();
    let mut f = Frame {
        axis: [190, 128, 128, 128],
        ..Default::default()
    };
    let mut e = Engine::default();
    let t = Instant::now();
    let x = e.process(&p, f, t)[11];
    p.curves[0] = 100;
    p.flip_x[0] = true;
    let curved = e.process(&p, f, t)[11];
    assert!(curved < 0 && -curved < x);
    p.map[1] = 23;
    f.buttons = 2;
    e.process(&p, f, t);
    assert_eq!(e.keys, 32);
    let mut r = Recorder::default();
    r.feed(&p, f, t);
    f.buttons = 0;
    r.feed(&p, f, t + Duration::from_millis(94));
    let seq = r.finish(&p).unwrap();
    assert_eq!(seq.steps[0].ms, 94);
    assert_eq!(seq.steps[0].key, 23);
    p.actions.sequences.push(seq);
    p.actions.sequences[0].mode = 2;
    e.process(&p, f, t);
    f.buttons = 1 << 13;
    e.process(&p, f, t);
    assert_eq!(e.keys, 32);
    f.buttons = 0;
    e.process(&p, f, t + Duration::from_millis(111));
    assert_eq!(e.keys, 32);
    f.buttons = 1 << 13;
    e.process(&p, f, t + Duration::from_millis(120));
    assert_eq!(e.keys, 0);
    p.actions.pointer = 1;
    p.actions.gyro = true;
    p.actions.gate = 14;
    f.motion[1] = 1000;
    e.process(&p, f, t + Duration::from_millis(140));
    assert!(e.delta[0] < 0);
}
#[test]
fn regression07() {
    let mut p = Profile {
        center: [-3, -8, -6, -7],
        ..Profile::default()
    };
    let mut f = Frame {
        axis: [125, 133, 122, 121],
        ..Default::default()
    };
    assert!(p.corrected(f, 0)[1] < 0.1);
    assert_eq!(p.output(f)[12], 0);
    f.axis[1] = 134;
    assert!(p.output(f)[12] > 0);
    for (x, sign) in [(0, -1), (255, 1)] {
        f.axis = [x, 120, 122, 121];
        assert!((p.output(f)[11] - sign * 32767).abs() < 3);
    }
    let mut r = Recorder::default();
    let t = Instant::now();
    f.buttons = (1 << 14) | 2;
    r.feed(&p, f, t);
    f.buttons = 0;
    r.feed(&p, f, t + Duration::from_millis(50));
    let seq = r.finish(&p).unwrap();
    assert_eq!(seq.steps[0].chord, vec![11]);
    let mut e = Engine::default();
    p.actions.pointer = 3;
    p.actions.touch[3] = 0;
    for x in [Some(100), Some(800), None] {
        f.touch[0] = x.map(|x| (x, 100));
        assert_eq!(e.process(&p, f, t)[0], 0)
    }
}
#[test]
fn neutral_modifier_roll_flick() {
    let mut p = Profile::default();
    let idle = Frame {
        axis: [128; 4],
        ..Default::default()
    };
    let t = Instant::now();
    p.zone = [0; 2];
    p.tuning.anti = [25; 2];
    for n in [127, 128] {
        assert_eq!(
            p.output(Frame {
                axis: [n; 4],
                ..idle
            })[11..15],
            [0; 4]
        );
    }
    p.tuning.shift = 6;
    p.tuning.full[0] = 3;
    assert_eq!(
        p.output(Frame {
            trigger: [255, 0],
            buttons: 64,
            ..idle
        })[3],
        0
    );
    p.tuning.shift = 4;
    p.tuning.layer[1] = 3;
    let mut r = Recorder::default();
    r.feed(
        &p,
        Frame {
            buttons: 18,
            ..idle
        },
        t,
    );
    let seq = r.finish(&p).unwrap();
    assert_eq!(seq.steps[0].key, 3);
    assert!(seq.steps[0].chord.is_empty());
    p = Profile::default();
    p.actions.motion.roll = true;
    p.actions.roll_bias = 50;
    p.actions.gyro = true;
    p.actions.gate = 14;
    let mut e = Engine::default();
    assert_eq!(
        e.process(
            &p,
            Frame {
                motion: [0, 0, 50, 0, 0, 0],
                ..idle
            },
            t
        )[13],
        0
    );
    p.actions.motion.flick = true;
    p.actions.motion.turn = 20000;
    p.actions.motion.duration = 20;
    let mut total = 0;
    for i in 0..10 {
        e.process(
            &p,
            if i < 5 {
                Frame {
                    axis: [128, 128, 128, 255],
                    ..idle
                }
            } else {
                idle
            },
            t + Duration::from_millis(4 * (i + 1)),
        );
        total += e.delta[0];
        if i >= 5 {
            assert_eq!(e.delta[0], 0)
        }
    }
    assert!((total.abs() - 10000).abs() < 30);
}
#[test]
fn timed_actions_and_chords() {
    let mut p = Profile::default();
    let t = Instant::now();
    let mut e = Engine::default();
    let f = |buttons| Frame {
        buttons,
        axis: [128; 4],
        ..Default::default()
    };
    p.actions.sequences.push(Sequence {
        source: 14,
        mode: 0,
        steps: vec![],
        trigger: Trigger {
            modifier: Some(4),
            double: true,
            special: 1,
            long: false,
        },
    });
    for (ms, buttons, expected) in [
        (0, 0, None),
        (20, 16 + 16384, None),
        (50, 16, None),
        (140, 16 + 16384, Some(1)),
    ] {
        e.process(&p, f(buttons), t + Duration::from_millis(ms));
        assert_eq!(e.events.first().copied(), expected);
    }
    let s = &mut p.actions.sequences[0];
    s.trigger.long = true;
    s.trigger.double = false;
    for (ms, buttons, expected) in [
        (200, 0, None),
        (210, 16 + 16384, None),
        (650, 16 + 16384, None),
        (660, 16 + 16384, Some(1)),
        (670, 16 + 16384, None),
    ] {
        e.process(&p, f(buttons), t + Duration::from_millis(ms));
        assert_eq!(e.events.first().copied(), expected);
    }
}
#[test]
fn multi_touch_and_steer() {
    let t = Instant::now();
    let mut e = Engine::default();
    let mut p = Profile::default();
    p.actions.pointer = 3;
    for (i, y) in [500, 390].into_iter().enumerate() {
        e.process(
            &p,
            Frame {
                touch: [Some((100, y)), Some((400, y))],
                ..Default::default()
            },
            t + Duration::from_millis(i as u64 * 4),
        );
    }
    assert_eq!(e.wheel, 2);
    p.actions.pointer = 4;
    let v = e.process(
        &p,
        Frame {
            touch: [Some((960, 471)), None],
            ..Default::default()
        },
        t + Duration::from_millis(8),
    );
    assert_eq!(&v[13..15], &[0, 0]);
    assert_eq!(e.wheel, 0);
    p.actions.motion.steering = true;
    p.actions.motion.steer_right = true;
    let v = e.process(
        &p,
        Frame {
            motion: [0, 0, 0, 8192, 0, 8192],
            ..Default::default()
        },
        t + Duration::from_millis(12),
    );
    assert_eq!(v[13], 32767);
}

#[test]
fn diagonal_actions() {
    let mut p = Profile::default();
    let t = Instant::now();
    let seq = |source, special| Sequence {
        source,
        trigger: Trigger {
            special,
            ..Default::default()
        },
        mode: 0,
        steps: vec![],
    };
    for i in 0..4 {
        for j in [i, (i + 1) % 4] {
            p.actions.sequences = vec![seq(14 + j, 1)];
            let mut e = Engine::default();
            e.process(&p, Frame::default(), t);
            let f = Frame {
                buttons: 1 << (15 + 2 * i),
                ..Default::default()
            };
            let v = e.process(&p, f, t);
            let k = if j == i { (i + 1) % 4 } else { i };
            assert_eq!(&v[17..], &[[0, -1], [1, 0], [0, 1], [-1, 0]][k]);
        }
    }
    p.actions.sequences = vec![seq(0, 1), seq(1, 2)];
    let mut e = Engine::default();
    e.process(&p, Frame::default(), t);
    e.process(
        &p,
        Frame {
            buttons: 3,
            ..Default::default()
        },
        t,
    );
    assert_eq!(e.events, [1, 2]);
    p.actions.sequences[1].source = 0;
    p.actions.sequences[1].trigger.long = true;
    let mut b = crate::bridge::Bank {
        list: vec![p],
        index: 0,
    };
    assert!(b.conflict().is_some());
    b.list[0].actions.overlap = true;
    assert!(b.conflict().is_none());
}
#[test]
fn record_exclusive() {
    let mut p = Profile::default();
    p.tuning.full[0] = 3;
    p.tuning.precise[0].stage = crate::precision::Stage::Exclusive;
    let mut r = Recorder::default();
    let t = Instant::now();
    r.feed(
        &p,
        Frame {
            buttons: 64,
            trigger: [255, 0],
            ..Default::default()
        },
        t,
    );
    r.feed(&p, Frame::default(), t + Duration::from_millis(50));
    let s = r.finish(&p).unwrap();
    assert_eq!(s.steps[0].key, 3);
    assert!(s.steps[0].chord.is_empty());
}

#[test]
fn swipe_drag() {
    let mut p = Profile::default();
    p.actions.gyro = true;
    p.actions.gate = 14;
    p.actions.motion.swipe[0] = 3;
    p.actions.motion.axis = 1;
    let mut e = Engine::default();
    let t = Instant::now();
    let mut f = Frame {
        axis: [128; 4],
        motion: [6000, 6000, 0, 0, 0, 0],
        ..Default::default()
    };
    let v = e.process(&p, f, t);
    assert_eq!((v[3], v[14]), (1, 0));
    assert_eq!(e.process(&p, f, t + Duration::from_millis(120))[3], 0);
    p.actions.pointer = 3;
    p.actions.motion.drag = true;
    e = Engine::default();
    for (ms, x, held) in [
        (0, Some(100), 0),
        (50, None, 0),
        (100, Some(110), 1),
        (130, Some(160), 1),
        (140, None, 0),
    ] {
        f.touch[0] = x.map(|x| (x, 50));
        e.process(&p, f, t + Duration::from_millis(ms));
        assert_eq!(e.keys & 1, held);
    }
}
#[test]
fn legacy_bank_and_macro_restart() {
    let mut b = crate::bridge::Bank::load(std::path::Path::new("tests/legacy-1.4.1.json")).unwrap();
    let p = &mut b.list[0];
    let f = |buttons| Frame {
        buttons,
        axis: [128; 4],
        ..Default::default()
    };
    assert_eq!(p.mapped(f(18)).0[3], 1);
    assert_eq!(p.mapped(f(34)).1, 32);
    assert_eq!(p.mapped(f(16)).1, 0);
    assert_eq!(p.actions.sequences[0].steps[0].rumble, [0, 0]);
    p.actions.sequences[0].steps[0].rumble = [30, 15];
    let mut e = Engine::default();
    let t = Instant::now();
    for (ms, button, start) in [
        (0, 0, false),
        (10, 4, true),
        (20, 0, false),
        (30, 4, true),
        (130, 0, false),
    ] {
        e.process(p, f(button), t + Duration::from_millis(ms));
        assert_eq!(e.rumble.is_some(), start);
    }
    assert!(!e.vibrating);
    assert_eq!(e.led, None);
}

#[test]
fn transition_edges() {
    let mut p = Profile::default();
    let t = Instant::now();
    let f = |buttons| Frame {
        buttons,
        axis: [128; 4],
        ..Default::default()
    };
    p.tuning.full[0] = 3;
    p.tuning.trigger_curve[0] = -75;
    p.tuning.precise[0].stage = crate::precision::Stage::Exclusive;
    for x in 0..=255 {
        let v = p
            .mapped(Frame {
                trigger: [x, 0],
                ..f(64)
            })
            .0;
        assert_eq!(v[3], i32::from(x == 255));
    }
    p.actions.sequences.push(Sequence {
        source: 1,
        mode: 0,
        steps: vec![],
        trigger: Trigger {
            modifier: Some(4),
            special: 1,
            ..Default::default()
        },
    });
    let mut e = Engine::default();
    for (b, out) in [(0, 0), (18, 0), (2, 0), (0, 0), (2, 1)] {
        assert_eq!(e.process(&p, f(b), t)[0], out);
    }
    p.actions.pointer = 3;
    p.actions.motion.jitter = 2;
    let mut total = 0;
    for i in 0..101 {
        e.process(
            &p,
            Frame {
                touch: [Some((100 + i, 200)), None],
                ..f(0)
            },
            t + Duration::from_millis(i as u64 * 4),
        );
        total += e.delta[0];
    }
    assert!((58..=60).contains(&total));
}

#[test]
fn recorded_keys_and_pause() {
    let t = Instant::now();
    let mut rec = Recorder::default();
    for (ms, keys) in [
        (0, vec![28, 34]),
        (120, vec![28]),
        (250, vec![]),
        (5250, vec![35]),
        (5350, vec![]),
    ] {
        rec.capture(keys, t + Duration::from_millis(ms));
    }
    let seq = rec.finish(&Profile::default()).unwrap();
    assert_eq!(seq.steps.len(), 4);
    assert_eq!(seq.steps[0].chord, [34]);
    assert_eq!(seq.steps[1].key, 28);
    assert_eq!((seq.steps[2].key, seq.steps[2].ms), (17, 5000));
}

#[test]
fn directional_chord_release() {
    let mut p = Profile::default();
    let t = Instant::now();
    for i in 0..4 {
        p.actions.sequences = vec![Sequence {
            source: 14 + i,
            trigger: Trigger {
                modifier: Some(4),
                special: 1,
                ..Default::default()
            },
            mode: 0,
            steps: vec![],
        }];
        for dir in [i * 2, i * 2 + 1, (i * 2 + 7) % 8] {
            let f = |buttons| Frame {
                buttons,
                ..Default::default()
            };
            let mut e = Engine::default();
            e.process(&p, f(0), t);
            let bit = 1 << (14 + dir);
            let held = e.process(&p, f(bit | 16), t);
            let released = e.process(&p, f(bit), t);
            assert_eq!(&held[17..], &released[17..], "source {i} direction {dir}");
            e.process(&p, f(0), t);
            assert_ne!(&e.process(&p, f(bit), t)[17..], &[0, 0]);
        }
    }
}

#[test]
fn session_toggle() {
    let mut p = Profile::default();
    p.actions.gate = 14;
    p.actions.sequences.push(Sequence {
        source: 1,
        trigger: Trigger {
            special: 2,
            ..Default::default()
        },
        mode: 0,
        steps: vec![],
    });
    let mut e = Engine::default();
    let t = Instant::now();
    for (i, b) in [0, 2, 0, 2, 0].into_iter().enumerate() {
        let o = e.process(
            &p,
            Frame {
                buttons: b,
                axis: [128; 4],
                motion: [0, 1000, 0, 0, 0, 0],
                ..Default::default()
            },
            t + Duration::from_millis(i as u64 * 4),
        );
        assert_eq!(o[13] != 0, matches!(i, 2 | 3));
    }
}

#[test]
fn momentum_and_hip() {
    let t = Instant::now();
    let mut p = Profile::default();
    p.actions.pointer = 3;
    p.actions.motion.trackball = true;
    p.tuning.precise[0].stage = crate::precision::Stage::Hip;
    for hz in [2, 4, 8, 16] {
        let mut e = Engine::default();
        let mut sum = 0;
        for ms in (0..=160).step_by(4) {
            e.process(
                &p,
                Frame {
                    touch: [Some((200 + ms, 300)), None],
                    trigger: [255, 0],
                    ..Default::default()
                },
                t + Duration::from_millis(ms.into()),
            );
        }
        for ms in (164..564).step_by(hz) {
            let o = e.process(
                &p,
                Frame {
                    trigger: [120, 0],
                    ..Default::default()
                },
                t + Duration::from_millis(ms),
            );
            assert_eq!(o[15], 120);
            sum += e.delta[0];
        }
        assert!((32..=35).contains(&sum), "{sum}");
    }
}

#[test]
fn title_rules() {
    let mut p = Profile::default();
    p.actions.game = "title: , TITLE: Test game".into();
    assert_eq!(
        choose(
            std::slice::from_ref(&p),
            &HashSet::from(["test game".into()]),
            1
        ),
        1
    );
    assert_eq!(
        choose(&[p], &HashSet::from(["\0my test game 2".into()]), 1),
        0
    );
}

#[test]
fn legacy_joystick_directions() {
    let mut p = Profile {
        dpad_stick: true,
        ..Default::default()
    };
    let mut engine = Engine::default();
    let f = Frame {
        axis: [255, 128, 128, 128],
        ..Default::default()
    };
    for (hat, x, y) in [
        (1 << 18, 0, 32767),
        (1 << 21, -23170, -23170),
        (1 << 20, -32767, 0),
        (0, 32767, 0),
    ] {
        let out = engine.process(&p, Frame { buttons: hat, ..f }, Instant::now());
        assert_eq!([out[11], out[12], out[17], out[18]], [x, y, 0, 0]);
    }
    p.dpad_stick = false;
    let out = engine.process(
        &p,
        Frame {
            buttons: 1 << 18,
            ..f
        },
        Instant::now(),
    );
    assert_eq!([out[11], out[12], out[18]], [32767, 0, 1]);
}
