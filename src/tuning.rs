use crate::{
    bridge::{Profile, DEST, SRC},
    pad::Frame,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tuning {
    pub extended_keys: bool,
    pub outer: [usize; 2],
    pub radius: [u8; 2],
    pub precise: [crate::precision::Precision; 2],
    pub debounce: u8,
    pub anti: [u8; 2],
    pub max: [u8; 2],
    pub snap: [u8; 2],
    pub custom: [bool; 2],
    pub points: [[u8; 3]; 2],
    pub trigger_min: [u8; 2],
    pub trigger_max: [u8; 2],
    pub trigger_curve: [i16; 2],
    pub threshold: [u8; 2],
    pub full: [usize; 2],
    pub shift: usize,
    pub layer: [usize; 18],
    pub second: usize,
    pub alternate: [usize; 18],
}
impl Default for Tuning {
    fn default() -> Self {
        Self {
            extended_keys: false,
            outer: [17; 2],
            radius: [90; 2],
            precise: Default::default(),
            debounce: 0,
            anti: [0; 2],
            max: [100; 2],
            snap: [0; 2],
            custom: [false; 2],
            points: [[25, 50, 75]; 2],
            trigger_min: [0; 2],
            trigger_max: [255; 2],
            trigger_curve: [0; 2],
            threshold: [128; 2],
            full: [17; 2],
            shift: 14,
            layer: [DEST.len(); 18],
            second: 14,
            alternate: [DEST.len(); 18],
        }
    }
}
impl Tuning {
    pub fn current() -> Self {
        Self {
            extended_keys: true,
            ..Default::default()
        }
    }
    pub fn upgrade(&mut self) {
        if !self.extended_keys {
            for k in self.layer.iter_mut().chain(self.alternate.iter_mut()) {
                if *k == 70 {
                    *k = DEST.len()
                }
            }
        }
        self.extended_keys = true;
    }
    pub fn valid(&self) -> bool {
        self.outer.iter().all(|&x| x < DEST.len())
            && self.radius.iter().all(|x| (1..=100).contains(x))
            && self.second <= 14
            && self.alternate.iter().all(|&v| v <= DEST.len())
            && self.shift <= 14
            && self.layer.iter().all(|&v| v <= DEST.len())
            && (0..2).all(|i| {
                self.precise[i].dead.iter().all(|&x| x <= 50)
                    && self.precise[i].boost.iter().all(|&x| x <= 75)
                    && (1..=100).contains(&self.precise[i].trigger_limit)
                    && self.precise[i].vertical <= 200
                    && self.precise[i].fuzz <= 12
                    && self.anti[i] <= 75
                    && (51..=100).contains(&self.max[i])
                    && self.snap[i] <= 100
                    && self.points[i].iter().all(|x| *x <= 100)
                    && self.trigger_min[i] < self.trigger_max[i]
                    && self.threshold[i] > 0
                    && self.full[i] < DEST.len()
                    && (-75..=150).contains(&self.trigger_curve[i])
            })
    }
    pub fn trigger(&self, i: usize, val: u8) -> u8 {
        let x = val.saturating_sub(self.trigger_min[i]) as f32
            / (self.trigger_max[i] - self.trigger_min[i]) as f32;
        if val >= self.trigger_max[i] {
            255
        } else {
            let q = &self.precise[i];
            let shaped = if q.trigger_bezier {
                crate::precision::Precision::cubic(q.trigger_points, x)
            } else {
                x.powf(1. + self.trigger_curve[i] as f32 / 100.)
            };
            (shaped * 255.).round().min(254.) as u8
        }
    }
    pub fn curve(&self, i: usize, t: f32, power: i16) -> f32 {
        if t <= 0. {
            return 0.;
        }
        let t = t.min(1.);
        let y = if self.precise[i].bezier {
            self.precise[i].curve(t)
        } else if self.custom[i] {
            let [a, b, c] = self.points[i];
            let v = [0, a, b, c, 100];
            let j = ((t * 4.) as usize).min(3);
            let alpha = t * 4. - j as f32;
            (v[j] as f32 * (1. - alpha) + v[j + 1] as f32 * alpha) / 100.
        } else {
            t.powf(1. + power as f32 / 100.)
        };
        let a = self.anti[i] as f32 / 100.;
        a + (1. - a) * y
    }
    pub fn muted(&self, i: usize, f: Frame) -> bool {
        if self.second < 14 && f.buttons & (1 << self.second) != 0 {
            return i == self.second && self.alternate[i] >= DEST.len();
        }
        self.shift == i && i < 14 && f.buttons & (1 << i) != 0 && self.layer[i] >= DEST.len()
    }
    pub fn bindings(&self, p: &Profile, f: Frame) -> [usize; 18] {
        let mut map = p.map;
        if self.second < 14 && f.buttons & (1 << self.second) != 0 {
            for (k, v) in map.iter_mut().enumerate() {
                if self.alternate[k] < DEST.len() {
                    *v = self.alternate[k]
                } else if k == self.second {
                    *v = 17
                }
            }
            return map;
        }
        if self.shift < 14 && f.buttons & (1 << self.shift) != 0 {
            for (k, v) in map.iter_mut().enumerate() {
                if self.layer[k] < DEST.len() {
                    *v = self.layer[k]
                } else if k == self.shift {
                    *v = 17
                }
            }
        }
        map
    }
}
pub fn edit(ui: &mut Ui, p: &mut Profile) {
    let t = &mut p.tuning;
    ui.collapsing("Advanced sticks and two-stage triggers", |ui| {
        ui.add(
            Slider::new(&mut t.debounce, 0..=60)
                .text("Button debounce")
                .suffix(" ms"),
        );
        ui.columns(2, |cols| {
            for (i, c) in cols.iter_mut().enumerate() {
                c.push_id(i, |ui| {
                    ui.strong(["Left", "Right"][i]);
                    ui.add(
                        Slider::new(&mut t.anti[i], 0..=75)
                            .suffix("%")
                            .text("Anti-dead zone"),
                    );
                    ui.add(
                        Slider::new(&mut t.max[i], 51..=100)
                            .suffix("%")
                            .text("Full travel at"),
                    );
                    ui.add(
                        Slider::new(&mut t.snap[i], 0..=100)
                            .suffix(" ms")
                            .text("Snapback guard"),
                    );
                    t.precise[i].edit(ui);
                    ui.horizontal(|ui| {
                        ui.label("Outer ring");
                        ComboBox::from_id_salt(("ring", i))
                            .selected_text(DEST[t.outer[i]])
                            .show_ui(ui, |ui| {
                                for (j, n) in DEST.iter().enumerate() {
                                    ui.selectable_value(&mut t.outer[i], j, *n);
                                }
                            });
                    });
                    if t.outer[i] != 17 {
                        ui.add(
                            Slider::new(&mut t.radius[i], 1..=100)
                                .text("Activate at")
                                .suffix("%"),
                        );
                    }
                    ui.add_enabled(
                        !t.precise[i].bezier,
                        Checkbox::new(&mut t.custom[i], "Custom response"),
                    );
                    if t.custom[i] {
                        for (j, v) in t.points[i].iter_mut().enumerate() {
                            ui.add(Slider::new(v, 0..=100).text(format!("At {}%", 25 * (j + 1))));
                        }
                    }
                    let (r, g) =
                        ui.allocate_painter(vec2(ui.available_width(), 70.), Sense::hover());
                    let rect = r.rect.shrink(3.);
                    g.rect_filled(r.rect, 4., crate::bg());
                    let pos = |x: f32, y: f32| {
                        rect.left_bottom() + vec2(x * rect.width(), -y * rect.height())
                    };
                    g.line_segment(
                        [pos(0., 0.), pos(1., 1.)],
                        Stroke::new(1_f32, crate::line()),
                    );
                    let mut last = pos(0., 0.);
                    for j in 1..=100 {
                        let x = j as f32;
                        let next = pos(
                            x / 100.,
                            t.curve(
                                i,
                                (x - p.zone[i] as f32) / (t.max[i] - p.zone[i]) as f32,
                                p.curves[i],
                            ),
                        );
                        g.line_segment([last, next], Stroke::new(2_f32, crate::blue()));
                        last = next
                    }
                    ui.strong(["L2", "R2"][i]);
                    ui.add(
                        Slider::new(&mut t.trigger_min[i], 0..=t.trigger_max[i] - 1).text("Start"),
                    );
                    ui.add(
                        Slider::new(&mut t.trigger_max[i], t.trigger_min[i] + 1..=255)
                            .text("Full pull"),
                    );
                    ui.add(Slider::new(&mut t.trigger_curve[i], -75..=150).text("Curve"));
                    ui.add(Slider::new(&mut t.threshold[i], 1..=255).text("Digital threshold"));
                    ui.label("Additional full-pull action");
                    ComboBox::from_id_salt("full")
                        .selected_text(DEST[t.full[i]])
                        .show_ui(ui, |ui| {
                            for (j, name) in DEST.iter().enumerate() {
                                ui.selectable_value(&mut t.full[i], j, *name);
                            }
                        });
                });
            }
        });
    });
    for (label, shift, layer) in [
        ("Shift layer", &mut t.shift, &mut t.layer),
        (
            "Second shift layer (takes priority)",
            &mut t.second,
            &mut t.alternate,
        ),
    ] {
        ui.push_id(label,|ui|{ui.collapsing(label,|ui|{
ComboBox::from_id_salt("shift").selected_text(if *shift==14{"Disabled"}else{SRC[*shift]}).show_ui(ui,|ui|{ui.selectable_value(shift,14,"Disabled");for(i,name)in SRC[..14].iter().enumerate(){ui.selectable_value(shift,i,*name);}});
ui.label("Hold the modifier for alternate bindings. The modifier itself is muted unless assigned.");
Grid::new("layer").show(ui,|ui|{for i in 0..18{ui.label(SRC[i]);ComboBox::from_id_salt(("alt",i)).selected_text(DEST.get(layer[i]).copied().unwrap_or("Inherit")).show_ui(ui,|ui|{ui.selectable_value(&mut layer[i],DEST.len(),"Inherit");for(j,name)in DEST.iter().enumerate(){ui.selectable_value(&mut layer[i],j,*name);}});if i%2==1{ui.end_row();}}});
});});
    }
}
#[test]
fn tuning() {
    let mut p = Profile::default();
    p.tuning.shift = 4;
    p.tuning.layer[1] = 1;
    p.tuning.full[0] = 2;
    p.tuning.trigger_min[0] = 20;
    p.tuning.trigger_max[0] = 200;
    p.tuning.anti[0] = 25;
    let f = Frame {
        axis: [145, 128, 128, 128],
        buttons: 18,
        trigger: [200, 0],
        ..Default::default()
    };
    let o = p.output(f);
    assert_eq!(&o[..5], &[0, 1, 1, 0, 0]);
    assert_eq!(o[15], 255);
    assert!(o[11] > 8190);
    assert_eq!(p.tuning.trigger(0, 20), 0);
    p.tuning.custom[0] = true;
    p.tuning.points[0][1] = 80;
    assert!((p.tuning.curve(0, 0.5, 0) - 0.85).abs() < 0.001);
}
#[test]
fn snapback_timeout() {
    let mut p = Profile::default();
    p.tuning.snap[0] = 40;
    let mut e = crate::actions::Engine::default();
    let now = std::time::Instant::now();
    for (x, ms, expected) in [(250, 0, 1), (128, 3, 0), (95, 9, 0), (95, 60, -1)] {
        let f = Frame {
            axis: [x, 128, 128, 128],
            ..Default::default()
        };
        assert_eq!(
            e.process(&p, f, now + std::time::Duration::from_millis(ms))[11].signum(),
            expected
        );
    }
}

#[test]
fn inherit_old() {
    let mut t = Tuning::default();
    t.layer[2] = 70;
    t.upgrade();
    assert_eq!(t.layer[2], 82);
    t.layer[2] = 70;
    t.upgrade();
    assert_eq!(t.layer[2], 70);
}
