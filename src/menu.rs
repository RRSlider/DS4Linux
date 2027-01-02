use crate::{
    bridge::{DEST, SRC},
    pad::Frame,
};
use eframe::egui::*;
use std::time::{Duration, Instant};
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Menu {
    pub mode: usize,
    gate: usize,
    overlay: bool,
    keys: [usize; 8],
    labels: [String; 8],
}
impl Default for Menu {
    fn default() -> Self {
        Self {
            mode: 0,
            gate: 4,
            overlay: false,
            keys: [17; 8],
            labels: Default::default(),
        }
    }
}
#[derive(Default)]
pub struct State {
    open: bool,
    recenter: bool,
    chosen: Option<usize>,
    pulse: Option<(usize, Instant)>,
    cancelled: bool,
}
impl State {
    pub fn update(&mut self, m: &Menu, f: &mut Frame, now: Instant) -> Option<usize> {
        if m.mode == 0 {
            return None;
        }
        let on = if m.mode == 1 {
            f.buttons & (1 << m.gate) != 0
        } else {
            f.touch[0].is_some()
        };
        if on {
            self.pulse = None;
            if m.mode == 1 {
                f.buttons &= !(1 << m.gate);
                if matches!(m.gate, 6 | 7) {
                    f.trigger[m.gate - 6] = 0;
                }
                let [x, y] = [f.axis[2] as f32 - 127.5, f.axis[3] as f32 - 127.5];
                self.recenter = true;
                f.axis[2..].fill(128);
                self.chosen = (x.hypot(y) > 55.).then(|| {
                    ((x.atan2(-y) / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8)
                        as usize
                });
            } else if let Some((x, y)) = f.touch[0] {
                self.cancelled |= f.touch[1].is_some();
                let i = (x.min(1919) as usize / 640) + 3 * (y.min(941) as usize / 314);
                self.chosen = if i == 4 || self.cancelled {
                    None
                } else {
                    Some(i - usize::from(i > 4))
                };
            }
        } else if self.open {
            if let Some(k) = self.chosen.take() {
                self.pulse = Some((m.keys[k], now + Duration::from_millis(90)));
            }
            self.cancelled = false;
        }
        if self.recenter && !on {
            self.recenter = f.axis[2..].iter().any(|v| v.abs_diff(128) > 35);
            f.axis[2..].fill(128);
        }
        if m.mode == 2 {
            f.touch = [None; 2];
        }
        self.open = on;
        self.pulse.filter(|(_, end)| now < *end).map(|(k, _)| k)
    }
}
impl Menu {
    pub fn valid(&self) -> bool {
        self.mode <= 2
            && self.gate < 14
            && self.keys.iter().all(|&k| k < DEST.len())
            && self.labels.iter().all(|l| l.chars().count() <= 16)
    }
    fn draw(&self, ui: &mut Ui, chosen: Option<usize>) {
        let (r, _) = ui.allocate_exact_size(vec2(340., 264.), Sense::hover());
        let paint = ui.painter();
        let c = r.center();
        paint.text(
            c,
            Align2::CENTER_CENTER,
            "Cancel",
            FontId::proportional(13.),
            ui.visuals().text_color(),
        );
        for i in 0..8 {
            let a = std::f32::consts::FRAC_PI_4 * i as f32;
            let j = i + usize::from(i >= 4);
            let point = if self.mode == 1 {
                c + vec2(118. * a.sin(), 108. * -a.cos())
            } else {
                c + vec2((j % 3) as f32 - 1., (j / 3) as f32 - 1.) * 108.
            };
            let active = chosen == Some(i);
            paint.rect_filled(
                Rect::from_center_size(point, vec2(93., 34.)),
                7.,
                if active {
                    Color32::from_rgb(23, 132, 105)
                } else {
                    Color32::from_rgb(46, 57, 78)
                },
            );
            let label = if self.labels[i].is_empty() {
                DEST[self.keys[i]]
            } else {
                &self.labels[i]
            };
            paint.text(
                point,
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(if label.chars().count() > 10 { 10. } else { 13. }),
                Color32::WHITE,
            );
        }
    }
    pub fn edit(&mut self, ui: &mut Ui, state: &State) {
        ui.collapsing("Quick menu",|ui|{
 ui.horizontal_wrapped(|ui|{for(i,x)in ["Off","Right stick wheel","Touchpad grid"].iter().enumerate(){ui.selectable_value(&mut self.mode,i,*x);}});
 if self.mode==0{return;}
 if self.mode==1{ui.label("Hold this button, aim and release the button. Center the stick first to cancel. Use a dedicated button.");crate::layers::choice(ui,&mut self.gate,&SRC[..14]);}
 else{ui.label("Lift to select. Center or two fingers cancel. Replaces mapped touch gestures. Avoid absolute pointer mode and touch passthrough.");}
 ui.checkbox(&mut self.overlay,"Show floating menu while primary output runs");
 self.draw(ui,state.chosen);
 for i in 0..8{ui.push_id(i,|ui|{ui.horizontal_wrapped(|ui|{ui.label(if self.mode==1{["N","NE","E","SE","S","SW","W","NW"][i].to_owned()}else{format!("Cell {}",i+1+usize::from(i>=4))});ui.add(TextEdit::singleline(&mut self.labels[i]).char_limit(16).desired_width(112.));crate::layers::choice(ui,&mut self.keys[i],&DEST);});});}
 });
    }
    pub fn show(&self, ctx: &Context, s: &State) {
        if self.mode == 0 || !self.overlay || !s.open {
            return;
        }
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("quick-menu"),
            ViewportBuilder::default()
                .with_title("DS4Linux Quick menu")
                .with_inner_size([358., 282.])
                .with_always_on_top()
                .with_active(false)
                .with_mouse_passthrough(true)
                .with_decorations(false)
                .with_resizable(false),
            |ctx, class| {
                if class != ViewportClass::Embedded {
                    CentralPanel::default().show(ctx, |ui| self.draw(ui, s.chosen));
                }
            },
        );
    }
}
#[test]
fn release_and_cancel() {
    let mut m = Menu {
        mode: 1,
        ..Default::default()
    };
    m.keys[2] = 3;
    let mut s = State::default();
    let t = Instant::now();
    let mut f = Frame {
        buttons: 16,
        axis: [128, 128, 255, 128],
        ..Default::default()
    };
    assert_eq!(s.update(&m, &mut f, t), None);
    assert_eq!(f.buttons, 0);
    assert_eq!(s.update(&m, &mut f, t), Some(3));
    assert_eq!(s.update(&m, &mut f, t + Duration::from_millis(91)), None);
    f.buttons = 16;
    s.update(&m, &mut f, t);
    assert_eq!(s.update(&m, &mut f, t), None);
    m.mode = 2;
    f.touch = [Some((1919, 0)), Some((0, 1))];
    s.update(&m, &mut f, t);
    assert_eq!(s.update(&m, &mut f, t), None);
    f.touch[0] = Some((1919, 0));
    s.update(&m, &mut f, t);
    assert_eq!(s.update(&m, &mut f, t), Some(3));
}
