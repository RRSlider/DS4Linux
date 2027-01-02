use crate::{
    bridge::{Bank, Bridge},
    pad::{model, Device},
};
use eframe::egui::*;
#[cfg(windows)]
use std::time::{Duration, Instant};
#[cfg(not(windows))]
use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
    time::{Duration, Instant},
};
#[cfg(not(windows))]
pub struct Tray(
    pub Context,
    pub std::sync::mpsc::Sender<()>,
    pub std::sync::mpsc::Sender<()>,
);
#[cfg(not(windows))]
impl Tray {
    fn show(&self) {
        for cmd in [
            ViewportCommand::Visible(true),
            ViewportCommand::Minimized(false),
            ViewportCommand::Focus,
        ] {
            self.0.send_viewport_cmd(cmd)
        }
        self.0.request_repaint()
    }
}
#[cfg(not(windows))]
impl ksni::Tray for Tray {
    fn title(&self) -> String {
        "DS4Linux".into()
    }
    fn id(&self) -> String {
        "ds4linux".into()
    }
    fn icon_name(&self) -> String {
        "input-gaming".into()
    }
    fn activate(&mut self, _: i32, _: i32) {
        self.show()
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: "Show DS4Linux".into(),
                activate: Box::new(|t: &mut Self| t.show()),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Stop all outputs".into(),
                activate: Box::new(|t: &mut Self| {
                    let _ = t.1.send(());
                    t.show();
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Next active profile".into(),
                activate: Box::new(|t: &mut Self| {
                    let _ = t.2.send(());
                    t.0.request_repaint();
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|t: &mut Self| {
                    t.show();
                    t.0.send_viewport_cmd(ViewportCommand::Close)
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}
#[cfg(not(windows))]
pub fn startup(on: bool) -> io::Result<String> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or(io::Error::other("Missing config path"))?;
    set_launch(config.join("autostart/ds4linux.desktop"), on)
}
#[cfg(not(windows))]
fn set_launch(path: PathBuf, on: bool) -> io::Result<String> {
    let exe = std::env::current_exe()?.display().to_string();
    if exe.contains(['"', '%', '\n', '\\', '`', '$']) {
        return Err(io::Error::other("Unsupported executable path"));
    }
    let data=format!("[Desktop Entry]\nType=Application\nName=DS4Linux\nIcon=input-gaming\nExec=\"{exe}\"\nTerminal=false\n");
    if path.exists() && fs::read_to_string(&path)? != data {
        return Err(io::Error::other("A different login entry already exists"));
    }
    if on {
        if !path.exists() {
            fs::create_dir_all(path.parent().unwrap())?;
            fs::File::create_new(path)?.write_all(data.as_bytes())?
        }
        Ok("Login launch enabled".into())
    } else {
        if path.exists() {
            fs::remove_file(path)?
        }
        Ok("Login launch disabled".into())
    }
}
#[derive(Default)]
struct Slot {
    number: usize,
    id: String,
    label: String,
    chosen: usize,
    trace: crate::scope::Scope,
    key: String,
    auto: bool,
    resume: Option<Bank>,
    worker: Option<Bridge>,
    error: String,
    active: String,
}
#[derive(Default)]
pub struct Slots {
    slots: Vec<Slot>,
    scan: Option<Instant>,
}
impl Slots {
    pub fn active(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| s.resume.is_some() || s.worker.is_some())
            .count()
    }
    pub fn stop_all(&mut self) {
        for s in &mut self.slots {
            s.resume = None;
            s.worker = None;
        }
    }
    pub fn claimed(&self, id: &str) -> bool {
        self.slots.iter().any(|s| s.id == id && s.resume.is_some())
    }
    pub fn stop_requested(&self) -> bool {
        let mut halt = false;
        for slot in &self.slots {
            if let Some(w) = &slot.worker {
                for action in w.events.try_iter() {
                    halt |= action == 5;
                }
            }
        }
        halt
    }
    pub fn tick(&mut self, main: Option<&Device>) {
        if self
            .scan
            .is_some_and(|s| s.elapsed() < Duration::from_secs(1))
        {
            return;
        }
        self.scan = Some(Instant::now());
        for s in &mut self.slots {
            if let (Some(b), Some(rx)) = (
                &s.resume,
                s.worker.as_ref().and_then(|w| w.switched.as_ref()),
            ) {
                if let Some(i) = rx.try_iter().last() {
                    s.active = b.list[i].name.clone()
                }
            }
            if s.worker.as_ref().is_some_and(Bridge::finished) {
                s.error = s
                    .worker
                    .take()
                    .unwrap()
                    .end()
                    .err()
                    .map(|e| e.to_string())
                    .unwrap_or_default();
            }
        }
        for s in &mut self.slots {
            let i = s.number;
            if s.worker.is_none() {
                if let Some(p) = s.resume.clone() {
                    if let Ok(d) = Device::select(Some(&s.id)) {
                        match Bridge::configured_slot(&d, &p, i + 1) {
                            Ok(w) => {
                                s.worker = Some(w);
                                s.error.clear()
                            }
                            Err(e) => {
                                s.error = e.to_string();
                                s.resume = None
                            }
                        }
                    }
                }
            }
        }
        self.slots.retain(|s| {
            s.resume.is_some() || !s.error.is_empty() || Device::select(Some(&s.id)).is_ok()
        });
        self.slots
            .retain(|s| main.is_none_or(|d| d.identity != s.id));
        while self.slots.len() < 3 {
            let Ok(d) = Device::matching(|id| {
                main.is_none_or(|m| m.identity != id) && !self.slots.iter().any(|s| s.id == id)
            }) else {
                break;
            };
            let number = (0..3)
                .find(|&i| self.slots.iter().all(|s| s.number != i))
                .unwrap();
            self.slots.push(Slot {
                number,
                label: format!(
                    "{}  {}",
                    model(d.pid).unwrap_or("Gamepad"),
                    d.node.display()
                ),
                id: d.identity,
                ..Default::default()
            })
        }
    }
    pub fn order(&self) -> [Option<String>; 3] {
        std::array::from_fn(|i| {
            self.slots
                .iter()
                .find(|s| s.number == i)
                .map(|s| s.id.clone())
        })
    }
    pub fn traces(&mut self, ui: &mut Ui) {
        for s in &mut self.slots {
            let Some(w) = &s.worker else { continue };
            ui.push_id(("trace", s.number), |ui| {
                ui.collapsing(format!("Player {} • {}", s.number + 2, s.active), |ui| {
                    let mut live = w.stats.lock().unwrap();
                    let mut active = live.trace.is_some();
                    if ui
                        .checkbox(&mut active, "Record this slot while PadScope is open")
                        .changed()
                    {
                        live.trace =
                            active.then(|| std::collections::VecDeque::with_capacity(2048));
                        live.lost = 0;
                    }
                    let lost = live.lost;
                    drop(live);
                    ui.label(format!("Queue drops {lost}"));
                    let mode = s
                        .resume
                        .as_ref()
                        .and_then(|b| b.list.iter().find(|p| p.name == s.active))
                        .map_or(0, |p| p.output_mode);
                    s.trace.panel(ui, Some(w), mode);
                });
            });
        }
    }
    pub fn drain(&mut self, on: bool) {
        for slot in &mut self.slots {
            if let Some(w) = &slot.worker {
                let Ok(mut live) = w.stats.try_lock() else {
                    continue;
                };
                if !on {
                    live.trace = None;
                    continue;
                }
                if let Some(q) = &mut live.trace {
                    let batch = q.drain(..).collect::<Vec<_>>();
                    drop(live);
                    for (t, f, v) in batch {
                        slot.trace.at(f, v, t);
                    }
                }
            }
        }
    }
    pub fn panel(&mut self, ui: &mut Ui, bank: &Bank, notice: &mut String, streaming: bool) {
        ui.separator();
        ui.strong("Additional controllers");
        if self.slots.is_empty() {
            ui.label("Connect another controller for slots 2–4.");
        }
        self.slots.sort_by_key(|s| s.number);
        if streaming {
            ui.label("Stop DSU to change player order.");
        }
        if !streaming && self.slots.len() > 1 && self.active() == 0 {
            ui.label(
                "Order for this session. Start slots in order for games that use connection order.",
            );
            for i in 1..self.slots.len() {
                if ui
                    .small_button(format!(
                        "Swap slots {} and {}",
                        self.slots[i - 1].number + 2,
                        self.slots[i].number + 2
                    ))
                    .clicked()
                {
                    let (left, right) = self.slots.split_at_mut(i);
                    std::mem::swap(&mut left[i - 1].number, &mut right[0].number);
                }
            }
        }
        ui.label("Secondary shortcuts support gyro toggle and Stop all. Battery, profile and pulse shortcuts use player 1 only.");
        for s in &mut self.slots {
            let i = s.number;
            let present = s.resolve(bank);
            if !present {
                ui.label("Profile removed or ambiguous. Choose a profile again.");
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}    {}", i + 2, s.label));
                if s.resume.is_some() {
                    if s.worker.is_none() {
                        ui.label("Reconnecting");
                    }
                    ui.label(&s.active);
                    if let Some(w) = &s.worker {
                        let live = w.stats.lock().unwrap();
                        ui.label(format!(
                            "{} reports • {:.2} ms gap",
                            live.n,
                            live.gap as f64 / 1000.
                        ));
                        #[cfg(windows)]
                        if let Some(e) = &live.error {
                            ui.label(e);
                        }
                    }
                    if present {
                        let current = s.resume.as_ref().unwrap();
                        let changed = if s.auto {
                            current.index != s.chosen || current.list != bank.list
                        } else {
                            current != &s.snapshot(bank)
                        };
                        if changed {
                            let latest = if s.auto { None } else { Some(s.snapshot(bank)) };
                            ui.label("Profile changes pending");
                            if !s.auto
                                && ui
                                    .add_enabled(
                                        bank.conflict().is_none(),
                                        Button::new("Apply changes"),
                                    )
                                    .clicked()
                                && s.worker.as_ref().is_some_and(|w| {
                                    w.changes
                                        .send(latest.as_ref().unwrap().list[0].clone())
                                        .is_ok()
                                })
                            {
                                let latest = latest.unwrap();
                                s.active = latest.list[0].name.clone();
                                s.resume = Some(latest);
                            }
                            if s.auto {
                                ui.label("Restart slot to reload game rules.");
                            }
                        }
                    }
                    #[cfg(not(windows))]
                    if let Some(w) = &s.worker {
                        let mut state = w.stats.lock().unwrap();
                        if state.waveform {
                            ui.label("USB haptics");
                            if ui.button("Test 300 ms").clicked() {
                                state.test_wave = Some([45, 45]);
                            }
                        } else if let Some(e) = &state.audio_error {
                            ui.label(e);
                        }
                        if let Some(e) = &state.error {
                            ui.label(e);
                        }
                    }
                    if let Some(t) = s.worker.as_ref().and_then(|w| w.stats.lock().ok()?.waiting) {
                        ui.label(format!("Reserved • disconnected {t}s"));
                    }
                    if ui.button("Stop slot").clicked() {
                        s.worker = None;
                        s.resume = None
                    }
                } else {
                    ui.checkbox(&mut s.auto, "Follow game rules");
                    ComboBox::from_id_salt(("slot", i))
                        .selected_text(if present {
                            bank.list[s.chosen].name.as_str()
                        } else {
                            "Choose…"
                        })
                        .show_ui(ui, |ui| {
                            for (j, p) in bank.list.iter().enumerate() {
                                if ui.selectable_value(&mut s.chosen, j, &p.name).clicked() {
                                    s.key = p.link_key();
                                }
                            }
                        });
                    if ui
                        .add_enabled(
                            present && bank.conflict().is_none(),
                            Button::new("Start slot"),
                        )
                        .clicked()
                    {
                        let p = bank.list[s.chosen].clone();
                        let snapshot = s.snapshot(bank);
                        match Device::select(Some(&s.id))
                            .and_then(|d| Bridge::configured_slot(&d, &snapshot, i + 1))
                        {
                            Ok(w) => {
                                s.worker = Some(w);
                                s.error.clear();
                                s.resume = Some(snapshot);
                                s.active = p.name
                            }
                            Err(e) => *notice = e.to_string(),
                        }
                    }
                    if !s.error.is_empty() {
                        ui.label(&s.error);
                        if ui.button("Dismiss").clicked() {
                            s.error.clear()
                        }
                    }
                }
            });
        }
        if self.slots.iter().any(|s| s.resume.is_some())
            && ui.button("Stop all additional slots").clicked()
        {
            for s in &mut self.slots {
                s.worker = None;
                s.resume = None
            }
        }
    }
}
#[test]
#[cfg(not(windows))]
fn login_entry() {
    let p = std::env::temp_dir().join(format!("ds4linux-{}.desktop", std::process::id()));
    set_launch(p.clone(), true).unwrap();
    assert!(fs::read_to_string(&p).unwrap().contains("Exec="));
    set_launch(p.clone(), false).unwrap();
    assert!(!p.exists());
}

impl Slot {
    fn resolve(&mut self, b: &Bank) -> bool {
        if self.key.is_empty() {
            self.key = b.list[0].link_key();
        }
        let mut found = b
            .list
            .iter()
            .enumerate()
            .filter(|(_, p)| p.link_key() == self.key);
        if let Some((i, _)) = found.next() {
            self.chosen = i;
            found.next().is_none()
        } else {
            false
        }
    }
    fn snapshot(&self, b: &Bank) -> Bank {
        if self.auto {
            return Bank {
                index: self.chosen,
                list: b.list.clone(),
            };
        }
        let mut p = b.list[self.chosen].clone();
        p.actions.game.clear();
        Bank {
            index: 0,
            list: vec![p],
        }
    }
}
#[test]
fn stable_slots() {
    let mut b = Bank {
        index: 0,
        list: vec![Default::default(), Default::default()],
    };
    b.list[0].uid = "one".into();
    b.list[1].uid = "two".into();
    let mut s = Slot::default();
    assert!(s.resolve(&b));
    b.list.swap(0, 1);
    assert!(s.resolve(&b));
    assert_eq!(s.chosen, 1);
    b.list.pop();
    assert!(!s.resolve(&b));
    let slots = Slots {
        slots: vec![
            Slot {
                number: 2,
                id: "b".into(),
                ..Default::default()
            },
            Slot {
                number: 0,
                id: "a".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    assert_eq!(slots.order(), [Some("a".into()), None, Some("b".into())]);
}
