use crate::pad::Frame;
use eframe::egui::*;
use std::collections::VecDeque;
type Snapshot = Result<([i32; 19], [i32; 19]), String>;
#[derive(Default, Clone)]
pub struct Live {
    pub waiting: Option<u64>,
    pub readback: Option<Snapshot>,
    pub mapped: [i32; 19],
    pub gap: u64,
    pub color: Option<[u8; 3]>,
    pub error: Option<String>,
    pub n: u64,
    pub gaps: VecDeque<u64>,
}
impl Live {
    pub fn add(&mut self, g: u64) {
        if self.n > 0 {
            if self.gaps.len() >= 1000 {
                self.gaps.pop_front();
            }
            self.gaps.push_back(g);
        }
        self.n += 1;
        self.gap = g;
    }
}
#[derive(Default)]
pub struct Scope {
    baseline: Option<[f32; 2]>,
    samples: VecDeque<(Frame, [i32; 19])>,
    rings: [[f32; 32]; 2],
    pub sim: crate::lighting::State,
    axis: usize,
    freeze: bool,
    bounce: [usize; 14],
    press: [Option<std::time::Instant>; 14],
}
impl Scope {
    pub fn push(&mut self, f: Frame, v: [i32; 19]) {
        if self.freeze {
            return;
        }
        if let Some((last, _)) = self.samples.back() {
            for i in 0..14 {
                let mask = 1 << i;
                if f.buttons & mask != 0 && last.buttons & mask == 0 {
                    let t = std::time::Instant::now();
                    if self.press[i]
                        .replace(t)
                        .is_some_and(|a| t.duration_since(a).as_millis() < 25)
                    {
                        self.bounce[i] += 1
                    }
                }
            }
        }
        if self.samples.len() >= 1000 {
            self.samples.pop_front();
        }
        self.samples.push_back((f, v));
        for i in 0..2 {
            let x = f.axis[2 * i] as f32 - 127.5;
            let y = f.axis[2 * i + 1] as f32 - 127.5;
            let r = x.hypot(y) / 127.5;
            if r > 0.55 {
                let k = ((y.atan2(x) / std::f32::consts::TAU * 32.).round() as i32).rem_euclid(32)
                    as usize;
                self.rings[i][k] = self.rings[i][k].max(r);
            }
        }
    }
    fn offsets(&self) -> [f32; 2] {
        std::array::from_fn(|i| {
            self.samples
                .iter()
                .map(|(f, _)| f.offset(i))
                .fold(0., f32::max)
        })
    }
    pub fn panel(&mut self, ui: &mut Ui, w: Option<&crate::bridge::Bridge>, mode: usize) {
        ui.horizontal_wrapped(|ui| {
            ui.heading("PadScope");
            ui.checkbox(&mut self.freeze, "Freeze trace");
            if ui
                .add_enabled(!self.samples.is_empty(), Button::new("Set baseline"))
                .clicked()
            {
                self.baseline = Some(self.offsets());
            }
            if ui.button("Clear samples").clicked() {
                let baseline = self.baseline;
                *self = Self {
                    baseline,
                    ..Default::default()
                };
            }
            if ui.button("Reset all").clicked() {
                *self = Self::default()
            }
        });
        if let Some(base) = self.baseline {
            let now = self.offsets();
            ui.label(format!(
                "Peak raw offset • baseline L {:.1}% R {:.1}%   current L {:.1}% R {:.1}%",
                base[0], base[1], now[0], now[1]
            ));
        }
        if let Some(w) = w {
            let v = w.stats.lock().unwrap().clone();
            if let Some(t) = v.waiting {
                ui.label(format!(
                    "Reserved • waiting for the same controller • {t} s"
                ));
            }
            if let Some(res) = v.readback {
                match res {
                    Ok((actual, sent)) => {
                        let diff = actual.iter().zip(sent).filter(|(x, y)| **x != *y).count();
                        ui.monospace(format!(
                            "Kernel evdev • 10 Hz   axes {:?}   triggers {:?}   {diff} differences",
                            &actual[11..15],
                            &actual[15..17]
                        ));
                        ui.small("Compared with the same output sample in device units. Game processing may differ.");
                    }
                    Err(e) => {
                        ui.label(format!("Kernel readback unavailable • {e}"));
                    }
                }
            }
            let mut g: Vec<_> = v.gaps.into_iter().collect();
            g.sort_unstable();
            if !g.is_empty() {
                ui.label(format!("Worker report intervals • {} samples    Median {:.2} ms    P95 {:.2} ms    Peak {:.2} ms",g.len(),g[g.len()/2] as f32/1000.,g[(g.len()-1)*95/100] as f32/1000.,g.last().unwrap().to_owned() as f32/1000.));
            }
            if !matches!(mode, 2 | 3) {
                ui.monospace(format!(
                    "Sent axes {:?}    Triggers {:?}",
                    &v.mapped[11..15],
                    &v.mapped[15..17]
                ));
            }
        } else {
            ui.label("Start output to measure input-worker intervals. Graphs use the latest 1,000 monitor reports.");
        }
        ui.horizontal_wrapped(|ui| {
            for (i, n) in ["LX", "LY", "RX", "RY", "L2", "R2", "Pitch", "Yaw", "Roll"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.axis, i, *n);
            }
        });
        let a = self.axis;
        ui.horizontal(|ui| {
            ui.colored_label(crate::blue(), "Raw");
            if !matches!(mode, 2 | 3) && a < 6 {
                ui.colored_label(crate::mint(), "Profile preview");
            }
            ui.label("Oldest to newest");
        });
        let (r, p) = ui.allocate_painter(vec2(ui.available_width(), 150.), Sense::hover());
        let b = r.rect;
        p.rect_filled(b, 6., crate::card_color());
        p.hline(b.x_range(), b.center().y, Stroke::new(1_f32, crate::line()));
        for mapped in [false, true] {
            if mapped && (a >= 6 || matches!(mode, 2 | 3)) {
                continue;
            }
            let points: Vec<_> = self
                .samples
                .iter()
                .enumerate()
                .map(|(i, (f, v))| {
                    let y = match a {
                        0..=3 => {
                            if mapped {
                                v[11 + a] as f32 / 32767.
                            } else {
                                f.axis[a] as f32 / 127.5 - 1.
                            }
                        }
                        4 | 5 => {
                            if mapped {
                                v[11 + a] as f32 / 127.5 - 1.
                            } else {
                                f.trigger[a - 4] as f32 / 127.5 - 1.
                            }
                        }
                        _ => f.motion[a - 6] as f32 / 1600.,
                    };
                    pos2(
                        b.left() + i as f32 * b.width() / self.samples.len() as f32,
                        b.center().y - 70. * y.clamp(-1., 1.),
                    )
                })
                .collect();
            if points.len() > 1 {
                p.add(Shape::line(
                    points,
                    Stroke::new(1.6_f32, if mapped { crate::mint() } else { crate::blue() }),
                ));
            }
        }
        ui.label("Rotate each stick around its edge. Coverage uses 32 directions. Clear before each test.");
        ui.columns(2, |cols| {
            for (i, c) in cols.iter_mut().enumerate() {
                let ring = self.rings[i];
                let count = ring.iter().filter(|r| **r > 0.).count();
                c.strong(format!("{} stick   {count}/32", ["Left", "Right"][i]));
                if count == 32 {
                    c.label(format!(
                        "Mean radial error {:.1}%",
                        ring.iter().map(|r| (r - 1.).abs()).sum::<f32>() * 100. / 32.
                    ));
                }
                let (r, g) = c.allocate_painter(vec2(c.available_width(), 174.), Sense::hover());
                let o = r.rect.center();
                g.circle_stroke(o, 60., Stroke::new(1_f32, crate::muted()));
                for (f, _) in &self.samples {
                    let xy = vec2(
                        f.axis[i * 2] as f32 - 127.5,
                        f.axis[i * 2 + 1] as f32 - 127.5,
                    );
                    g.circle_filled(
                        o + xy * 60. / 127.5,
                        1.6,
                        crate::blue().gamma_multiply(0.28),
                    );
                }
                for (k, r) in ring.iter().enumerate() {
                    if *r > 0. {
                        g.circle_filled(
                            o + Vec2::angled(k as f32 * std::f32::consts::TAU / 32.) * 60. * *r,
                            2.5,
                            crate::mint(),
                        );
                    }
                }
            }
        });
        ui.label(format!(
            "Rapid re-presses under 25 ms since clear • {}",
            self.bounce.iter().sum::<usize>()
        ));
        for (i, n) in self.bounce.iter().enumerate() {
            if *n > 0 {
                ui.label(format!("{}   {n}", crate::bridge::SRC[i]));
            }
        }
    }
}
#[test]
fn bounded() {
    let mut s = Scope::default();
    for _ in 0..1100 {
        s.push(Frame::default(), [0; 19])
    }
    assert_eq!(s.samples.len(), 1000);
    assert_eq!(s.rings[0].iter().filter(|x| **x > 0.).count(), 1);
}

#[test]
fn offsets_baseline() {
    let mut scope = Scope::default();
    scope.push(
        Frame {
            axis: [128; 4],
            ..Default::default()
        },
        [0; 19],
    );
    let a = scope.offsets();
    scope.push(
        Frame {
            axis: [255, 128, 128, 128],
            ..Default::default()
        },
        [0; 19],
    );
    assert!(scope.offsets()[0] > a[0]);
    assert_eq!(scope.offsets()[1], a[1]);
}
