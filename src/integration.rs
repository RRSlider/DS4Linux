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
    pub fn panel(&mut self, ui: &mut Ui, bank: &Bank, notice: &mut String) {
        ui.separator();
        ui.strong("Additional controllers");
        if self.slots.is_empty() {
            ui.label("Connect another controller for slots 2–4.");
        }
        self.slots.sort_by_key(|s| s.number);
        if self.slots.len() > 1 && self.active() == 0 {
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
            s.chosen = s.chosen.min(bank.list.len() - 1);
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}    {}", i + 2, s.label));
                if s.resume.is_some() {
                    if s.worker.is_none() {
                        ui.label("Reconnecting");
                    }
                    ui.label(&s.active);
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
                        .selected_text(&bank.list[s.chosen].name)
                        .show_ui(ui, |ui| {
                            for (j, p) in bank.list.iter().enumerate() {
                                ui.selectable_value(&mut s.chosen, j, &p.name);
                            }
                        });
                    if ui
                        .add_enabled(bank.conflict().is_none(), Button::new("Start slot"))
                        .clicked()
                    {
                        let p = bank.list[s.chosen].clone();
                        let snapshot = if s.auto {
                            Bank {
                                index: s.chosen,
                                list: bank.list.clone(),
                            }
                        } else {
                            let mut fixed = p.clone();
                            fixed.actions.game.clear();
                            Bank {
                                index: 0,
                                list: vec![fixed],
                            }
                        };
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
