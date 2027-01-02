#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod actions;
#[cfg_attr(windows, path = "win_aux.rs")]
mod aux;
mod bridge;
mod controls;
mod dsu;
#[cfg(not(windows))]
mod extended;
#[cfg_attr(windows, path = "win_games.rs")]
mod games;
#[cfg(not(windows))]
mod haptics;
mod hardware;
mod integration;
mod layers;
mod lighting;
mod menu;
mod migrate;
mod motion;
mod pad;
mod precision;
#[cfg(not(windows))]
mod release;
mod scope;
mod sony;
mod tuning;
use eframe::egui::*;
use pad::{Device, History, KEYS};
use std::time::{Duration, Instant};
thread_local! {static DARK:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
fn shade(light: [u8; 3], dark: [u8; 3]) -> Color32 {
    let [r, g, b] = if DARK.get() { dark } else { light };
    Color32::from_rgb(r, g, b)
}
fn mint() -> Color32 {
    shade([0, 116, 91], [94, 226, 185])
}
fn blue() -> Color32 {
    shade([0, 94, 181], [124, 188, 255])
}
fn muted() -> Color32 {
    shade([76, 92, 110], [173, 188, 208])
}
fn bg() -> Color32 {
    shade([242, 245, 249], [14, 21, 31])
}
fn card_color() -> Color32 {
    shade([255; 3], [27, 38, 53])
}
fn ink() -> Color32 {
    shade([28, 43, 61], [224, 233, 246])
}
fn line() -> Color32 {
    shade([206, 216, 228], [60, 78, 99])
}
fn card() -> Frame {
    Frame::new()
        .fill(card_color())
        .stroke(Stroke::new(1_f32, line()))
        .corner_radius(4)
        .inner_margin(12)
}
struct Scope {
    check_ui: bool,
    controls: controls::Controls,
    dev: Option<Device>,
    last: Instant,
    retry: Instant,
    status: String,
    live: Option<pad::Frame>,
    history: History,
    since: Instant,
    count: u32,
    rate: f32,

    test: Option<Instant>,
    sample: History,
}
impl Scope {
    fn new() -> Self {
        let t = Instant::now();
        Self {
            check_ui: std::env::args().nth(1).as_deref() == Some("--check-ui"),
            controls: Default::default(),
            dev: None,
            last: t,
            retry: t,
            status: String::new(),
            live: None,
            history: History::default(),
            since: t,
            count: 0,
            rate: 0.,

            test: None,
            sample: History::default(),
        }
    }
    fn poll(&mut self) -> std::io::Result<()> {
        let now = Instant::now();
        if self.dev.is_none() {
            if now < self.retry {
                return Ok(());
            }
            let d = Device::matching(|id| self.controls.available(id))?;
            self.dev = Some(d);
            self.last = now;
            self.since = now;
            self.count = 0;
            self.rate = 0.;
            self.history = History::default();
        }
        let d = self.dev.as_mut().unwrap();
        for _ in 0..256 {
            let Some(f) = d.next()? else { break };
            if self.count == 0 {
                self.status = d.power().unwrap_or_else(|| "Battery unavailable".into())
            }
            self.controls.motion(f);
            self.live = Some(f);
            self.history.push(f);
            self.last = now;
            self.count += 1;
            if let Some(t) = self.test {
                if now >= t + Duration::from_secs(10) {
                    self.test = None
                } else if now >= t {
                    self.sample.push(f)
                }
            }
        }
        let secs = self.since.elapsed().as_secs_f32();
        if secs >= 1. {
            self.rate = self.count as f32 / secs;
            self.count = 0;
            self.since = now
        }
        if self.last.elapsed().as_secs() > 1 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "Waiting for input",
            ));
        }
        Ok(())
    }
    fn stick(&self, ui: &mut Ui, f: pad::Frame, i: usize) {
        let color = [mint(), blue()][i];
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.strong(["Left stick", "Right stick"][i]);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.colored_label(color, format!("{:.1}% offset", f.offset(i)));
                });
            });
            let (r, p) = ui.allocate_painter(vec2(ui.available_width(), 150.), Sense::hover());
            let c = r.rect.center();
            let rad = 65.;
            p.circle_filled(c, rad, bg());
            for n in [0.5, 1.0] {
                p.circle_stroke(
                    c,
                    rad * n,
                    Stroke::new(1_f32, Color32::from_rgb(165, 180, 200)),
                );
            }
            for v in [vec2(rad, 0.), vec2(0., rad)] {
                p.line_segment([c - v, c + v], Stroke::new(1_f32, line()));
            }
            p.circle_stroke(
                c,
                rad * self.controls.zone(i) / 100.,
                Stroke::new(1_f32, color.gamma_multiply(0.65)),
            );
            let mut pos = Vec2::ZERO;
            for j in 0..2 {
                let k = 2 * i + j;
                pos[j] = (f.axis[k] as f32 - 127.5) / 127.5;
                p.text(
                    r.rect.left_center() + vec2(0., j as f32 * 22. - 11.),
                    Align2::LEFT_CENTER,
                    format!("{} {:3}", ["X", "Y"][j], f.axis[k]),
                    FontId::monospace(13.),
                    ink(),
                );
                p.text(
                    r.rect.right_center() + vec2(0., j as f32 * 22. - 11.),
                    Align2::RIGHT_CENTER,
                    format!("{}–{}", self.history.low[k], self.history.high[k]),
                    FontId::monospace(12.),
                    muted(),
                );
            }
            p.circle_stroke(c + pos * rad, 5., Stroke::new(1.5_f32, muted()));
            p.circle_filled(c + self.controls.corrected(f, i) * rad, 3., color);
            ui.horizontal(|ui| {
                ui.strong(["L2", "R2"][i]);
                ui.label(format!("{} / 255", f.trigger[i]));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.colored_label(muted(), format!("Peak  {}", self.history.peak[i]));
                });
            });
            let (bar, paint) = ui.allocate_painter(vec2(ui.available_width(), 5.), Sense::hover());
            paint.rect_filled(bar.rect, 2., crate::line());
            if f.trigger[i] > 0 {
                paint.rect_filled(
                    Rect::from_min_size(
                        bar.rect.min,
                        vec2(bar.rect.width() * f.trigger[i] as f32 / 255., 5.),
                    ),
                    2.,
                    color,
                );
            }
        });
    }
    fn panel(&mut self, ui: &mut Ui) {
        self.controls
            .tabs(ui, self.dev.as_ref(), &self.status, self.rate);
        if self.controls.page != 0 || !self.controls.readings {
            return;
        }
        let Some(f) = self.live else { return };
        ui.columns(2, |cols| {
            for (i, col) in cols.iter_mut().enumerate() {
                self.stick(col, f, i)
            }
        });
        ui.add_space(8.);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.strong("Center test");
                ui.colored_label(muted(), "Leave both sticks untouched.");
                if self.test.is_none() && ui.button("Measure 10 s").clicked() {
                    self.sample = History::default();
                    self.test = Some(Instant::now() + Duration::from_secs(2))
                }
            });
            if let Some(t) = self.test {
                let left = (t + Duration::from_secs(10))
                    .saturating_duration_since(Instant::now())
                    .as_secs_f32();
                ui.label(if left > 10. {
                    "Starting in 2 seconds…".into()
                } else {
                    format!("Sampling   {left:.1} s remaining")
                });
            } else if self.sample.n > 0 {
                ui.colored_label(
                    mint(),
                    format!(
                        "Peak offset     Left {:.1}%      Right {:.1}%      •      {} reports",
                        self.sample.radius[0], self.sample.radius[1], self.sample.n
                    ),
                );
            }
            ui.horizontal(|ui| {
                ui.label("Profile dead zones");
                ui.colored_label(muted(), "Edit in Profiles");
                for i in 0..2 {
                    ui.colored_label(
                        if self.controls.corrected(f, i).length() * 100. <= self.controls.zone(i) {
                            mint()
                        } else {
                            blue()
                        },
                        format!(
                            "{} {:.0}%  {}",
                            ["L", "R"][i],
                            self.controls.zone(i),
                            if self.controls.corrected(f, i).length() * 100.
                                <= self.controls.zone(i)
                            {
                                "inside"
                            } else {
                                "outside"
                            }
                        ),
                    );
                }
            });
        });
        ui.add_space(8.);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.strong("Input history");
                ui.colored_label(mint(), "Held");
                ui.colored_label(blue(), "Seen");
                ui.colored_label(muted(), format!("{} reports", self.history.n));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Clear history").clicked() {
                        self.history = History::default();
                        self.history.push(f)
                    }
                });
            });
            for range in [0..8, 8..14, 14..22] {
                ui.horizontal_wrapped(|ui| {
                    for k in range {
                        let color = if f.buttons & (1 << k) != 0 {
                            mint()
                        } else if self.history.seen & (1 << k) != 0 {
                            blue()
                        } else {
                            muted()
                        };
                        ui.label(
                            RichText::new(format!(" {} ", KEYS[k]))
                                .color(color)
                                .background_color(bg()),
                        );
                    }
                });
            }
        });
        ui.add_space(8.);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.columns(2, |col| {
                col[0].strong("Motion  /  raw");
                for i in 0..2 {
                    let m = &f.motion[i * 3..];
                    col[0].monospace(format!(
                        "{:5} {:6} {:6} {:6}",
                        ["Gyro", "Accel"][i],
                        m[0],
                        m[1],
                        m[2]
                    ));
                }
                col[1].strong("Touchpad");
                let (r, p) =
                    col[1].allocate_painter(vec2(col[1].available_width(), 45.), Sense::hover());
                p.rect_filled(r.rect, 6., bg());
                if f.touch.iter().all(Option::is_none) {
                    p.text(
                        r.rect.center(),
                        Align2::CENTER_CENTER,
                        if self.history.touched {
                            "Touch recorded"
                        } else {
                            "Swipe to test"
                        },
                        FontId::proportional(13.),
                        muted(),
                    );
                }
                for (x, y) in f.touch.into_iter().flatten() {
                    p.circle_filled(
                        r.rect.min
                            + vec2(
                                x as f32 / 1920. * r.rect.width(),
                                y as f32 / 942. * r.rect.height(),
                            ),
                        5.,
                        mint(),
                    );
                }
            });
        });
        ui.colored_label(
            muted(),
            "Hollow marker: raw   •   Solid marker: calibrated   •   Offset and center test use raw readings",
        );
    }
}
impl eframe::App for Scope {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Err(e) = self.poll() {
            self.dev = None;
            self.controls.disconnect();
            self.live = None;
            self.status = e.to_string();
            self.retry = Instant::now() + Duration::from_secs(1);
            self.test = None;
            self.sample = History::default();
        }
        if self.check_ui {
            let n = ctx.cumulative_pass_nr();
            self.controls.page = ((n / 4) % 7) as usize;
            if n == 29 {
                println!(
                    "GUI smoke test finished • 7 pages • controller present {}",
                    self.dev.is_some()
                );
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            ctx.request_repaint();
        }
        self.controls.paint_theme(ctx);
        self.controls.chrome(ctx, self.dev.as_ref(), &self.status);
        CentralPanel::default()
            .frame(Frame::new().fill(bg()).inner_margin(14))
            .show(ctx, |ui| {
                ScrollArea::both()
                    .id_salt((self.controls.page, self.controls.tab))
                    .show(ui, |ui| self.panel(ui));
            });
        ctx.request_repaint_after(Duration::from_millis(if self.dev.is_some() {
            25
        } else {
            500
        }));
    }
}
fn replay(path: &str) -> std::io::Result<()> {
    use std::io::Read;
    let mut file = std::io::BufReader::new(std::fs::File::open(path)?);
    let mut h = History::default();
    let mut b = [0; 64];
    let mut count = 0;
    while file.read(&mut b[..1])? != 0 {
        file.read_exact(&mut b[1..])?;
        h.push(pad::Frame::parse(&b).ok_or(std::io::Error::other("Invalid USB report"))?);
        count += 1;
    }
    if count == 0 {
        return Err(std::io::Error::other("Empty recording"));
    }
    println!("{count} reports. {h:?}");
    Ok(())
}
fn validate(path: &std::path::Path) -> std::io::Result<String> {
    let path = path.canonicalize()?;
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("xml"))
    {
        let (profile, report) = migrate::load(&path)?;
        if !profile.actions.valid() || !profile.tuning.valid() {
            return Err(std::io::Error::other("Invalid imported settings"));
        }
        return Ok(report);
    }
    if path.metadata()?.len() <= 4_000_000
        && serde_json::from_slice::<serde_json::Value>(&std::fs::read(&path)?)?
            .get("ds4linux_layout")
            .is_some()
    {
        return controls::inspect_layout(&path);
    }
    let bank = bridge::Bank::load(&path)?;
    if let Some(msg) = bank.conflict() {
        return Err(std::io::Error::other(msg));
    }
    Ok(format!(
        "{} profiles validated. No output started.",
        bank.list.len()
    ))
}
fn main() -> eframe::Result {
    if let Some(path) = std::env::args().nth(1).filter(|s| s != "--check-ui") {
        match path.as_str() {
            "--version" => println!("DS4Linux {}", env!("CARGO_PKG_VERSION")),
            "--check-profile" => {
                let arg = std::env::args_os().nth(2).unwrap_or_default();
                match validate(std::path::Path::new(&arg)) {
                    Ok(report) => println!("{report}"),
                    Err(e) => {
                        eprintln!("Profile check failed: {e}");
                        std::process::exit(2)
                    }
                }
            }
            "--help" => {
                println!("ds4linux [--version | --check-profile FILE | --check-ui | --benchmark | USB_REPORT_FILE]")
            }
            "--benchmark" => {
                let p = bridge::Profile::default();
                let mut e = actions::Engine::default();
                let start = std::time::Instant::now();
                for i in 0..1_000_000 {
                    let f = pad::Frame {
                        axis: [i as u8, 128, 128, 128],
                        ..Default::default()
                    };
                    std::hint::black_box(e.process(
                        std::hint::black_box(&p),
                        f,
                        std::time::Instant::now(),
                    ));
                }
                println!(
                    "1,000,000 synthetic default mappings, {:.1} ns/mapping",
                    start.elapsed().as_secs_f64() * 1000.
                );
            }
            _ => {
                if let Err(e) = replay(&path) {
                    eprintln!("Replay failed: {e}");
                    std::process::exit(2)
                }
            }
        }
        return Ok(());
    }
    eframe::run_native(
        "DS4Linux",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_inner_size([1020., 780.])
                .with_min_inner_size([810., 440.]),
            ..Default::default()
        },
        Box::new(|cc| {
            cc.egui_ctx.style_mut(|s| {
                s.spacing.button_padding = vec2(10., 5.);
                s.spacing.item_spacing = vec2(9., 6.);
                s.spacing.interact_size.y = 24.;
            });
            #[cfg(windows)]
            let app = Scope::new();
            #[cfg(not(windows))]
            let mut app = Scope::new();
            #[cfg(not(windows))]
            app.controls.install_tray(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn render_connected_and_waiting() {
        let ctx = Context::default();
        let mut scope = Scope::new();
        for live in [
            None,
            Some(pad::Frame {
                axis: [128; 4],
                ..Default::default()
            }),
        ] {
            scope.live = live;
            if let Some(f) = live {
                scope.history.push(f);
            }
            for page in 0..10 {
                scope.controls.page = if page >= 7 { 1 } else { page };
                scope.controls.tab = if page >= 7 { page - 5 } else { 1 };
                let out = ctx.run(RawInput::default(), |ctx| {
                    scope
                        .controls
                        .chrome(ctx, scope.dev.as_ref(), &scope.status);
                    CentralPanel::default().show(ctx, |ui| scope.panel(ui));
                });
                assert!(!out.shapes.is_empty());
            }
        }
    }
    #[test]
    #[ignore]
    fn timed_live_sample() {
        let mut app = Scope::new();
        app.test = Some(Instant::now());
        while app.test.is_some() {
            app.poll().unwrap();
            std::thread::sleep(Duration::from_millis(20));
            assert!(app.history.n < 5000);
        }
        println!("Live test: {:?}, {}", app.sample, app.status);
        assert!(app.sample.n > 2000);
    }
}
