use crate::{bridge::DEST, pad::Frame};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Motion {
    pub left: bool,
    pub second_gate: usize,
    pub either: bool,
    pub axis: usize,
    pub swipe: [usize; 4],
    pub swipe_at: u16,
    pub touch_scale: u16,
    pub friction: u8,
    pub invert_touch: [bool; 2],
    pub rotation: i16,
    pub jitter: u8,
    pub drag: bool,
    pub enter: u16,
    pub exit: u16,
    pub adaptive: bool,
    pub trackball: bool,
    pub finish_swipe: bool,
    pub steer_right: bool,
    pub trim: i16,
    pub damping: u8,
    pub pitch: u16,
    pub smoothing: u8,
    pub roll: bool,
    pub toggle: bool,
    pub steering: bool,
    pub degrees: u8,
    pub flick: bool,
    pub turn: u16,
    pub duration: u16,
    pub regions: bool,
    pub split: [u16; 2],
    pub taps: [usize; 4],
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            left: false,
            second_gate: 14,
            either: false,
            axis: 0,
            swipe: [17; 4],
            swipe_at: 4000,
            touch_scale: 100,
            friction: 18,
            invert_touch: [false; 2],
            rotation: 0,
            jitter: 0,
            drag: false,
            enter: 26000,
            exit: 18000,
            adaptive: false,
            trackball: false,
            finish_swipe: false,
            steer_right: false,
            trim: 0,
            damping: 0,
            pitch: 100,
            smoothing: 12,
            roll: false,
            toggle: false,
            steering: false,
            degrees: 45,
            flick: false,
            turn: 3600,
            duration: 110,
            regions: false,
            split: [960, 471],
            taps: [17; 4],
        }
    }
}
impl Motion {
    pub fn valid(&self) -> bool {
        self.second_gate <= 14
            && self.axis <= 2
            && self.swipe.iter().all(|&k| k < DEST.len())
            && (100..=32000).contains(&self.swipe_at)
            && self.touch_scale <= 300
            && (1..=80).contains(&self.friction)
            && self.enter > self.exit
            && self.enter <= 32767
            && self.pitch <= 300
            && self.smoothing <= 100
            && (10..=90).contains(&self.degrees)
            && (100..=20000).contains(&self.turn)
            && (20..=500).contains(&self.duration)
            && self.split[0] <= 1920
            && self.split[1] <= 942
            && self.taps.iter().all(|&v| v < DEST.len())
    }
    pub fn gate(&self, first: usize, b: u32) -> bool {
        let on = |k: usize| b & (1 << k) != 0;
        match (first, self.second_gate) {
            (14, 14) => true,
            (14, k) | (k, 14) => on(k),
            (i, j) if self.either => on(i) || on(j),
            (i, j) => on(i) && on(j),
        }
    }
    pub fn absolute(&self, f: Frame) -> Option<[i32; 2]> {
        let (x, y) = f.touch[0]?;
        if f.touch[1].is_some() {
            return None;
        }
        Some(std::array::from_fn(|i| {
            let max = [1919, 941][i];
            let n = ([x, y][i] as i64).min(max) * 65535 / max;
            if self.invert_touch[i] {
                65535 - n as i32
            } else {
                n as i32
            }
        }))
    }
    pub fn region(&self, x: i32, y: i32) -> usize {
        self.taps[(x >= self.split[0] as i32) as usize + 2 * (y >= self.split[1] as i32) as usize]
    }
    pub fn edit(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::*;
        ui.collapsing("Advanced motion, steering and Flick Stick", |ui| {
            ui.horizontal_wrapped(|ui|{ui.label("Gyro axes");for (i,label) in ["Both","Horizontal","Vertical"].iter().enumerate(){ui.selectable_value(&mut self.axis,i,*label);}});
ui.collapsing("Gyro swipes • active while aiming",|ui|{ui.add(Slider::new(&mut self.swipe_at,100..=32000).text("Motion threshold"));for(i,key)in self.swipe.iter_mut().enumerate(){ui.horizontal(|ui|{ui.label(["Left","Right","Up","Down"][i]);ComboBox::from_id_salt(("swipe",i)).selected_text(DEST[*key]).show_ui(ui,|ui|{for(j,n)in DEST.iter().enumerate(){ui.selectable_value(key,j,*n);}});});}});
ui.collapsing("Touchpad mouse response",|ui|{
ui.add(Slider::new(&mut self.touch_scale,1..=300).text("Sensitivity").suffix("%"));ui.add(Slider::new(&mut self.rotation,-180..=180).text("Rotation").suffix("°"));ui.add(Slider::new(&mut self.jitter,0..=12).text("Ignore movement up to"));ui.add(Slider::new(&mut self.friction,1..=80).text("Trackball friction"));
ui.checkbox(&mut self.invert_touch[0],"Invert horizontal");ui.checkbox(&mut self.invert_touch[1],"Invert vertical");ui.checkbox(&mut self.drag,"Tap then touch again within 300 ms to drag");});
ui.checkbox(&mut self.finish_swipe,"Finish 90 ms gyro swipes after releasing aim"); ui.checkbox(&mut self.trackball, "Touchpad trackball momentum");
            ui.checkbox(&mut self.left, "Aim with left stick");
            ui.checkbox(&mut self.adaptive, "Reduce smoothing during fast turns");
            ComboBox::from_id_salt("second gate").selected_text(if self.second_gate==14{"No second button"}else{crate::bridge::SRC[self.second_gate]}).show_ui(ui,|ui|{ui.selectable_value(&mut self.second_gate,14,"No second button");for (i,k) in crate::bridge::SRC[..14].iter().enumerate(){ui.selectable_value(&mut self.second_gate,i,*k);}});
if self.second_gate!=14{ui.checkbox(&mut self.either,"Either button activates (otherwise require both)");}
ui.checkbox(&mut self.toggle, "Toggle gyro on button press");
            ui.checkbox(&mut self.roll, "Use roll instead of yaw");
            ui.add(
                Slider::new(&mut self.pitch, 0..=300)
                    .text("Vertical scale")
                    .suffix("%"),
            );
            ui.add(
                Slider::new(&mut self.smoothing, 0..=100)
                    .text("Smoothing")
                    .suffix(" ms"),
            );
            ui.checkbox(&mut self.steering, "Accelerometer steering");
            if self.steering {
                ui.checkbox(&mut self.steer_right, "Steer on right X");
                ui.add(
                    Slider::new(&mut self.trim, -45..=45)
                        .text("Center trim")
                        .suffix("°"),
                );
                ui.add(
                    Slider::new(&mut self.damping, 0..=150)
                        .text("Steering filter")
                        .suffix(" ms"),
                );
            }
            ui.add(
                Slider::new(&mut self.degrees, 10..=90)
                    .text("Full tilt")
                    .suffix("°"),
            );
            ui.checkbox(
                &mut self.flick,
                "Flick Stick • right stick to horizontal mouse",
            );
            if self.flick{ui.add(Slider::new(&mut self.enter,1000..=32767).text("Flick entry"));self.exit=self.exit.min(self.enter-1);ui.add(Slider::new(&mut self.exit,0..=self.enter-1).text("Flick release"));if self.steering&&self.steer_right{ui.label("Right steering drives Flick Stick. Use left steering for independent control.");}}
ui.add(Slider::new(&mut self.turn, 100..=20000).text("Mouse counts per turn"));
            ui.add(
                Slider::new(&mut self.duration, 20..=500)
                    .text("Turn duration")
                    .suffix(" ms"),
            );
            ui.label(
                "Flick Stick overrides right-stick mouse. Pair with gyro mouse for vertical aim.",
            );
        });
        ui.checkbox(
            &mut self.regions,
            "Use four touch regions instead of left and right taps",
        );
        if self.regions {
            ui.add(Slider::new(&mut self.split[0], 100..=1820).text("Horizontal split"));
            ui.add(Slider::new(&mut self.split[1], 100..=842).text("Vertical split"));
            Grid::new("regions").show(ui, |ui| {
                for i in 0..4 {
                    ui.label(["Upper left", "Upper right", "Lower left", "Lower right"][i]);
                    ComboBox::from_id_salt(("region", i))
                        .selected_text(DEST[self.taps[i]])
                        .show_ui(ui, |ui| {
                            for (k, name) in DEST.iter().enumerate() {
                                ui.selectable_value(&mut self.taps[i], k, *name);
                            }
                        });
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        }
    }
}
#[derive(Default)]
pub struct Flick {
    steer: f32,
    angle: Option<f32>,
    remaining: f32,
    left: f32,
}
impl Flick {
    pub fn update(&mut self, m: &Motion, f: Frame, o: &mut [i32; 19], dt: f32) -> f32 {
        if m.steering && !f.basic {
            let x = f.motion[3] as f32;
            let y = (f.motion[4] as f32).hypot(f.motion[5] as f32);
            if x.hypot(y) > 1000. {
                let aim = ((x.atan2(y).to_degrees() - m.trim as f32) / m.degrees as f32 * 32767.)
                    .clamp(-32767., 32767.);
                self.steer += (aim - self.steer)
                    * if m.damping == 0 {
                        1.
                    } else {
                        1. - (-1000. * dt / m.damping as f32).exp()
                    };
                o[if m.steer_right { 13 } else { 11 }] = self.steer.round() as i32;
            }
        }
        if !m.flick {
            return 0.;
        }
        let (x, y) = (o[13] as f32, o[14] as f32);
        o[13] = 0;
        o[14] = 0;
        let radius = x.hypot(y);
        let mut move_by = 0.;
        if radius >= m.enter as f32 {
            let angle = x.atan2(-y);
            let scale = m.turn as f32 / std::f32::consts::TAU;
            if let Some(old) = self.angle {
                let diff = angle - old;
                move_by = diff.sin().atan2(diff.cos()) * scale
            } else {
                self.remaining = angle * scale;
                self.left = m.duration as f32 / 1000.;
            }
            self.angle = Some(angle)
        } else if radius <= m.exit as f32 {
            self.angle = None
        }
        if self.left > 0. {
            let n = self.remaining * (dt / self.left).min(1.);
            self.remaining -= n;
            self.left -= dt;
            move_by += n
        }
        move_by
    }
}
#[test]
fn turns() {
    let m = Motion {
        flick: true,
        steering: true,
        taps: [1, 2, 3, 4],
        ..Default::default()
    };
    assert_eq!(m.region(1000, 800), 4);
    let mut flick = Flick::default();
    let mut n = 0.;
    for _ in 0..50 {
        let mut o = [0; 19];
        o[13] = 32767;
        n += flick.update(
            &m,
            Frame {
                motion: [0, 0, 0, 8192, 0, 8192],
                ..Default::default()
            },
            &mut o,
            0.004,
        );
        assert_eq!(o[11], 32767);
        assert_eq!(o[13], 0);
    }
    assert!((n - 900.).abs() < 0.1)
}
#[test]
fn absolute_and_gates() {
    let mut m = Motion {
        second_gate: 5,
        ..Default::default()
    };
    assert!(!m.gate(4, 16));
    assert!(m.gate(4, 48));
    m.either = true;
    assert!(m.gate(4, 32));
    let mut f = Frame {
        touch: [Some((1919, 0)), None],
        ..Default::default()
    };
    assert_eq!(m.absolute(f), Some([65535, 0]));
    m.invert_touch = [true, true];
    assert_eq!(m.absolute(f), Some([0, 65535]));
    f.touch[1] = Some((1, 2));
    assert_eq!(m.absolute(f), None);
}
