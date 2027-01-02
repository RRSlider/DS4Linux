use crate::{
    bridge::{Profile, DEST, SRC},
    pad::Frame,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Layout {
    layers: Vec<Layer>,
    dual: Vec<Dual>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Layer {
    name: String,
    button: usize,
    toggle: bool,
    map: [usize; 18],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Dual {
    button: usize,
    tap: usize,
    hold: usize,
    ms: u16,
}
impl Layout {
    pub fn consumes_trigger(&self, k: usize) -> bool {
        self.dual.iter().any(|d| d.button == k) || self.layers.iter().any(|l| l.button == k)
    }
    pub fn valid(&self) -> bool {
        self.layers.len() <= 8
            && self.dual.len() <= 14
            && self
                .layers
                .iter()
                .all(|l| l.button < 14 && l.map.iter().all(|&k| k <= DEST.len()))
            && self.dual.iter().enumerate().all(|(i, d)| {
                d.button < 14
                    && d.tap < DEST.len()
                    && d.hold < DEST.len()
                    && (100..=2000).contains(&d.ms)
                    && !self.dual[..i].iter().any(|p| p.button == d.button)
            })
    }
}
#[derive(Default)]
pub struct State {
    active: [bool; 8],
    since: [Option<Instant>; 14],
    until: [Option<Instant>; 14],
}
impl State {
    pub fn map(&mut self, p: &Profile, input: Frame, old: u32, now: Instant) -> [usize; 18] {
        let mut map = p.tuning.bindings(p, input);
        for (i, l) in p.layout.layers.iter().enumerate() {
            let mask = 1 << l.button;
            let on = input.buttons & mask != 0;
            if !l.toggle {
                self.active[i] = on
            } else if on && old & mask == 0 {
                self.active[i] = !self.active[i]
            }
            map[l.button] = 17;
            if self.active[i] {
                for (k, &dst) in l.map.iter().enumerate() {
                    if dst < DEST.len() {
                        map[k] = dst
                    }
                }
            }
        }
        for d in &p.layout.dual {
            let k = d.button;
            map[k] = 17;
            if input.buttons & (1 << k) != 0 {
                self.since[k].get_or_insert(now);
                self.until[k] = None;
            } else if let Some(t) = self.since[k].take() {
                if now.duration_since(t) < Duration::from_millis(d.ms.into()) {
                    self.until[k] = Some(now + Duration::from_millis(70))
                }
            }
        }
        map
    }
    pub fn emit(&self, p: &Profile, now: Instant, mut press: impl FnMut(usize)) {
        for d in &p.layout.dual {
            let k = d.button;
            if self.since[k]
                .is_some_and(|t| now.duration_since(t) >= Duration::from_millis(d.ms.into()))
            {
                press(d.hold)
            } else if self.until[k].is_some_and(|t| t > now) {
                press(d.tap)
            }
        }
    }
}
pub fn choice(ui: &mut Ui, key: &mut usize, items: &[&str]) {
    ComboBox::from_id_salt(ui.next_auto_id())
        .selected_text(items.get(*key).copied().unwrap_or("Inherit"))
        .show_ui(ui, |ui| {
            for (i, name) in items.iter().enumerate() {
                ui.selectable_value(key, i, *name);
            }
        });
}
pub fn editor(ui: &mut Ui, p: &mut Profile, state: &State) {
    let l = &mut p.layout;
    ui.collapsing("Named layers",|ui|{
 ui.label("A modifier replaces its normal button. Later layers win. Tap and hold overrides layers. Avoid reusing macro triggers.");
 let mut remove=None;
 for(i,x) in l.layers.iter_mut().enumerate(){ui.push_id(("named",i),|ui|{
 ui.horizontal_wrapped(|ui|{ui.text_edit_singleline(&mut x.name);choice(ui,&mut x.button,&SRC[..14]);ui.checkbox(&mut x.toggle,"Toggle");if state.active[i]{ui.strong("Active");}
if ui.button("Remove").clicked(){remove=Some(i)}});
 ui.collapsing("Overrides",|ui|{for(j,k)in x.map.iter_mut().enumerate(){ui.horizontal(|ui|{ui.label(SRC[j]);choice(ui,k,&DEST);if ui.small_button("Inherit").clicked(){*k=DEST.len()}});}});
 });}
 if let Some(i)=remove{l.layers.remove(i);}
 if l.layers.len()<8&&ui.button("Add layer").clicked(){l.layers.push(Layer{name:format!("Layer {}",l.layers.len()+1),button:4,toggle:false,map:[DEST.len();18]})}
 });
    ui.collapsing("Tap and hold",|ui|{
 ui.label("Release early for a 70 ms tap. Hold past the threshold for a continuous action. Each source can appear once.");
 let mut remove=None;
 for(i,d)in l.dual.iter_mut().enumerate(){ui.push_id(("dual",i),|ui|{ui.horizontal_wrapped(|ui|{
 choice(ui,&mut d.button,&SRC[..14]);ui.label("Tap");choice(ui,&mut d.tap,&DEST);ui.label("Hold");choice(ui,&mut d.hold,&DEST);ui.add(DragValue::new(&mut d.ms).range(100..=2000).suffix(" ms"));if ui.button("Remove").clicked(){remove=Some(i)}
 });});}
 if let Some(i)=remove{l.dual.remove(i);}
 if let Some(button)=(0..14).find(|i|!l.dual.iter().any(|d|d.button==*i)){if ui.button("Add tap and hold").clicked(){l.dual.push(Dual{button,tap:p.map[button],hold:17,ms:350})}}
 if !l.valid(){ui.label("Resolve duplicate sources before saving.");}
 });
}
#[test]
fn layered_timing() {
    let mut p = Profile::default();
    let mut map = [DEST.len(); 18];
    map[1] = 3;
    p.layout.layers.push(Layer {
        name: "car".into(),
        button: 4,
        toggle: true,
        map,
    });
    p.layout.dual.push(Dual {
        button: 0,
        tap: 0,
        hold: 1,
        ms: 300,
    });
    let t = Instant::now();
    let mut e = crate::actions::Engine::default();
    let mut frame = |buttons, ms| {
        e.process(
            &p,
            Frame {
                buttons,
                axis: [128; 4],
                ..Default::default()
            },
            t + Duration::from_millis(ms),
        )
    };
    frame(0, 0);
    frame(16, 10);
    assert_eq!(frame(2, 30)[3], 1);
    frame(1, 50);
    assert_eq!(frame(0, 80)[0], 1);
    assert_eq!(frame(0, 180)[0], 0);
    frame(1, 200);
    assert_eq!(frame(1, 501)[1], 1);
    assert_eq!(frame(0, 502)[0], 0);
    frame(16, 520);
    assert_eq!(frame(2, 540)[3], 0);
}
