use crate::{bridge::Profile, pad::Frame};
use eframe::egui::*;
use std::time::{Duration, Instant};
#[derive(Default, Debug, PartialEq, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    #[default]
    Normal,
    Exclusive,
    Hair,
    Hip,
}
#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Precision {
    pub axial: bool,
    pub independent: bool,
    pub dead: [u8; 2],
    pub boost: [u8; 2],
    pub trigger_limit: u8,
    pub trigger_bezier: bool,
    pub trigger_points: [u8; 4],
    pub square: bool,
    pub rotation: i16,
    pub vertical: u16,
    pub bezier: bool,
    pub points: [u8; 4],
    pub stage: Stage,
    pub hysteresis: u8,
    pub delay: u16,
    pub fuzz: u8,
}
impl Default for Precision {
    fn default() -> Self {
        Self {
            axial: false,
            independent: false,
            dead: [8; 2],
            boost: [0; 2],
            trigger_limit: 100,
            trigger_bezier: false,
            trigger_points: [25, 25, 75, 75],
            square: false,
            rotation: 0,
            vertical: 100,
            bezier: false,
            points: [25, 25, 75, 75],
            stage: Stage::Normal,
            hysteresis: 12,
            delay: 90,
            fuzz: 0,
        }
    }
}
impl Precision {
    pub fn curve(&self, x: f32) -> f32 {
        Self::cubic(self.points, x)
    }
    pub fn cubic(points: [u8; 4], x: f32) -> f32 {
        let [a, b, c, d] = points.map(|v| v.min(100) as f32 / 100.);
        let f = |t: f32, p: f32, q: f32| {
            3. * (1. - t).powi(2) * t * p + 3. * (1. - t) * t * t * q + t * t * t
        };
        if x <= 0. || x >= 1. {
            return x.clamp(0., 1.);
        }
        let (mut l, mut h) = (0., 1.);
        for _ in 0..14 {
            let t = (l + h) * 0.5;
            if f(t, a, c) < x {
                l = t
            } else {
                h = t
            }
        }
        f((l + h) * 0.5, b, d)
    }
    pub fn stick(&self, p: &Profile, i: usize, f: Frame) -> [f32; 2] {
        let [x, y] = p.corrected(f, i);
        let (s, c) = (self.rotation as f32).to_radians().sin_cos();
        let x1 = x * c - y * s;
        let y1 = (x * s + y * c) * self.vertical as f32 / 100.;
        let d = p.zone[i] as f32 / 100.;
        let max = p.tuning.max[i] as f32 / 100.;
        let response = |v: f32| p.tuning.curve(i, (v - d) / (max - d), p.curves[i]);
        if self.axial && self.independent {
            return std::array::from_fn(|j| {
                let v = [x1, y1][j];
                let d = self.dead[j] as f32 / 100.;
                if v.abs() <= d {
                    return 0.;
                }
                let base = p.tuning.anti[i] as f32 / 100.;
                let y = (p.tuning.curve(i, (v.abs() - d) / (max - d), p.curves[i]) - base)
                    / (1. - base);
                let a = self.boost[j] as f32 / 100.;
                v.signum() * (a + (1. - a) * y)
            });
        }
        if self.axial {
            return [x1, y1].map(|a| a.signum() * response(a.abs()));
        }
        let r = x1.hypot(y1);
        let divisor = if self.square {
            x1.abs().max(y1.abs())
        } else {
            r
        };
        let k = response(r) / divisor.max(0.00001);
        [x1 * k, y1 * k]
    }
    pub fn edit(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.axial, "Axial dead zones");
        if self.axial {
            ui.checkbox(&mut self.independent, "Separate X and Y response");
            if self.independent {
                for (j, axis) in ["X", "Y"].iter().enumerate() {
                    ui.add(
                        Slider::new(&mut self.dead[j], 0..=50).text(format!("{axis} dead zone %")),
                    );
                    ui.add(
                        Slider::new(&mut self.boost[j], 0..=75)
                            .text(format!("{axis} anti-dead zone %")),
                    );
                }
            }
        }
        ui.add(Slider::new(&mut self.trigger_limit, 1..=100).text("Trigger output cap %"));
        ui.checkbox(&mut self.trigger_bezier, "Trigger Bézier response");
        if self.trigger_bezier {
            for (v, label) in self.trigger_points.iter_mut().zip(["X1", "Y1", "X2", "Y2"]) {
                ui.add(Slider::new(v, 0..=100).text(label));
            }
        }
        ui.add_enabled(
            !self.axial,
            Checkbox::new(&mut self.square, "Square output"),
        );
        ui.add(
            Slider::new(&mut self.rotation, -180..=180)
                .text("Rotation")
                .suffix("°"),
        );
        ui.add(
            Slider::new(&mut self.vertical, 10..=200)
                .text("Vertical scale")
                .suffix("%"),
        );
        ui.add(Slider::new(&mut self.fuzz, 0..=12).text("Noise filter"));
        ui.checkbox(&mut self.bezier, "Cubic Bézier response");
        if self.bezier {
            for (v, name) in self.points.iter_mut().zip(["X1", "Y1", "X2", "Y2"]) {
                ui.add(Slider::new(v, 0..=100).text(name));
            }
        }
        ui.horizontal_wrapped(|ui| {
            for stage in [Stage::Normal, Stage::Exclusive, Stage::Hair, Stage::Hip] {
                ui.selectable_value(&mut self.stage, stage, format!("{stage:?}"));
            }
        });
        match self.stage {
            Stage::Hair => {
                ui.add(Slider::new(&mut self.hysteresis, 1..=100).text("Hair travel"));
            }
            Stage::Hip => {
                ui.add(
                    Slider::new(&mut self.delay, 10..=500)
                        .text("Soft pull delay")
                        .suffix(" ms"),
                );
            }
            Stage::Exclusive => {
                ui.label("Full pull replaces the first stage.");
            }
            _ => {}
        }
    }
}
#[derive(Default)]
pub struct Filter {
    last: Option<Frame>,
    edge: [Option<Instant>; 15],
    start: [Option<Instant>; 2],
    high: [bool; 2],
    peak: [u8; 2],
}
impl Filter {
    pub fn apply(&mut self, p: &Profile, mut f: Frame, now: Instant) -> Frame {
        let t = &p.tuning;
        if let Some(prev) = self.last {
            for (i, edge) in self.edge.iter_mut().enumerate() {
                let mask = if i == 14 { 0xff << 14 } else { 1 << i };
                if (prev.buttons ^ f.buttons) & mask != 0 {
                    if edge.is_some_and(|at| {
                        now.duration_since(at) < Duration::from_millis(t.debounce as u64)
                    }) {
                        f.buttons = (f.buttons & !mask) | (prev.buttons & mask)
                    } else {
                        *edge = Some(now)
                    }
                }
            }
            for i in 0..4 {
                if f.axis[i].abs_diff(prev.axis[i]) <= t.precise[i / 2].fuzz
                    && (f.axis[i] as i16 - 128 - p.center[i] as i16).abs() > 1
                    && !matches!(f.axis[i], 0 | 255)
                {
                    f.axis[i] = prev.axis[i]
                }
            }
        }
        self.last = Some(f);
        for i in 0..2 {
            let opt = &t.precise[i];
            let raw = f.trigger[i];
            let threshold = opt.hysteresis.max(1);
            match opt.stage {
                Stage::Hair => {
                    if self.high[i] {
                        self.peak[i] = self.peak[i].max(raw);
                        if self.peak[i] - raw >= threshold || raw <= t.trigger_min[i] {
                            self.high[i] = false;
                            self.peak[i] = raw;
                        }
                    } else {
                        self.peak[i] = self.peak[i].min(raw);
                        if (raw - self.peak[i] >= threshold && raw > t.trigger_min[i])
                            || raw >= t.trigger_max[i]
                        {
                            self.high[i] = true;
                            self.peak[i] = raw;
                        }
                    }
                    f.trigger[i] = if self.high[i] { 255 } else { 0 };
                }
                Stage::Hip => {
                    if raw <= t.trigger_min[i] {
                        self.start[i] = None
                    } else if raw >= t.trigger_max[i] {
                        self.start[i] = Some(
                            now.checked_sub(Duration::from_millis(opt.delay.into()))
                                .unwrap_or(now),
                        );
                    } else if now.duration_since(*self.start[i].get_or_insert(now))
                        < Duration::from_millis(opt.delay as u64)
                    {
                        f.trigger[i] = 0;
                    }
                }
                _ => {}
            }
            if matches!(opt.stage, Stage::Hair | Stage::Hip) {
                let bit = 1 << (6 + i);
                if f.trigger[i] > t.trigger_min[i] {
                    f.buttons |= bit
                } else {
                    f.buttons &= !bit
                }
            }
        }
        f
    }
}
#[test]
fn geometry() {
    let mut p = Profile::default();
    let f = Frame {
        axis: [255, 255, 128, 128],
        ..Default::default()
    };
    let opt = &mut p.tuning.precise[0];
    opt.bezier = true;
    for x in 0..100 {
        let v = x as f32 / 100.;
        assert!((opt.curve(v) - v).abs() < 0.001)
    }
    opt.square = true;
    assert_eq!(&p.output(f)[11..13], &[32767, 32767]);
    p.tuning.precise[0].axial = true;
    assert_eq!(
        p.output(Frame {
            axis: [255, 131, 128, 128],
            ..f
        })[12],
        0
    );
}
#[test]
fn stages() {
    let t = Instant::now();
    let mut p = Profile::default();
    p.tuning.debounce = 10;
    p.tuning.precise[0].stage = Stage::Hair;
    let mut filter = Filter::default();
    for (ms, v, b, want) in [
        (0, 0, 0, 0),
        (1, 20, 1, 255),
        (2, 18, 0, 255),
        (15, 7, 0, 0),
    ] {
        let f = filter.apply(
            &p,
            Frame {
                trigger: [v, 0],
                buttons: b,
                ..Default::default()
            },
            t + Duration::from_millis(ms),
        );
        assert_eq!(f.trigger[0], want);
        assert_eq!(f.buttons & 1, u32::from(ms == 1 || ms == 2));
    }
}
#[test]
fn calibrated_rest() {
    let mut p = Profile {
        center: [-8; 4],
        zone: [0; 2],
        ..Profile::default()
    };
    p.tuning.precise[0].fuzz = 6;
    p.tuning.anti[0] = 25;
    let mut filter = Filter::default();
    for x in [125, 120] {
        let f = filter.apply(
            &p,
            Frame {
                axis: [x, 120, 120, 120],
                ..Default::default()
            },
            Instant::now(),
        );
        assert_eq!(f.axis[0], x);
        if x == 120 {
            assert_eq!(&p.output(f)[11..13], &[0, 0]);
        }
    }
}
#[test]
fn axial_and_trigger_cap() {
    let mut p = Profile::default();
    let q = &mut p.tuning.precise[0];
    q.axial = true;
    q.independent = true;
    q.dead = [50, 0];
    q.trigger_limit = 50;
    q.trigger_bezier = true;
    p.tuning.full[0] = 3;
    let o = p
        .mapped(Frame {
            axis: [160, 160, 128, 128],
            trigger: [255, 0],
            ..Default::default()
        })
        .0;
    assert_eq!(o[11], 0);
    assert!(o[12] > 0);
    assert_eq!(o[15], 128);
    assert_eq!(o[3], 1);
}
