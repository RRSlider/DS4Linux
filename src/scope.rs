use crate::pad::Frame;
use eframe::egui::*;
use std::collections::VecDeque;
pub type Snapshot = Result<([i32; 19], [i32; 19]), String>;
#[derive(Default, Clone)]
pub struct Live {
    pub waiting: Option<u64>,
    pub readback: Option<Snapshot>,
    pub mapped: [i32; 19],
    pub gap: u64,
    pub trace: Option<VecDeque<(std::time::Instant, Frame, [i32; 19])>>,
    pub lost: u64,
    #[cfg(not(windows))]
    pub underruns: usize,
    pub gyro: Option<bool>,
    pub color: Option<[u8; 3]>,
    pub error: Option<String>,
    pub audio_error: Option<String>,
    #[cfg(not(windows))]
    pub waveform: bool,
    #[cfg(not(windows))]
    pub test_wave: Option<[u8; 2]>,
    pub n: u64,
    pub gaps: VecDeque<u64>,
}
impl Live {
    pub fn record(&mut self, f: Frame, out: [i32; 19]) {
        if let Some(queue) = &mut self.trace {
            if queue.len() >= 2048 {
                queue.pop_front();
                self.lost += 1;
            }
            queue.push_back((std::time::Instant::now(), f, out));
        }
    }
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
    long: bool,
    timestamps: VecDeque<std::time::Instant>,
    saved_times: VecDeque<u64>,
    by_order: bool,
    reference: VecDeque<(Frame, [i32; 19])>,
    path: String,
    message: String,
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
        self.at(f, v, std::time::Instant::now());
    }
    pub fn at(&mut self, f: Frame, v: [i32; 19], time: std::time::Instant) {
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
        while self.samples.len() >= if self.long { 30000 } else { 1000 } {
            self.samples.pop_front();
            self.timestamps.pop_front();
        }
        self.timestamps.push_back(time);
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
            ui.checkbox(&mut self.long, "Long history • 30,000 samples");
            if ui.button("Clear samples").clicked() {
                *self = Self {
                    long: self.long,
                    baseline: self.baseline,
                    saved_times: std::mem::take(&mut self.saved_times),
                    by_order: self.by_order,
                    reference: std::mem::take(&mut self.reference),
                    path: std::mem::take(&mut self.path),
                    ..Default::default()
                };
            }
            if ui.button("Reset all").clicked() {
                *self = Self::default()
            }
        });
        ui.collapsing("Compare sessions • CSV",|ui|{
ui.label("Raw axes, triggers, gyro and profile preview. Monitor arrival times can be batched. No buttons, device IDs or key mappings.");
ui.horizontal_wrapped(|ui|{
ui.add(TextEdit::singleline(&mut self.path).desired_width(340.).hint_text("Absolute path to a .csv file"));
if ui.add_enabled(!self.samples.is_empty(),Button::new("Save new trace")).clicked(){self.message=self.save_trace().unwrap_or_else(|e|e.to_string());}
if ui.button("Load reference").clicked(){self.message=self.load_trace().unwrap_or_else(|e|e.to_string());}
if ui.button("Remove reference").clicked(){self.reference.clear();self.saved_times.clear();self.message.clear();}
});
ui.label(&self.message);});
        if let Some(base) = self.baseline {
            let now = self.offsets();
            ui.label(format!(
                "Peak raw offset • baseline L {:.1}% R {:.1}%   current L {:.1}% R {:.1}%",
                base[0], base[1], now[0], now[1]
            ));
        }
        if let Some(w) = w {
            let v = w.stats.lock().unwrap().clone();
            #[cfg(not(windows))]
            if v.waveform {
                ui.label(format!(
                    "USB waveform haptics active • {} audio underruns",
                    v.underruns
                ));
            }
            if let Some(e) = &v.audio_error {
                ui.label(e);
            }
            if let Some(error) = &v.error {
                ui.label(error);
            }
            if let Some(g) = v.gyro {
                ui.label(if g {
                    "Session gyro enabled"
                } else {
                    "Session gyro disabled"
                });
            }
            if let Some(t) = v.waiting {
                ui.label(format!(
                    "Reserved • waiting for the same controller • {t} s"
                ));
            }
            if let Some(res) = v.readback {
                match res {
                    Ok((actual, sent)) => {
                        let diff = actual.iter().zip(sent).filter(|(x, y)| **x != *y).count();
                        let source = if cfg!(windows) {
                            "XInput (Guide excluded)"
                        } else {
                            "Kernel evdev"
                        };
                        ui.monospace(format!(
                            "{source} • 10 Hz   axes {:?}   triggers {:?}   {diff} differences",
                            &actual[11..15],
                            &actual[15..17]
                        ));
                        ui.small("Compared with the same output sample in device units. Game processing may differ.");
                    }
                    Err(e) => {
                        ui.label(format!("Output readback unavailable • {e}"));
                    }
                }
            }
            let mut g: Vec<_> = v.gaps.into_iter().collect();
            g.sort_unstable();
            if !g.is_empty() {
                ui.label(format!("Worker report intervals • {} samples    Median {:.2} ms    P95 {:.2} ms    P99 {:.2} ms    Peak {:.2} ms",g.len(),g[g.len()/2] as f32/1000.,g[(g.len()-1)*95/100] as f32/1000.,g[(g.len()-1)*99/100]as f32/1000.,g.last().unwrap().to_owned() as f32/1000.));
            }
            if !matches!(mode, 2 | 3) {
                ui.monospace(format!(
                    "Sent axes {:?}    Triggers {:?}",
                    &v.mapped[11..15],
                    &v.mapped[15..17]
                ));
            }
        } else {
            ui.label("Start output to measure input-worker intervals. Long history keeps up to 30,000 reports.");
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
            if !self.reference.is_empty() {
                ui.checkbox(&mut self.by_order, "By sample order")
                    .on_hover_text("Unchecked uses elapsed time from the first sample");
                if a < 6 && !matches!(mode, 2 | 3) {
                    ui.colored_label(Color32::from_rgb(172, 113, 228), "Saved preview");
                }
                ui.colored_label(Color32::from_rgb(218, 137, 41), "Saved raw");
            }
        });
        let (r, p) = ui.allocate_painter(vec2(ui.available_width(), 150.), Sense::hover());
        let b = r.rect;
        p.rect_filled(b, 6., crate::card_color());
        p.hline(b.x_range(), b.center().y, Stroke::new(1_f32, crate::line()));

        let live_time = |i: usize| {
            self.timestamps[i]
                .duration_since(self.timestamps[0])
                .as_micros() as u64
        };
        let span = self.saved_times.back().copied().unwrap_or(0).max(
            self.timestamps
                .len()
                .checked_sub(1)
                .map(live_time)
                .unwrap_or(0),
        );
        for (samples, mapped, saved) in [
            (&self.reference, true, true),
            (&self.reference, false, true),
            (&self.samples, false, false),
            (&self.samples, true, false),
        ] {
            if mapped && (a >= 6 || matches!(mode, 2 | 3)) {
                continue;
            }
            let points: Vec<_> = samples
                .iter()
                .enumerate()
                .step_by(samples.len().div_ceil(1800).max(1))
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
                        b.left()
                            + b.width()
                                * if self.by_order || span == 0 {
                                    i as f32 / (samples.len() - 1).max(1) as f32
                                } else {
                                    (if saved {
                                        self.saved_times[i]
                                    } else {
                                        live_time(i)
                                    }) as f32
                                        / span as f32
                                },
                        b.center().y - 70. * y.clamp(-1., 1.),
                    )
                })
                .collect();
            if points.len() > 1 {
                p.add(Shape::line(
                    points,
                    Stroke::new(
                        1.6_f32,
                        if saved && mapped {
                            Color32::from_rgb(172, 113, 228)
                        } else if saved {
                            Color32::from_rgb(218, 137, 41)
                        } else if mapped {
                            crate::mint()
                        } else {
                            crate::blue()
                        },
                    ),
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

impl Scope {
    const HEADER: &'static str =
        "elapsed_us,lx,ly,rx,ry,l2,r2,pitch,yaw,roll,out_lx,out_ly,out_rx,out_ry,out_l2,out_r2";
    fn trace_path(&self) -> std::io::Result<&std::path::Path> {
        let p = std::path::Path::new(self.path.trim());
        if !p.is_absolute() || p.extension().and_then(|s| s.to_str()) != Some("csv") {
            return Err(std::io::Error::other("Use an absolute .csv path"));
        }
        Ok(p)
    }
    fn save_trace(&self) -> std::io::Result<String> {
        use std::io::Write;
        let mut data = Vec::new();
        writeln!(data, "{}", Self::HEADER)?;
        for ((f, v), t) in self.samples.iter().zip(&self.timestamps) {
            write!(data, "{}", t.duration_since(self.timestamps[0]).as_micros())?;
            for n in f
                .axis
                .into_iter()
                .chain(f.trigger)
                .map(i32::from)
                .chain(f.motion[..3].iter().copied().map(i32::from))
                .chain(v[11..17].iter().copied())
            {
                write!(data, ",{n}")?;
            }
            writeln!(data)?;
        }
        let mut file = std::fs::File::create_new(self.trace_path()?)?;
        file.write_all(&data)?;
        file.sync_all()?;
        Ok(format!("Saved {} samples", self.samples.len()))
    }
    fn load_trace(&mut self) -> std::io::Result<String> {
        use std::io::{Error, Read};
        let invalid = || Error::other("Invalid PadScope CSV (1–30,000 samples)");
        let path = self.trace_path()?;
        if !path.is_file() {
            return Err(invalid());
        }
        let mut data = String::new();
        std::fs::File::open(path)?
            .take(7680001)
            .read_to_string(&mut data)?;
        let mut lines = data.lines();
        if data.len() > 7680000 || lines.next() != Some(Self::HEADER) {
            return Err(invalid());
        }
        let mut rows = Vec::new();
        let mut times = VecDeque::new();
        let mut prev = 0;
        for line in lines {
            let mut fields = line.split(',');
            let t = fields
                .next()
                .and_then(|x| x.parse::<u64>().ok())
                .ok_or_else(invalid)?;
            if t < prev || rows.len() >= 30000 {
                return Err(invalid());
            }
            prev = t;
            times.push_back(t);
            let mut next = || {
                fields
                    .next()
                    .and_then(|x| x.parse::<i32>().ok())
                    .ok_or_else(invalid)
            };
            let mut f = Frame::default();
            let mut v = [0; 19];
            for n in f.axis.iter_mut().chain(&mut f.trigger) {
                *n = u8::try_from(next()?).map_err(|_| invalid())?;
            }
            for n in &mut f.motion[..3] {
                *n = i16::try_from(next()?).map_err(|_| invalid())?;
            }
            for (i, n) in v[11..17].iter_mut().enumerate() {
                *n = next()?;
                if !(if i < 4 { -32767..=32767 } else { 0..=255 }).contains(n) {
                    return Err(invalid());
                }
            }
            if fields.next().is_some() {
                return Err(invalid());
            }
            rows.push((f, v));
        }
        if rows.is_empty() {
            return Err(invalid());
        }
        self.baseline = Some(std::array::from_fn(|i| {
            rows.iter().map(|(f, _)| f.offset(i)).fold(0., f32::max)
        }));
        let start = times[0];
        self.saved_times = times.into_iter().map(|t| t - start).collect();
        self.reference = rows.into();
        Ok(format!(
            "Loaded {} samples over {} ms",
            self.reference.len(),
            (prev - start) / 1000
        ))
    }
}
#[test]
fn csv_comparison() {
    let path = std::env::temp_dir().join(format!("padscope-{}.csv", std::process::id()));
    let mut s = Scope {
        path: path.to_string_lossy().into_owned(),
        ..Default::default()
    };
    for _ in 0..1005 {
        s.push(
            Frame {
                motion: [-900, 50, 2, 0, 0, 0],
                ..Default::default()
            },
            [123; 19],
        );
    }
    s.save_trace().unwrap();
    assert!(s.save_trace().is_err());
    s.load_trace().unwrap();
    assert_eq!(s.reference.len(), 1000);
    assert_eq!(s.saved_times.len(), 1000);
    assert_eq!(s.saved_times[0], 0);
    assert_eq!(s.reference[0].0.motion[0], -900);
    assert_eq!(s.reference[0].1[16], 123);
    std::fs::write(&path, format!("{}\n0,999", Scope::HEADER)).unwrap();
    assert!(s.load_trace().is_err());
    assert_eq!(s.reference.len(), 1000);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn long_buffer() {
    let mut s = Scope {
        long: true,
        ..Default::default()
    };
    for _ in 0..30001 {
        s.push(Frame::default(), [0; 19]);
    }
    assert_eq!(s.samples.len(), 30000);
    s.long = false;
    s.push(Frame::default(), [0; 19]);
    assert_eq!(s.timestamps.len(), 1000);
}
