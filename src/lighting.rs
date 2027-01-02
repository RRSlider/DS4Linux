use crate::{
    bridge::{Light, Profile},
    pad::{Device, Frame},
};
use eframe::egui::*;
use std::time::{Duration, Instant};
type Rgb = [u8; 3];
#[derive(Default, Debug, PartialEq, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    #[default]
    Driver,
    Static,
    Battery,
    Rainbow,
    Reactive,
    Game,
    Player,
    Off,
}
#[derive(Default, Debug, PartialEq, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum Effect {
    #[default]
    Normal,
    Color,
    Pulse,
    Rainbow,
    Flash,
}
#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mode: Mode,
    pub palette: [Rgb; 3],
    pub saturation: u8,
    pub battery_wheel: bool,
    pub priority: bool,
    pub cadence: bool,
    pub low: Rgb,
    mid: Rgb,
    pub warning: Rgb,
    pub follow_color: bool,
    pub charging: Rgb,
    charged: Rgb,
    react: Rgb,
    pub warn: u8,
    pub alarm: Effect,
    pub charge: Effect,
    full: bool,
    brightness: u8,
    period: u8,
    reverse: bool,
    idle: u16,
    stall: u16,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Driver,
            palette: [[250, 55, 60], [55, 225, 120], [210, 80, 255]],
            saturation: 100,
            battery_wheel: false,
            priority: false,
            cadence: false,
            low: [250, 45, 40],
            mid: [230, 172, 25],
            warning: [255, 30, 0],
            follow_color: false,
            charging: [255, 110, 0],
            charged: [0, 230, 110],
            react: [255, 80, 140],
            warn: 15,
            alarm: Effect::Normal,
            charge: Effect::Normal,
            full: false,
            brightness: 80,
            period: 8,
            reverse: false,
            idle: 0,
            stall: 0,
        }
    }
}
fn blend(a: Rgb, b: Rgb, v: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 * (1. - v) + b[i] as f32 * v).round() as u8)
}
#[derive(Default, Clone, Copy)]
pub struct State {
    pub battery: Option<u8>,
    pub charging: bool,
    pub full: bool,
    pub activity: f32,
    pub idle: f32,
    pub lag: bool,
    pub slot: usize,
    pub action: Option<Rgb>,
}
impl Settings {
    pub fn color(&self, base: Rgb, t: f32, s: State) -> Option<Rgb> {
        let wheel = || {
            let h = (t / self.period.max(1) as f32 * if self.reverse { -6. } else { 6. })
                .rem_euclid(6.);
            let c = std::array::from_fn(|i| {
                (((h + 6. - 2. * i as f32) % 6. - 3.).abs() - 1.)
                    .clamp(0., 1.)
                    .mul_add(255., 0.) as u8
            });
            let c = blend([255; 3], c, self.saturation.min(100) as f32 / 100.);
            if self.battery_wheel {
                blend([0; 3], c, s.battery.unwrap_or(100).max(5) as f32 / 100.)
            } else {
                c
            }
        };
        let mut c = match self.mode {
            Mode::Driver => return None,
            Mode::Off => return Some([0; 3]),
            Mode::Game | Mode::Static => base,
            Mode::Rainbow => wheel(),
            Mode::Reactive => blend(base, self.react, s.activity.clamp(0., 1.)),
            Mode::Player => {
                [base, self.palette[0], self.palette[1], self.palette[2]][s.slot.min(3)]
            }
            Mode::Battery => match s.battery {
                Some(x) if x <= 50 => blend(self.low, self.mid, x as f32 / 50.),
                Some(x) => blend(self.mid, base, (x - 50) as f32 / 50.),
                None => base,
            },
        };
        let (effect, color) = if self.full && s.full {
            (Effect::Color, self.charged)
        } else if s.charging {
            (self.charge, self.charging)
        } else if self.warn > 0 && s.battery.is_some_and(|b| b <= self.warn) {
            (self.alarm, if self.follow_color { c } else { self.warning })
        } else {
            (Effect::Normal, base)
        };
        c = match effect {
            Effect::Normal => c,
            Effect::Color => color,
            Effect::Pulse => blend([0; 3], color, 0.55 - 0.45 * (t * 2.).cos()),
            Effect::Rainbow => wheel(),
            Effect::Flash => {
                let period = if self.cadence {
                    0.5 + 1.5 * (s.battery.unwrap_or(100) as f32 / self.warn.max(1) as f32).min(1.)
                } else {
                    2.
                };
                if t % period < period * 0.25 {
                    color
                } else {
                    [0; 3]
                }
            }
        };
        if let Some(a) = s
            .action
            .filter(|_| !(self.priority && effect != Effect::Normal))
        {
            c = a
        }
        if self.stall > 0 && s.lag {
            c = self.warning
        }
        let dim = if self.idle == 0 {
            1.
        } else {
            1. - 0.9 * ((s.idle - self.idle as f32) / 3.).clamp(0., 1.)
        };
        Some(blend(
            [0; 3],
            c,
            self.brightness.min(100) as f32 / 100. * dim,
        ))
    }
}
#[derive(Default)]
pub struct Driver {
    light: Option<Light>,
    last: Option<Rgb>,
    next: Option<Instant>,
    power: Option<Instant>,
    idle: Option<Instant>,
    start: Option<Instant>,
    lag: Option<Instant>,
    state: State,
    pub error: Option<String>,
}
impl Driver {
    pub fn tick(
        &mut self,
        d: &Device,
        p: &Profile,
        f: Frame,
        timing: (Instant, Duration),
        slot: usize,
        action: Option<Rgb>,
    ) {
        let cfg = &p.lighting;
        let (now, gap) = timing;
        if cfg.mode == Mode::Driver {
            if self.light.is_some() || self.error.is_some() {
                *self = Self::default()
            }
            return;
        }
        let activity = if f.buttons != 0 || f.touch[0].is_some() {
            1.
        } else {
            (f.offset(0).max(f.offset(1)) / 100.)
                .max(*f.trigger.iter().max().unwrap() as f32 / 255.)
        };
        if activity > 0.14 {
            self.idle = Some(now);
            self.state.activity = activity
        }
        if cfg.stall > 0 && gap.as_millis() > cfg.stall as u128 {
            self.lag = Some(now + Duration::from_millis(450))
        }
        if (action == self.state.action || self.error.is_some())
            && self.next.is_some_and(|n| now < n)
        {
            return;
        }
        self.next = Some(now + Duration::from_millis(if action.is_some() { 8 } else { 40 }));
        if self.power.is_none_or(|n| now >= n) {
            self.power = Some(now + Duration::from_secs(3));
            let b = d.power().unwrap_or_default();
            self.state.battery = b.split('%').next().and_then(|v| v.parse().ok());
            self.state.charging = b.ends_with("Charging");
            self.state.full = b.ends_with("Full") || self.state.battery == Some(100);
        }
        self.state.slot = slot;
        self.state.action = action;
        self.state.lag = self.lag.is_some_and(|n| n > now);
        self.state.idle = now
            .duration_since(*self.idle.get_or_insert(now))
            .as_secs_f32();
        let next = cfg.color(
            p.rgb,
            now.duration_since(*self.start.get_or_insert(now))
                .as_secs_f32(),
            self.state,
        );
        self.state.activity *= 0.8;
        if next == self.last {
            return;
        }
        if let Some(c) = next {
            let result = (|| {
                if self.light.is_none() {
                    self.light = Some(Light::open(d)?)
                }
                self.light.as_mut().unwrap().set(c)
            })();
            match result {
                Ok(()) => {
                    self.error = None;
                    self.last = next
                }
                Err(e) => {
                    self.error = Some(format!("Light bar: {e}"));
                    self.last = None;
                    self.light = None;
                    self.next = Some(now + Duration::from_secs(5));
                }
            }
        }
    }
    pub fn last(&self) -> Option<Rgb> {
        self.last
    }
}
pub fn editor(ui: &mut Ui, p: &mut Profile, sim: &mut State, enabled: bool) {
    let l = &mut p.lighting;
    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Automatic lighting");
            for m in [
                Mode::Driver,
                Mode::Static,
                Mode::Battery,
                Mode::Rainbow,
                Mode::Reactive,
                Mode::Player,Mode::Game,
                Mode::Off,
            ] {
                ui.selectable_value(&mut l.mode, m, format!("{m:?}"));
            }
        });
        if l.mode == Mode::Driver {
            ui.label("Driver keeps control. Manual color is available with output stopped.");
            return;
        }
if l.mode==Mode::Game{ui.label("Game color requires Extended USB HID output. Base color is used until a game sends RGB.");}
        if l.mode==Mode::Player{ui.horizontal_wrapped(|ui|{for(i,c)in l.palette.iter_mut().enumerate(){ui.label(format!("P{}",i+2));ui.color_edit_button_srgb(c);}});}
if l.mode == Mode::Off {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (name, c) in [
                ("Low", &mut l.low),
                ("Half", &mut l.mid),
                ("Full / base", &mut p.rgb),
                ("Reactive", &mut l.react),
            ] {
                ui.label(name);
                ui.color_edit_button_srgb(c);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                Slider::new(&mut l.brightness, 0..=100)
                    .text("Brightness")
                    .suffix("%"),
            );
            ui.add(
                Slider::new(&mut l.period, 2..=90)
                    .text("Rainbow cycle")
                    .suffix(" s"),
            );
            ui.checkbox(&mut l.reverse, "Reverse");ui.add(Slider::new(&mut l.saturation,0..=100).text("Saturation"));ui.checkbox(&mut l.battery_wheel,"Rainbow brightness follows battery");ui.checkbox(&mut l.cadence,"Faster flash at low charge");ui.checkbox(&mut l.priority,"Power effects override game and macro colors");
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                Slider::new(&mut l.warn, 0..=50)
                    .text("Low battery")
                    .suffix("%"),
            );
            ui.add(
                Slider::new(&mut l.idle, 0..=600)
                    .text("Dim after")
                    .suffix(" s"),
            );
        });
        ui.checkbox(&mut l.follow_color,"Use current light color for low battery effects");
        for (name, v, c) in [
            ("Low charge", &mut l.alarm, &mut l.warning),
            ("Charging", &mut l.charge, &mut l.charging),
        ] {
            ui.horizontal(|ui| {
                ui.label(name);
                ui.color_edit_button_srgb(c);
                for e in [
                    Effect::Normal,
                    Effect::Color,
                    Effect::Pulse,
                    Effect::Rainbow,
                    Effect::Flash,
                ] {
                    ui.selectable_value(v, e, format!("{e:?}"));
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut l.full, "Fully charged");
            ui.color_edit_button_srgb(&mut l.charged);
            ui.add(
                Slider::new(&mut l.stall, 0..=500)
                    .text("Report gap warning")
                    .suffix(" ms"),
            );
        });
        ui.label("Zero disables a threshold. Start to apply. Stop releases the light bar.");
    });
    if l.mode == Mode::Driver {
        return;
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.strong("Preview only");
        ui.add(Slider::new(sim.battery.get_or_insert(65), 0..=100).suffix("%"));
        ui.checkbox(&mut sim.charging, "Charging");
        ui.add(Slider::new(&mut sim.activity, 0.0..=1.).text("Activity"));
    });
    sim.full = sim.battery == Some(100);
    let rgb = l.color(p.rgb, ui.input(|i| i.time as f32), *sim).unwrap();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 15.), Sense::hover());
    ui.painter()
        .rect_filled(r, 7., Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    ui.ctx().request_repaint_after(Duration::from_millis(40));
}
#[test]
fn levels() {
    let mut l = Settings::default();
    let mut s = State::default();
    let base = [0, 80, 200];
    assert_eq!(l.color(base, 0., s), None);
    l.mode = Mode::Battery;
    l.brightness = 100;
    for (b, c) in [(0, l.low), (50, l.mid), (100, base)] {
        s.battery = Some(b);
        assert_eq!(l.color(base, 0., s), Some(c))
    }
    s.battery = Some(5);
    l.alarm = Effect::Color;
    assert_eq!(l.color(base, 0., s), Some(l.warning));
    s.charging = true;
    l.charge = Effect::Color;
    assert_eq!(l.color(base, 0., s), Some(l.charging));
    l.mode = Mode::Off;
    assert_eq!(l.color(base, 0., s), Some([0; 3]));
}
#[test]
#[ignore]
fn usb_light_cycle() -> std::io::Result<()> {
    let d = Device::open()?;
    let mut p = Profile::default();
    p.lighting.mode = Mode::Static;
    p.lighting.brightness = 100;
    p.rgb = [40, 80, 110];
    println!("Light test {:04x} bt {}", d.pid, d.bt);
    let mut w = crate::bridge::Bridge::start(&d, p.clone())?;
    let delay = || std::thread::sleep(Duration::from_millis(350));
    delay();
    {
        let m = w.stats.lock().unwrap();
        println!("light reports {} error {:?}", m.n, m.error);
    }
    assert_eq!(w.stats.lock().unwrap().color, Some(p.rgb));
    p.lighting.mode = Mode::Off;
    w.changes.send(p).unwrap();
    delay();
    assert_eq!(w.stats.lock().unwrap().color, Some([0; 3]));
    w.end()
}

#[test]
fn wheel_options() {
    let mut l = Settings {
        mode: Mode::Rainbow,
        saturation: 0,
        brightness: 100,
        battery_wheel: true,
        ..Default::default()
    };
    let s = State {
        battery: Some(25),
        ..Default::default()
    };
    let c = l.color([0; 3], 0., s).unwrap();
    assert_eq!(c[0], c[2]);
    assert!((63..=64).contains(&c[0]));
    l.mode = Mode::Player;
    assert_eq!(
        l.color([0; 3], 0., State { slot: 2, ..s }),
        Some(l.palette[1])
    );
}

#[test]
fn current_color_flash() {
    let l = Settings {
        alarm: Effect::Flash,
        follow_color: true,
        warning: [0; 3],
        mode: Mode::Static,
        ..Default::default()
    };
    let s = State {
        battery: Some(10),
        ..Default::default()
    };
    assert_eq!(l.color([0, 0, 255], 0., s), Some([0, 0, 204]));
    assert_eq!(l.color([0, 0, 255], 1., s), Some([0; 3]));
}
