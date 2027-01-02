use crate::{bridge::*, card, mint, muted, pad::Device};
use eframe::egui::*;
#[path = "desktop.rs"]
mod desktop;
#[path = "editor.rs"]
mod editor;
pub struct Controls {
    next_profile: Option<std::sync::mpsc::Receiver<()>>,
    emergency: Option<std::sync::mpsc::Receiver<()>>,
    last_input: std::time::Instant,
    attached: Option<String>,
    scope: crate::scope::Scope,
    #[cfg(not(windows))]
    updates: crate::release::Updates,
    dsu_all: bool,
    port: u16,
    dsu: Option<crate::dsu::Stream>,
    #[cfg(not(windows))]
    games: Vec<(String, String)>,
    #[cfg(not(windows))]
    helper: Option<crate::games::Helper>,
    #[cfg(not(windows))]
    tray: Option<ksni::blocking::Handle<crate::integration::Tray>>,
    more: crate::integration::Slots,

    recording: Option<crate::actions::Recorder>,
    prefs: editor::Preferences,
    last_prefs: editor::Preferences,
    last_dark: Option<bool>,
    pick: Option<usize>,
    delete: Option<usize>,
    #[cfg(not(windows))]
    joysticks: Vec<(String, String, bool)>,
    nav_previous: u32,
    measured: f32,
    latest: crate::pad::Frame,
    filter: String,
    pending_pack: Vec<Profile>,
    import_notes: String,
    steam_status: String,
    snapshot: Option<editor::Backup>,
    devices: bool,
    calibrating: bool,
    filename: String,
    closing: bool,
    allow_close: bool,
    pub page: usize,
    pub readings: bool,
    preview_enabled: bool,
    log: std::collections::VecDeque<String>,
    epoch: std::time::Instant,
    state: String,
    error: String,
    last_notice: String,
    preview: crate::actions::Engine,
    preview_profile: Option<Profile>,
    values: [i32; 19],
    active: Option<usize>,
    restore_at: Option<(std::time::Instant, usize)>,
    pub resume: Option<String>,
    axes: std::collections::VecDeque<[u8; 4]>,
    samples: std::collections::VecDeque<[i16; 3]>,
    pub tab: usize,
    bank: Bank,
    saved: Bank,
    blocked: bool,
    notice: String,
    worker: Option<Bridge>,
    #[cfg(not(windows))]
    fx: Option<evdev::FFEffect>,
    #[cfg(windows)]
    fx: Option<WindowsPulse>,
    light: Option<Light>,
}
impl Default for Controls {
    fn default() -> Self {
        let mut blocked = false;
        let mut notice = String::new();
        let bank = Bank::path()
            .and_then(|p| Bank::load(&p))
            .unwrap_or_else(|e| {
                if e.kind() != std::io::ErrorKind::NotFound {
                    blocked = true;
                    notice =
                        format!("Cannot load profiles. Saving disabled to protect your file. {e}")
                }
                Bank {
                    index: 0,
                    list: {
                        #[cfg(not(windows))]
                        {
                            vec![Profile::default()]
                        }
                        #[cfg(windows)]
                        {
                            vec![
                                Profile::desktop(),
                                Profile {
                                    name: "Xbox 360".into(),
                                    output_mode: 0,
                                    ..Default::default()
                                },
                                Profile {
                                    name: "Native".into(),
                                    output_mode: 3,
                                    ..Default::default()
                                },
                            ]
                        }
                    },
                }
            });
        let prefs = editor::Preferences::load();
        Self {
            #[cfg(not(windows))]
            tray: None,
            next_profile: None,
            emergency: None,
            last_input: std::time::Instant::now(),
            attached: None,
            scope: Default::default(),
            #[cfg(not(windows))]
            updates: Default::default(),
            more: Default::default(),
            #[cfg(not(windows))]
            games: vec![],
            #[cfg(not(windows))]
            helper: None,
            dsu_all: false,
            port: 26760,
            dsu: None,
            closing: false,
            recording: None,
            last_prefs: prefs.clone(),
            last_dark: None,
            pick: None,
            delete: None,
            #[cfg(not(windows))]
            joysticks: vec![],
            nav_previous: 0,
            measured: 90.,
            latest: crate::pad::Frame {
                axis: [128; 4],
                ..Default::default()
            },
            filter: String::new(),
            pending_pack: vec![],
            import_notes: String::new(),
            steam_status: String::new(),
            snapshot: None,
            devices: false,
            calibrating: false,
            filename: String::new(),
            allow_close: false,
            tab: 1,
            page: 0,
            readings: prefs.readings,
            preview_enabled: prefs.preview,
            prefs,
            log: Default::default(),
            epoch: std::time::Instant::now(),
            state: String::new(),
            error: String::new(),
            last_notice: String::new(),
            preview: Default::default(),
            preview_profile: None,
            values: [0; 19],
            active: None,
            restore_at: None,
            resume: None,
            axes: Default::default(),
            samples: Default::default(),
            saved: bank.clone(),
            bank,
            blocked,
            notice,
            worker: None,
            fx: None,
            light: None,
        }
    }
}
impl Controls {
    #[cfg(not(windows))]
    pub fn install_tray(&mut self, ctx: &Context) {
        use ksni::blocking::TrayMethods;
        let (tx, rx) = std::sync::mpsc::channel();
        self.emergency = Some(rx);
        let (next, rx) = std::sync::mpsc::channel();
        self.next_profile = Some(rx);
        match crate::integration::Tray(ctx.clone(), tx, next).spawn() {
            Ok(h) => {
                self.tray = Some(h);
                if self.prefs.minimized {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                }
            }
            Err(e) => self.notice = format!("Tray unavailable: {e}"),
        }
    }
    pub fn available(&self, id: &str) -> bool {
        self.resume.as_ref().is_none_or(|s| s == id) && !self.more.claimed(id)
    }

    pub fn motion(&mut self, f: crate::pad::Frame) {
        if f.buttons != 0
            || f.trigger.iter().any(|n| *n > 8)
            || f.offset(0) > 15.
            || f.offset(1) > 15.
            || f.touch[0].is_some()
            || f.motion[..3].iter().any(|v| v.unsigned_abs() > 150)
        {
            self.last_input = std::time::Instant::now();
        }
        self.latest = f;
        let p = &self.bank.list[self.current()];
        if let Some(r) = self.recording.as_mut() {
            if !r.keyboard {
                r.feed(p, f, std::time::Instant::now())
            }
        }
        if self.preview_profile.as_ref() != Some(p) {
            self.preview_profile = Some(p.clone());
            self.preview = Default::default();
        }
        if let Some(g) = self
            .worker
            .as_ref()
            .and_then(|w| w.stats.try_lock().ok()?.gyro)
        {
            self.preview.gyro_override = g ^ p.actions.gyro;
        }
        self.values = self.preview.process(p, f, std::time::Instant::now());
        self.scope.push(f, self.values);
        self.axes.push_back(f.axis);
        if self.axes.len() > 180 {
            self.axes.pop_front();
        }
        if f.basic {
            self.samples.clear();
            return;
        }
        self.samples
            .push_back([f.motion[1], f.motion[0], f.motion[2]]);
        if self.samples.len() > 180 {
            self.samples.pop_front();
        }
    }
    fn center(&self) -> Option<[i8; 4]> {
        if self.axes.len() < 180 {
            return None;
        }
        let avg = std::array::from_fn(|i| {
            (self.axes.iter().map(|v| v[i] as f32).sum::<f32>() / 180. - 127.5).round() as i8
        });
        self.axes
            .iter()
            .all(|a| {
                (0..4).all(|i| {
                    avg[i].unsigned_abs() <= 24 && (a[i] as i16 - 128 - avg[i] as i16).abs() <= 6
                })
            })
            .then_some(avg)
    }
    fn bias(&self) -> Option<[i16; 3]> {
        if self.samples.len() < 180 {
            return None;
        }
        let avg = std::array::from_fn(|i| {
            (self.samples.iter().map(|s| s[i] as i32).sum::<i32>() / 180) as i16
        });
        if avg.iter().any(|v| v.unsigned_abs() > 100) {
            return None;
        }
        self.samples
            .iter()
            .all(|s| {
                s[0].abs_diff(avg[0]) < 40
                    && s[1].abs_diff(avg[1]) < 40
                    && s[2].abs_diff(avg[2]) < 40
            })
            .then_some(avg)
    }
    fn current(&self) -> usize {
        if self.worker.is_some() {
            self.active.unwrap_or(self.bank.index)
        } else {
            self.bank.index
        }
    }

    pub fn corrected(&self, f: crate::pad::Frame, i: usize) -> Vec2 {
        let [x, y] = self.bank.list[self.current()].corrected(f, i);
        vec2(x, y)
    }
    pub fn zone(&self, i: usize) -> f32 {
        self.bank.list[self.current()].zone[i] as f32
    }
    pub fn disconnect(&mut self) {
        self.nav_previous = 0;
        self.preview = Default::default();
        if !self.dsu_all {
            self.dsu = None;
        }
        self.restore_at = None;
        let p = &self.bank.list[self.current()];
        if !p.persistent || p.output_mode > 1 || p.join {
            self.worker = None;
            self.active = None;
        }
        self.recording = None;
        self.attached = None;
        self.scope = Default::default();
        self.calibrating = false;
        self.axes.clear();
        self.latest = crate::pad::Frame {
            axis: [128; 4],
            ..Default::default()
        };
        self.samples.clear();
        self.preview_profile = None;
        self.values = [0; 19];
        self.light = None;
        self.fx = None;
    }
    pub fn tabs(&mut self, ui: &mut Ui, dev: Option<&Device>, status: &str, rate: f32) {
        if self.worker.as_ref().is_some_and(Bridge::finished) {
            self.resume = None;
            self.notice = self
                .worker
                .take()
                .unwrap()
                .end()
                .err()
                .map(|e| e.to_string())
                .unwrap_or_default();
        }
        if let Some(rx) = self.worker.as_ref().and_then(|w| w.switched.as_ref()) {
            for next in rx.try_iter() {
                self.restore_at = None;
                self.active = Some(next)
            }
        }
        let cycle = self
            .next_profile
            .as_ref()
            .is_some_and(|rx| rx.try_recv().is_ok());
        if cycle && self.worker.is_none() {
            self.notice = "Start primary output before cycling profiles".into();
        }
        if self.worker.is_none() {
            self.restore_at = None;
        }
        if let Some((end, idx)) = self.restore_at {
            if std::time::Instant::now() >= end {
                self.restore_at = None;
                if let (Some(w), Some(p)) = (&self.worker, self.bank.list.get(idx)) {
                    if w.changes.send(p.clone()).is_ok() {
                        self.active = Some(idx);
                        self.notice = format!("Returned to {}", p.name);
                    }
                }
            } else {
                ui.label(format!(
                    "Temporary profile • {} s remaining",
                    end.saturating_duration_since(std::time::Instant::now())
                        .as_secs()
                        + 1
                ));
            }
        }
        let mut halt = false;
        if let Some(w) = self.worker.as_ref() {
            for action in w.events.try_iter().take(16).chain(cycle.then_some(3)) {
                match action {
                    1 => self.notice = format!("Battery   {status}"),
                    2 => self.notice = "Gyro toggled for this session".into(),
                    5 => {
                        halt = true;
                        break;
                    }
                    8 => {
                        let i = self.current();
                        let a = &self.bank.list[i].actions;
                        if let Some(next) = self.bank.named_target(&a.temporary) {
                            if w.changes.send(self.bank.list[next].clone()).is_ok() {
                                self.restore_at = Some((
                                    std::time::Instant::now()
                                        + std::time::Duration::from_secs(
                                            a.seconds.clamp(1, 600).into(),
                                        ),
                                    self.restore_at.map_or(i, |r| r.1),
                                ));
                                self.active = Some(next);
                            }
                        } else {
                            self.notice =
                                "Timed profile needs a unique, existing profile name".into();
                        }
                    }
                    3 | 6 | 7 => {
                        self.restore_at = None;
                        let n = self.bank.list.len();
                        let next = match action {
                            6 => (self.current() + n - 1) % n,
                            7 => self.bank.index,
                            _ => (self.current() + 1) % n,
                        };
                        if dev.is_some() && w.changes.send(self.bank.list[next].clone()).is_ok() {
                            self.active = Some(next);
                            self.notice = "Profile changed until next automatic switch".into();
                        }
                    }
                    4 => {
                        #[cfg(not(windows))]
                        if w.preview_wave(self.bank.list[self.current()].gain) {
                            continue;
                        }
                        if let Some(d) = dev {
                            match pulse(d, self.bank.list[self.current()].gain) {
                                Ok(f) => self.fx = Some(f),
                                Err(e) => self.notice = e.to_string(),
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if halt {
            self.stop_outputs();
        }
        if !self.import_notes.is_empty() {
            Window::new("Profile inspection").default_width(470.).show(ui.ctx(),|ui|{
ui.label("Review imported values before starting. Check keyboard bindings and macros. Only balanced supported key sequences with waits are translated. Program launches are ignored.");
ScrollArea::vertical().max_height(330.).show(ui,|ui|{ui.label(&self.import_notes);});if ui.button("Close report").clicked(){self.import_notes.clear();}});
        }
        if self.recording.is_some() {
            ui.heading("Recording button combinations");
            if let Some(rec) = self.recording.as_mut().filter(|r| r.keyboard) {
                if !ui.input(|i| i.focused) {
                    self.recording = None;
                    self.notice = "Keyboard recording cancelled on focus loss".into();
                    return;
                }
                ui.label("Recording supported keys in this window only. Click Finish with the mouse. Leaving this window discards this recording.");
                ui.input(|state| rec.keyboard_frame(state));
            } else {
                ui.label("Recording mapped controller buttons. Analog travel becomes a digital press. Up to 128 steps.");
            }
            if ui.button("Finish recording").clicked() {
                let p = &mut self.bank.list[self.bank.index];
                if let Some(seq) = self.recording.take().unwrap().finish(p) {
                    p.actions.sequences.push(seq)
                } else {
                    self.notice = "No steps or free triggers".into()
                }
            }
            if ui.button("Cancel recording").clicked() {
                self.recording = None
            }
            return;
        }
        let was = self.page;
        self.pages(ui, dev, status, rate);
        if was != 1 {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                muted(),
                format!("Profile    {}", self.bank.list[self.current()].name),
            );
            if self.bank != self.saved {
                ui.colored_label(Color32::from_rgb(150, 78, 0), "Unsaved changes");
                if self.worker.is_none() && ui.button("Revert all").clicked() {
                    self.bank = self.saved.clone();
                    self.notice.clear();
                }
            }
        });
        ui.add_space(6.);
        if self.preview_enabled && dev.is_some() && matches!(self.tab, 1 | 3 | 4) {
            let mode = self.bank.list[self.current()].output_mode;
            let v = if matches!(mode, 2 | 3) {
                &[0; 19]
            } else {
                &self.values
            };
            let mut buttons: Vec<_> = (0..11).filter(|&i| v[i] != 0).map(|i| DEST[i]).collect();
            for (idx, value, k) in [(17, 1, 12), (17, -1, 14), (18, 1, 13), (18, -1, 11)] {
                if v[idx] == value {
                    buttons.push(DEST[k])
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(mint(), "Local preview");
                if mode == 3 {
                    ui.label("Native input • mapping bypassed");
                    return;
                }
                if mode == 2 {
                    ui.label("Keyboard and mouse only");
                }
                if !matches!(mode, 2 | 3) {
                    ui.monospace(format!(
                        "L {:4} {:4}   R {:4} {:4}   LT {:3}   RT {:3}",
                        v[11] * 100 / 32767,
                        v[12] * 100 / 32767,
                        v[13] * 100 / 32767,
                        v[14] * 100 / 32767,
                        v[15],
                        v[16]
                    ));
                }
                for i in 0..crate::aux::CODES.len() {
                    if self.preview.keys & (1 << i) != 0 {
                        buttons.push(DEST[18 + i])
                    }
                }
                ui.label(buttons.join(" + "));
            });
        }
        if self.tab == 0 {
            return;
        }
        let unlocked = self.worker.is_none();
        if !unlocked {
            ui.colored_label(muted(), "Press Stop to edit the active profile.");
        }
        if unlocked {
            self.manage(ui)
        }
        if self.tab == 1 {
            self.diagram(ui)
        }
        let selected = self.current();
        let center = self.center();
        let bias = self.bias();
        let bank = &mut self.bank;
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if !unlocked {
                ui.label(format!(
                    "Active    {}    /    Fallback    {}",
                    bank.list[selected].name, bank.list[bank.index].name
                ));
                return;
            }
            ui.add_enabled_ui(unlocked, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ComboBox::from_id_salt("profile")
                        .selected_text(&bank.list[bank.index].name)
                        .show_ui(ui, |ui| {
                            for (i, p) in bank.list.iter().enumerate() {
                                ui.selectable_value(&mut bank.index, i, &p.name);
                            }
                        });
                    ui.add(
                        TextEdit::singleline(&mut bank.list[bank.index].name)
                            .char_limit(25)
                            .desired_width(132.),
                    );
                    if ui.button("New").clicked() {
                        bank.index = bank.list.len();
                        bank.list.push(Profile {
                            name: format!("Profile {}", bank.index + 1),
                            ..Default::default()
                        });
                    }
                    if ui.button("Duplicate").clicked() {
                        let mut p = bank.list[bank.index].clone();
                        p.uid.clear();
                        p.actions.game.clear();
                        bank.index = bank.list.len();
                        p.name = format!("Profile {}", bank.index + 1);
                        bank.list.push(p);
                    }
                    if ui.button("Reset profile").clicked() {
                        let name = bank.list[bank.index].name.clone();
                        bank.list[bank.index] = Profile {
                            uid: bank.list[bank.index].uid.clone(),
                            name,
                            ..Default::default()
                        };
                    }
                    if ui
                        .add_enabled(!self.blocked, Button::new("Save all"))
                        .clicked()
                    {
                        self.notice = match Bank::path().and_then(|path| bank.save(&path)) {
                            Ok(()) => {
                                self.saved = bank.clone();
                                "Profiles saved".into()
                            }
                            Err(e) => e.to_string(),
                        }
                    }
                });
            });
        });
        ui.add_space(10.);
        let p = &mut bank.list[if unlocked { bank.index } else { selected }];
        if self.tab == 4 && unlocked {
            ui.horizontal_wrapped(|ui| {
                let room = p.actions.sequences.len() < 16;
                if ui
                    .add_enabled(
                        room && dev.is_some(),
                        Button::new("Record controller buttons"),
                    )
                    .clicked()
                {
                    self.recording = Some(Default::default());
                }
                if ui
                    .add_enabled(room, Button::new("Record keys in this window"))
                    .clicked()
                {
                    let mut rec = crate::actions::Recorder::default();
                    rec.keyboard = true;
                    self.recording = Some(rec);
                }
            });
        }
        if self.tab >= 3 {
            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.add_enabled_ui(unlocked, |ui| {
                    if self.tab==3{ui.collapsing("Calibrate turn distance",|ui|{
 ui.label("Flick exactly right in game and enter the observed angle. For gyro mouse, rotate the pad 90° horizontally and enter the in-game turn. Keep acceleration off.");
 ui.add(DragValue::new(&mut self.measured).range(1.0..=720.).suffix("° observed"));
 let scale=90./self.measured.max(1.);
 if ui.button("Adjust Flick Stick").clicked(){p.actions.motion.turn=(p.actions.motion.turn as f32*scale).round().clamp(100.,20000.) as u16;}
 if ui.button("Adjust gyro for 1:1").clicked(){p.actions.speed=(p.actions.speed as f32*scale).round().clamp(1.,400.) as u16;}
 });}crate::actions::editor(ui, &mut p.actions, bias, self.tab == 4)
                });
            });
            return;
        }
        if self.tab == 1 {
            card().show(ui,|ui|{
 ui.add_enabled_ui(unlocked,|ui|{ui.collapsing("DualSense and Edge buttons",|ui|{
 ui.label("Full reports only. Microphone mapping leaves the hardware mute behavior unchanged.");
 for(i,label)in ["Mute","Left Fn","Right Fn","Left paddle","Right paddle"].iter().enumerate(){
 ui.push_id(("extra",i),|ui|{ui.horizontal(|ui|{if self.latest.buttons&(1<<(22+i))!=0{ui.strong(*label);}else{ui.label(*label);}crate::layers::choice(ui,&mut p.extra[i],&crate::bridge::DEST);});});
 }
 });p.menu.edit(ui,&self.preview.menu);crate::layers::editor(ui,p,&self.preview.layers)});
 ui.collapsing("Trigger response",|ui|{
 for i in 0..2{let raw=self.latest.trigger[i];let mapped=self.values[15+i];ui.label(format!("{} • threshold {} • cap {}%",["L2","R2"][i],p.tuning.threshold[i],p.tuning.precise[i].trigger_limit));
 ui.add(ProgressBar::new(raw as f32/255.).text(format!("Input {raw}")));
 ui.add(ProgressBar::new(mapped as f32/255.).text(format!("Mapped {mapped}")));
 let(rect,_)=ui.allocate_exact_size(vec2(ui.available_width(),60.),Sense::hover());
 let curve=|v:u8|pos2(rect.left()+rect.width()*v as f32/255.,rect.bottom()-rect.height()*p.tuning.trigger(i,v)as f32/255.);
 for x in 0..255{ui.painter().line_segment([curve(x),curve(x+1)],Stroke::new(1.5_f32,mint()));}
 ui.painter().circle_filled(curve(raw),4.,ui.visuals().text_color());}
 });
ui.set_min_width(ui.available_width());
ui.horizontal(|ui|{ui.strong("Output");ui.add_enabled_ui(unlocked,|ui|{ComboBox::from_id_salt("output").selected_text(MODES[p.output_mode]).show_ui(ui,|ui|{for(i,m)in MODES.iter().enumerate(){ui.selectable_value(&mut p.output_mode,i,*m);}});});});
if p.output_mode==4 {ui.checkbox(&mut p.native_click,"Also pass through physical touch click (can cause double input)");}
ui.add_enabled_ui(unlocked,|ui|{
ui.collapsing("Hardware and reconnect",|ui|{
#[cfg(not(windows))]{
ui.checkbox(&mut p.persistent,"Keep Xbox / evdev slot for 30 seconds on disconnect");
if p.persistent {ui.checkbox(&mut p.reserve,"Reserve until Stop instead • wait for this controller");}
ui.checkbox(&mut p.join,"Join left and right Joy-Con (requires exactly one opposite pad)");}
ui.label("DualSense trigger resistance • experimental • zero disables");
ui.horizontal_wrapped(|ui|{for(label,force,start)in [("Off",0,0),("Light",12,35),("Mid travel",20,90),("Late stop",25,180)]{if ui.button(label).clicked(){p.force=[force;2];p.onset=[start;2];}}});
for i in 0..2{ui.add(Slider::new(&mut p.force[i],0..=100).text(["L2","R2"][i]));if p.force[i]>0{ui.add(Slider::new(&mut p.onset[i],0..=255).text("Resistance starts at"));}}
});});
#[cfg(windows)]{ui.label("Keyboard / mouse and Native work without a virtual driver. Xbox and PS4 require ViGEmBus. The physical pad remains visible to games.");
if matches!(p.output_mode,0|1|4) {ui.label("For double input, allow DS4Linux.exe in HidHide before hiding only the physical pad. Leave virtual pads visible.");}
let client=std::path::Path::new(r"C:\Program Files\Nefarius Software Solutions\HidHide\x64\HidHideClient.exe");
if client.is_file() && ui.button("Open HidHide configuration").clicked(){if let Err(e)=std::process::Command::new(client).spawn(){self.notice=e.to_string()}}
if p.output_mode==4{ui.label("Experimental motion and two contacts. Choose basic PS4 if your driver rejects extended reports.");}}
#[cfg(not(windows))] if p.output_mode==4 {ui.label("Requires wired DS4 and access to /dev/uhid. Select evdev if unavailable.");}
#[cfg(not(windows))]
if matches!(p.output_mode,0|1){
 if let Some(d)=dev{
 ui.collapsing("SDL games • fix duplicate or interrupted input",|ui|{
 ui.label("If movement cuts out, close the game and paste this into its Steam launch options. It hides all physical pads of this model from compatible SDL games. Remove it when using Native or Steam Input alone.");
 if let Some(option)=sdl_launch(d.pid,p.output_mode,ps4_product()){
 ui.monospace(&option);
 if ui.button("Copy Steam launch option").clicked(){ui.ctx().copy_text(option);}
 }else{ui.label("This model shares the virtual PS4 ID. Select Xbox output before filtering it.");}
 ui.label("If the virtual PS4 is missing, try SDL_JOYSTICK_HIDAPI_PS4=0 %command% instead.");
 });
 }
}
ui.horizontal_wrapped(|ui|{
ui.add_enabled_ui(unlocked&&dev.is_some(),|ui|{
 if ui.button("Guided calibration").clicked(){self.axes.clear();self.samples.clear();self.calibrating=true;}
 if self.calibrating{
 ui.vertical(|ui|{
 ui.label("1. Put the controller on a flat surface and release both sticks.");
 ui.add(ProgressBar::new(self.axes.len() as f32/180.).text("2. Capture 180 steady reports"));
 if let Some(c)=center.filter(|_| self.latest.basic||bias.is_some()){
 ui.label(format!("3. Review stick offsets {c:?} • gyro {bias:?}"));
 if ui.button("Apply to profile draft").clicked(){p.center=c;if let Some([y,x,r])=bias{p.actions.bias=[y,x];p.actions.roll_bias=r;}self.calibrating=false;}
 }else if self.axes.len()>=180{ui.label("Movement or excessive drift. Hold still to retry.");}
 if ui.button("Cancel calibration").clicked(){self.calibrating=false;}
 });}
});
if ui.add_enabled(unlocked&&center.is_some(),Button::new("Set resting centers")).on_hover_text("Leave both sticks still near center for one second").clicked(){p.center=center.unwrap()}
if ui.add_enabled(unlocked,Button::new("Reset centers")).clicked(){p.center=[0;4]}
ui.monospace(format!("Offsets {:?}",p.center));
});
ui.add_enabled_ui(unlocked,|ui|{
ui.horizontal(|ui|{#[cfg(not(windows))]
ui.checkbox(&mut p.grab,"Exclusive gamepad input");ui.checkbox(&mut p.swap,"Swap sticks");});
if matches!(p.output_mode,0|1|4){ui.checkbox(&mut p.dpad_stick,"Use D-pad as left stick").on_hover_text("For games that ignore hat inputs. While held, directions replace the left stick and suppress duplicate D-pad presses.");}
#[cfg(not(windows))]
ui.colored_label(muted(),"Exclusive mode blocks duplicate evdev input. Games using raw HID can still see the DS4.");
ui.separator();
ui.columns(2,|cols|{for (i,col) in cols.iter_mut().enumerate(){
col.label(["Left stick","Right stick"][i]);
col.add(Slider::new(&mut p.zone[i],0..=50).suffix("%").text("Radial dead zone"));
col.horizontal(|ui|{ui.checkbox(&mut p.flip_x[i],"Invert X");ui.checkbox(&mut p.flip[i],"Invert Y");});
col.add(Slider::new(&mut p.curves[i],-75..=150).text("Curve"));
col.label("0 linear, negative faster, positive finer near center");
}});
ui.separator();
crate::tuning::edit(ui,p);Grid::new("remap").spacing([16.,7.]).show(ui,|ui|{
for i in 0..9{
for j in [i,i+9]{
ui.label(SRC[j]);ComboBox::from_id_salt(j).selected_text(DEST[p.map[j]]).width(145.).show_ui(ui,|ui|{
for (k,s) in DEST.iter().enumerate(){ui.selectable_value(&mut p.map[j],k,*s);}
});
}
ui.end_row();
}});
});
});
            ui.label("Start output before launching a game. Save all keeps your settings across restarts.");
        } else {
            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.strong("Light bar");
                crate::lighting::editor(ui, p, &mut self.scope.sim, unlocked);
                if let Some(w) = &self.worker {
                    let m = w.stats.lock().unwrap();
                    if let Some(c) = m.color {
                        ui.label(format!("Last RGB command   {:?}", c));
                    }
                    if let Some(err) = &m.error {
                        ui.label(err);
                    }
                }
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(unlocked, |ui| {
                        ui.color_edit_button_srgb(&mut p.rgb);
                    });
                    ui.monospace(format!("#{:02X}{:02X}{:02X}", p.rgb[0], p.rgb[1], p.rgb[2]));
                    if ui
                        .add_enabled(
                            unlocked && dev.is_some() && !self.prefs.monitor,
                            Button::new("Apply color"),
                        )
                        .clicked()
                    {
                        let result = (|| {
                            if self.light.is_none() {
                                self.light = Some(Light::open(dev.unwrap())?);
                            }
                            self.light.as_mut().unwrap().set(p.rgb)
                        })();
                        self.notice = match result {
                            Ok(()) => "Light command sent".into(),
                            Err(e) => e.to_string(),
                        };
                    }
                    if ui
                        .button(if cfg!(windows) {
                            "Lights off"
                        } else {
                            "Restore"
                        })
                        .clicked()
                    {
                        self.light = None;
                        self.notice.clear()
                    }
                });
                ui.colored_label(
                    muted(),
                    "Color applies for this session. Restore resets the light bar.",
                );
            });
            ui.add_space(10.);
            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.strong("Rumble intensity");
#[cfg(not(windows))]
ui.add_enabled_ui(unlocked,|ui|{
 ui.collapsing("DualSense • USB waveform haptics",|ui|{
 ui.label("Converts virtual gamepad rumble and macro pulses into stereo vibrations. Uses the controller’s USB audio output exclusively while started. Zero uses regular rumble.");
 ui.add(Slider::new(&mut p.waveform,0..=100).text("Waveform intensity").suffix("%"));
 if p.waveform>0{
 ui.horizontal_wrapped(|ui|{for (i,label) in ["Balanced","Crisp","Rolling"].iter().enumerate(){ui.selectable_value(&mut p.texture,i,*label);}});
 crate::haptics::preview(ui,p);ui.checkbox(&mut p.tactile,"Brief click on face button presses");
 ui.label("Start Xbox or PS4 output and check PadScope. Use Pulse while started to test each actuator. Stopped profiles use conventional rumble.");
 }
 });
});
                ui.add_enabled_ui(unlocked, |ui| {
                    ui.checkbox(&mut p.swap_motors, "Reverse game and macro motors");
                    ui.add(
                        Slider::new(&mut p.cutoff, 0..=5000)
                            .text("Effect limit in ms • 0 disables")
                            .suffix(" ms"),
                    );
                });
                for i in 0..2 {
                    ui.horizontal(|ui| {
                        ui.add_enabled(
                            unlocked,
                            Slider::new(&mut p.gain[i], 0..=100)
                                .suffix("%")
                                .text(["Heavy motor", "Light motor"][i]),
                        );
                        if ui
                            .add_enabled(
                                dev.is_some() && !self.prefs.monitor,
                                Button::new("Pulse 300 ms"),
                            )
                            .clicked()
                        {
                            let mut gain = [0; 2];
                            gain[i] = p.gain[i];
                            #[cfg(not(windows))]
                            if self.worker.as_ref().is_some_and(|w|w.preview_wave(gain)){self.notice="Waveform test sent".into();return;}
                            match pulse(dev.unwrap(), gain) {
                                Ok(fx) => {
                                    self.fx = Some(fx);
                                    self.notice = "Pulse sent".into()
                                }
                                Err(e) => self.notice = e.to_string(),
                            }
                        }
                    });
                }
                ui.colored_label(
                    muted(),
                    if cfg!(windows) {
                        "Xbox forwards game vibration. PS4 outputs support local effects only."
                    } else {
                        "Intensity also scales game rumble through the virtual Xbox controller."
                    },
                );
            });
        }
    }
}

#[test]
fn preview_resets_after_edit() {
    let mut c = Controls {
        bank: Bank {
            list: vec![Profile::default()],
            index: 0,
        },
        ..Controls::default()
    };
    let mut f = crate::pad::Frame {
        axis: [128; 4],
        buttons: 2,
        ..Default::default()
    };
    c.motion(f);
    assert_eq!(c.values[0], 1);
    c.bank.list[0].map[1] = 1;
    c.motion(f);
    assert_eq!(&c.values[..2], &[0, 1]);
    f.buttons = 0;
    for _ in 0..180 {
        c.motion(f)
    }
    assert_eq!(c.bias(), Some([0; 3]));
    c.disconnect();
    assert_eq!(c.values, [0; 19]);
    assert!(c.bias().is_none());
}
#[test]
fn calibration_guards() {
    let mut c = Controls::default();
    for _ in 0..180 {
        c.motion(crate::pad::Frame {
            axis: [122; 4],
            motion: [320; 6],
            ..Default::default()
        })
    }
    assert!(c.bias().is_none());
    assert_eq!(c.center(), Some([-6; 4]));
    c.motion(crate::pad::Frame {
        axis: [255; 4],
        ..Default::default()
    });
    assert_eq!(c.center(), None);
}
#[test]
#[ignore]
fn simulated_reconnect() {
    let d = Device::open().unwrap();
    let mut c = Controls {
        bank: Bank {
            list: vec![Profile::default()],
            index: 0,
        },
        ..Controls::default()
    };
    c.saved = c.bank.clone();
    let ctx = Context::default();
    c.resume = Some("wrong controller".into());
    let _ = ctx.run(Default::default(), |ctx| c.chrome(ctx, Some(&d), ""));
    assert!(c.worker.is_none());
    c.resume = Some(d.identity.clone());
    for _ in 0..2 {
        let _ = ctx.run(Default::default(), |ctx| c.chrome(ctx, Some(&d), ""));
        assert!(c.worker.is_some());
        assert!(Bridge::configured(&d, &c.bank).is_err());
        c.disconnect();
    }
}
#[test]
fn close_guard_and_preferences() {
    let mut app = Controls::default();
    app.bank.list[0].name.push_str(" changed");
    let ctx = Context::default();
    let mut input = RawInput::default();
    input
        .viewports
        .get_mut(&ViewportId::ROOT)
        .unwrap()
        .events
        .push(ViewportEvent::Close);
    let _ = ctx.run(input, |c| app.chrome(c, None, ""));
    assert!(app.closing);
    assert!(!app.allow_close);
    let s = serde_json::to_vec(&app.prefs).unwrap();
    let p: editor::Preferences = serde_json::from_slice(&s).unwrap();
    assert!(p == app.prefs);
}
#[test]
fn emergency_cancels_resume() {
    let mut c = Controls::default();
    let (tx, rx) = std::sync::mpsc::channel();
    c.emergency = Some(rx);
    c.resume = Some("disconnected".into());
    tx.send(()).unwrap();
    let context = Context::default();
    let _ = context.run(Default::default(), |ctx| c.chrome(ctx, None, ""));
    assert!(c.resume.is_none());
    assert_eq!(c.more.active(), 0);
}

#[cfg(not(windows))]
fn sdl_launch(pid: u16, mode: usize, ps4: u16) -> Option<String> {
    if !matches!(mode, 0 | 1) || mode == 1 && pid == ps4 {
        return None;
    }
    Some(format!(
        "SDL_GAMECONTROLLER_IGNORE_DEVICES=0x{:04x}/0x{pid:04x} %command%",
        crate::hardware::vendor(pid)
    ))
}
#[cfg(not(windows))]
#[test]
fn sdl_filter_protects_virtual_pad() {
    assert_eq!(
        sdl_launch(0x9cc, 1, 0x5c4).as_deref(),
        Some("SDL_GAMECONTROLLER_IGNORE_DEVICES=0x054c/0x09cc %command%")
    );
    assert!(sdl_launch(0x5c4, 1, 0x5c4).is_none());
    assert!(sdl_launch(0x9cc, 3, 0x5c4).is_none());
    assert!(sdl_launch(0x9cc, 0, 0x9cc).is_some());
}

pub fn inspect_layout(path: &std::path::Path) -> std::io::Result<String> {
    editor::inspect(path, &Profile::default()).map(|(_, report)| report)
}
