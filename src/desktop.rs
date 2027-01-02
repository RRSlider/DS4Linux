use super::*;
impl Controls {
    pub(super) fn stop_outputs(&mut self) {
        self.preview_profile = None;
        self.restore_at = None;
        self.resume = None;
        self.worker = None;
        self.active = None;
        self.more.stop_all();
        self.dsu = None;
        self.light = None;
        self.fx = None;
        self.notice = "All outputs stopped".into();
    }
    #[cfg(not(windows))]
    fn bt_stop(&mut self, d: &Device) {
        self.last_input = std::time::Instant::now();
        self.resume = None;
        self.worker = None;
        self.dsu = None;
        self.notice = d
            .disconnect_bt()
            .map(|_| "Bluetooth disconnect requested".to_owned())
            .unwrap_or_else(|e| e.to_string());
    }
    fn record(&mut self, s: impl Into<String>) {
        let age = self.epoch.elapsed().as_secs();
        self.log.push_front(format!(
            "{:02}:{:02}:{:02}     {}",
            age / 3600,
            age / 60 % 60,
            age % 60,
            s.into()
        ));
        self.log.truncate(200);
    }
    pub fn chrome(&mut self, ctx: &Context, dev: Option<&Device>, status: &str) {
        #[cfg(windows)]
        if crate::aux::emergency() {
            self.stop_outputs();
        }
        if ctx.input_mut(|i| {
            i.consume_key(
                Modifiers::CTRL | Modifiers::SHIFT,
                if cfg!(windows) { Key::F12 } else { Key::Escape },
            )
        }) {
            self.stop_outputs();
        }
        let pressed = self.latest.buttons & !self.nav_previous;
        self.nav_previous = self.latest.buttons;
        if !ctx.wants_keyboard_input() && !self.closing && self.recording.is_none() {
            if self.prefs.nav
                && self.worker.is_none()
                && self.more.active() == 0
                && dev.is_some()
                && ctx.input(|i| i.focused)
            {
                if pressed & 16 != 0 {
                    self.page = (self.page + 6) % 7;
                } else if pressed & 32 != 0 {
                    self.page = (self.page + 1) % 7;
                }
                if self.page == 1 {
                    if pressed & (1 << 20) != 0 {
                        self.tab = (self.tab + 4) % 5;
                    } else if pressed & (1 << 16) != 0 {
                        self.tab = (self.tab + 1) % 5;
                    }
                }
            }
            for (i, key) in [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
            ]
            .into_iter()
            .enumerate()
            {
                if ctx.input_mut(|x| x.consume_key(Modifiers::ALT, key)) {
                    self.page = i;
                }
            }
        }
        if self
            .emergency
            .as_ref()
            .is_some_and(|r| r.try_recv().is_ok())
        {
            self.stop_outputs();
        }
        if !self.allow_close
            && self.bank != self.saved
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.closing = true
        }
        if self.closing {
            Modal::new(Id::new("exit")).show(ctx, |ui| {
                ui.heading("Save profile changes before closing?");
                ui.label(&self.notice);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!self.blocked, Button::new("Save and close"))
                        .clicked()
                    {
                        self.save();
                        self.allow_close = self.bank == self.saved;
                    }
                    if ui.button("Discard and close").clicked() {
                        self.allow_close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        self.closing = false
                    }
                });
            });
            if self.allow_close {
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
        }
        if let Some(d) = dev {
            if self.attached.as_deref() != Some(&d.identity) {
                self.last_input = std::time::Instant::now();
                self.attached = Some(d.identity.clone());
                if self.worker.is_none() && self.resume.is_none() && self.saved == self.bank {
                    if let Some(target) = self.prefs.links.get(&d.identity) {
                        let mut matches = self
                            .bank
                            .list
                            .iter()
                            .enumerate()
                            .filter(|(_, p)| &p.link_key() == target);
                        if let Some((i, _)) = matches.next() {
                            if matches.next().is_none() {
                                self.bank.index = i;
                                self.saved.index = i;
                            }
                        }
                    }
                }
            }
            #[cfg(not(windows))]
            if d.bt
                && !self.prefs.monitor
                && self.prefs.idle_bt > 0
                && self.last_input.elapsed().as_secs() >= 60 * self.prefs.idle_bt as u64
            {
                self.bt_stop(d);
            }
            if !self.prefs.monitor
                && self.worker.is_none()
                && self.resume.as_ref() == Some(&d.identity)
            {
                self.light = None;
                match Bridge::configured(d, &self.bank) {
                    Ok(w) => {
                        self.worker = Some(w);
                        self.notice = "Controller reconnected".into()
                    }
                    Err(e) => {
                        self.notice = e.to_string();
                        self.resume = None
                    }
                }
            }
        }
        if self.recording.is_some() && (self.page != 1 || self.tab != 4) {
            self.recording = None
        }
        if self.more.stop_requested() {
            self.stop_outputs();
        }
        if self.worker.is_some() && !self.prefs.monitor {
            self.bank.list[self.current()]
                .menu
                .show(ctx, &self.preview.menu);
        }
        self.more.tick(dev);
        self.more.drain(self.page == 5);
        let running = self.worker.is_some();
        let summary = format!(
            "{}   /   {}",
            match dev {
                None => "Disconnected",
                Some(d) if d.bt => "Bluetooth",
                Some(_) => "USB",
            },
            if running {
                MODES[self.bank.list[self.current()].output_mode]
            } else {
                "Output stopped"
            }
        );
        let state = format!("{}   /   {}", summary, self.bank.list[self.current()].name);
        if state != self.state {
            #[cfg(not(windows))]
            if self.prefs.notify
                && !self.state.is_empty()
                && state.split(" / ").next() != self.state.split(" / ").next()
                || (self.prefs.notify && running && self.active.is_some())
            {
                let text = state.clone();
                std::thread::spawn(move || {
                    let _ = std::process::Command::new("/usr/bin/notify-send")
                        .args(["-a", "DS4Linux", "--", "DS4Linux", &text])
                        .status();
                });
            }
            self.record(&state);
            self.state = state
        }
        if dev.is_none() && !status.is_empty() && self.error != status {
            self.record(status);
            self.error = status.into()
        }
        if dev.is_some() {
            self.error.clear()
        }
        if !self.notice.is_empty() && self.notice != self.last_notice {
            self.record(self.notice.clone());
        }
        self.last_notice = self.notice.clone();
        TopBottomPanel::top("navigation")
            .frame(
                Frame::new()
                    .fill(crate::card_color())
                    .inner_margin(Margin::symmetric(14, 6))
                    .stroke(Stroke::new(1_f32, crate::line())),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.;
                    for (i, name) in [
                        "Controllers",
                        "Profiles",
                        "Auto Profiles",
                        "Output Slots",
                        "Settings",
                        "PadScope",
                        "Log",
                    ]
                    .iter()
                    .enumerate()
                    {
                        let selected = self.page == i;
                        let r = ui.add(
                            Button::new(RichText::new(*name).size(14.).color(if selected {
                                crate::blue()
                            } else {
                                crate::ink()
                            }))
                            .frame(false)
                            .min_size(vec2(0., 30.)),
                        );
                        if r.clone().on_hover_text(format!("Alt+{}", i + 1)).clicked() {
                            self.page = i;
                        }
                        if selected || r.hovered() {
                            ui.painter().hline(
                                r.rect.x_range(),
                                r.rect.bottom() + 5.,
                                Stroke::new(if selected { 3_f32 } else { 1_f32 }, crate::blue()),
                            );
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new("DS4Linux")
                                .size(17.)
                                .strong()
                                .color(crate::blue()),
                        );
                    });
                });
            });
        TopBottomPanel::bottom("status")
            .frame(
                Frame::new()
                    .fill(crate::card_color())
                    .inner_margin(Margin::symmetric(14, 8))
                    .stroke(Stroke::new(1_f32, crate::line())),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(10., 10.), Sense::hover());
                    ui.painter().circle_filled(
                        r.center(),
                        4.,
                        if running {
                            crate::mint()
                        } else {
                            crate::muted()
                        },
                    );
                    ui.label(summary);
                    if self.dsu.is_some() {
                        ui.colored_label(mint(), "DSU");
                    }
                    if self.more.active() > 0 {
                        ui.label(format!("+{} slots", self.more.active()));
                    }
                    if (self.more.active() > 0
                        || self.dsu.is_some()
                        || self.light.is_some()
                        || self.fx.is_some())
                        && ui.button("Stop all").clicked()
                    {
                        self.stop_outputs();
                    }
                    if self.bank != self.saved {
                        ui.colored_label(Color32::from_rgb(164, 89, 5), "Unsaved");
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                running
                                    || self.resume.is_some()
                                    || (!self.prefs.monitor
                                        && self.recording.is_none()
                                        && dev.is_some()
                                        && self.bank.conflict().is_none()),
                                Button::new(
                                    RichText::new(if running || self.resume.is_some() {
                                        "Stop"
                                    } else {
                                        "Start"
                                    })
                                    .strong()
                                    .color(crate::bg()),
                                )
                                .fill(crate::blue())
                                .min_size(vec2(98., 29.)),
                            )
                            .on_hover_text("Start or stop the selected output")
                            .clicked()
                        {
                            if running || self.resume.is_some() {
                                self.resume = None;
                                self.worker = None;
                                self.notice.clear()
                            } else if let Some(d) = dev {
                                self.light = None;
                                match Bridge::configured(d, &self.bank) {
                                    Ok(b) => {
                                        self.active = None;
                                        self.resume = Some(d.identity.clone());
                                        self.worker = Some(b);
                                        self.notice.clear()
                                    }
                                    Err(e) => self.notice = format!("Cannot start output: {e}"),
                                }
                            }
                        }
                        if self.bank != self.saved
                            && self.worker.is_none()
                            && ui
                                .add_enabled(!self.blocked, Button::new("Save all"))
                                .clicked()
                        {
                            self.save()
                        }
                        ui.colored_label(
                            muted(),
                            format!("Profile   {}", self.bank.list[self.current()].name),
                        );
                    });
                });
            });
    }
    fn save(&mut self) {
        self.notice = match Bank::path().and_then(|p| self.bank.save(&p)) {
            Ok(()) => {
                self.saved = self.bank.clone();
                "Profiles saved".into()
            }
            Err(e) => e.to_string(),
        };
    }
    pub(super) fn pages(&mut self, ui: &mut Ui, dev: Option<&Device>, status: &str, rate: f32) {
        let idx = self.current();
        if self.prefs.monitor {
            ui.colored_label(
                crate::blue(),
                "Monitor only • output locked on every slot. Unlock on Controllers.",
            );
        }
        if let Some(msg) = self.bank.conflict() {
            ui.colored_label(Color32::from_rgb(190, 73, 44), msg);
        }
        let unlocked = self.worker.is_none();
        if !self.notice.is_empty() && (self.notice != "Profiles saved" || self.saved == self.bank) {
            ui.colored_label(crate::blue(), &self.notice);
        }
        match self.page {
            0 => {
                ui.horizontal_wrapped(|ui|{
 if ui.checkbox(&mut self.prefs.monitor,"Monitor only • Steam Input").changed(){if self.prefs.monitor{self.stop_outputs();}else{self.notice="Outputs unlocked. Start when ready.".into();}}
 if ui.button("Check Steam").clicked(){let apps=crate::actions::running();self.steam_status=if apps.contains("steam")||apps.contains("steam.exe"){"Steam detected. Check the game’s Steam Input setting to avoid duplicate controls."}else{"Steam process not detected."}.into();}
 ui.label(&self.steam_status);
 });
                let Some(d) = dev else {
                    if self.resume.is_some() {
                        ui.label("Waiting for the same controller to resume. Stop cancels.");
                        if let Some(t) = self
                            .worker
                            .as_ref()
                            .and_then(|w| w.stats.lock().ok()?.waiting)
                        {
                            ui.label(format!("Virtual slot held for {t} seconds"));
                        }
                    }
                    ui.heading("No controller connected");
                    #[cfg(windows)]ui.label("Windows preview • You can edit profiles offline. The Desktop preset uses the right stick for pointing, Cross and Circle for clicks and the D-pad for arrows.");
                    ui.label(status);
                    ui.label("Connect a DualShock 4 or DualSense by USB or pair Wireless Controller in Bluetooth settings.");
                    return;
                };
                if d.bt {
                    if self.latest.basic {
                        ui.colored_label(Color32::from_rgb(209,135,34),"Basic Bluetooth reports • motion and touch unavailable. Reconnect or use USB for full input.");
                    }
                    if d.rejected_count() != 0 {
                        ui.label(format!(
                            "{} invalid wireless reports discarded. Try USB if tracking skips.",
                            d.rejected_count()
                        ));
                    }
                }
                card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    Grid::new("devices")
                        .spacing([22., 8.])
                        .min_col_width(12.)
                        .show(ui, |ui| {
                            for title in [
                                "#",
                                "Controller",
                                "Connection",
                                "Exclusive",
                                "Battery",
                                "Selected profile",
                                "",
                            ] {
                                ui.colored_label(muted(), title);
                            }
                            ui.end_row();
                            ui.label("1");
                            ui.strong(crate::pad::model(d.pid).unwrap_or("Gamepad"))
                                .on_hover_text(d.node.display().to_string());
                            ui.label(if d.bt { "Bluetooth" } else { "USB" });
                            ui.label(
                                if !cfg!(windows)
                                    && !unlocked
                                    && self.bank.list[idx].grab
                                    && self.bank.list[idx].output_mode != 3
                                {
                                    "Yes"
                                } else {
                                    "No"
                                },
                            );
                            ui.label(status);
                            ui.add_enabled_ui(unlocked, |ui| {
                                ComboBox::from_id_salt("controller_profile")
                                    .width(135.)
                                    .selected_text(&self.bank.list[idx].name)
                                    .show_ui(ui, |ui| {
                                        for (i, p) in self.bank.list.iter().enumerate() {
                                            ui.selectable_value(&mut self.bank.index, i, &p.name);
                                        }
                                    });
                            });
                            if ui.button("Edit").clicked() {
                                self.page = 1;
                                self.tab = 1
                            }
                            ui.end_row();
                        });
                });
                #[cfg(windows)]
                if self.bank.list[idx].name == "Desktop" {
                    ui.label("Desktop • Right stick moves the pointer, Cross clicks, Circle right-clicks, D-pad sends arrows. Press Start to enable.");
                }
                ui.add_space(10.);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.readings, "Controller readings");
                    let p = &mut self.bank.list[self.bank.index];
                    let linked = self.prefs.links.get(&d.identity) == Some(&p.link_key());
                    if ui
                        .add_enabled(
                            unlocked,
                            Button::new(if linked {
                                "Unlink profile"
                            } else {
                                "Link to pad"
                            }),
                        )
                        .clicked()
                    {
                        if linked {
                            self.prefs.links.remove(&d.identity);
                        } else {
                            p.ensure_id();
                            self.prefs.links.insert(d.identity.clone(), p.link_key());
                            self.notice = "Save all to keep the profile identifier".into();
                        }
                    }
                    ui.add_enabled_ui(unlocked, |ui| {
                        ui.menu_button("Calibration", |ui| {
                            ui.label("This controller • stick centers and gyro bias");
                            if ui.button("Remember current calibration").clicked() {
                                self.prefs.calibration.insert(
                                    d.identity.clone(),
                                    (p.center, p.actions.bias, p.actions.roll_bias),
                                );
                                ui.close_menu();
                            }
                            if let Some(&(c, b, r)) = self.prefs.calibration.get(&d.identity) {
                                if ui.button("Apply to selected profile").clicked() {
                                    p.center = c;
                                    p.actions.bias = b;
                                    p.actions.roll_bias = r;
                                    ui.close_menu();
                                }
                                if ui.button("Forget calibration").clicked() {
                                    self.prefs.calibration.remove(&d.identity);
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                    ui.colored_label(
                        muted(),
                        if rate > 0. {
                            format!("{:.0} Hz", rate)
                        } else {
                            "Measuring…".into()
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Light bar & rumble").clicked() {
                            self.page = 1;
                            self.tab = 2
                        }
                        let live = self
                            .worker
                            .as_ref()
                            .and_then(|w| w.stats.lock().ok()?.color);
                        let c = live.unwrap_or(self.bank.list[self.current()].rgb);
                        let (r, response) = ui.allocate_exact_size(vec2(36., 9.), Sense::hover());
                        ui.painter()
                            .rect_filled(r, 3., Color32::from_rgb(c[0], c[1], c[2]));
                        response.on_hover_text(if live.is_some() {
                            "Last automatic RGB command"
                        } else {
                            "Profile RGB, not live hardware state"
                        });
                    });
                });
                ui.add_space(6.);
            }
            1 => {
                ui.horizontal_wrapped(|ui| {
                    for (i, name) in [
                        "Controls",
                        "Light bar & rumble",
                        "Gyro & touchpad",
                        "Macros",
                    ]
                    .iter()
                    .enumerate()
                    {
                        ui.selectable_value(&mut self.tab, i + 1, *name);
                    }
                });
                ui.separator();
            }
            2 => {
                ui.heading("Auto Profiles");
                #[cfg(windows)] ui.label("Enter Windows executable names such as game.exe separated by commas. The foreground process takes priority. Require focus to exclude minimized matches.");
                #[cfg(not(windows))]
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Scan Steam libraries").clicked() {
                        self.games = crate::games::steam();
                        self.notice = format!("Found {} Steam entries", self.games.len());
                    }
                    if !self.games.is_empty() {
                        ui.add_enabled_ui(unlocked, |ui| {
                            ComboBox::from_id_salt("steam")
                                .selected_text("Add to selected profile")
                                .show_ui(ui, |ui| {
                                    for (name, id) in &self.games {
                                        if ui.button(name).clicked() {
                                            let rule =
                                                &mut self.bank.list[self.bank.index].actions.game;
                                            if !rule.is_empty() {
                                                rule.push(',')
                                            }
                                            rule.push_str(id);
                                            ui.close_menu()
                                        }
                                    }
                                });
                        });
                    }
                    if self.helper.is_some() {
                        if ui.button("Stop KWin focus helper").clicked() {
                            self.helper = None
                        }
                    } else if ui.button("Use KWin focus this session").clicked() {
                        match crate::games::Helper::run() {
                            Ok(h) => self.helper = Some(h),
                            Err(e) => self.notice = e,
                        }
                    }
                });
                ui.label("Player 0 means all. Players 1–4 can have different profiles for the same game. Stop and restart a slot after edits.");
                #[cfg(not(windows))]
ui.label("Rules accept executable names, paths, steam:AppID or RetroArch core filenames. KWin uses the focused process only.");
                #[cfg(not(windows))]
                if self.helper.is_none() {
                    ui.label("Process fallback can keep minimized games active. Stop output before typing elsewhere.");
                }
                #[cfg(not(windows))]
ui.label("Enter executable names separated by commas. Focused X11 games take priority, then the first running match.");
                ui.label("Choose a fallback on Controllers. Stop output to edit rules.");
                if ui.button("Check player 1 match").clicked() {
                    let i = crate::actions::match_running(
                        &self.bank.rules_for(0).list,
                        self.bank.index,
                    );
                    let p = &self.bank.list[i];
                    self.notice = format!(
                        "{} • {} • {}",
                        p.name,
                        if i == self.bank.index {
                            "fallback or matching default"
                        } else {
                            "matched rule"
                        },
                        p.actions.game
                    );
                }

                ui.add_enabled_ui(unlocked, |ui| {
                    ui.checkbox(
                        &mut self.bank.list[idx].actions.foreground,
                        "Require focus for selected game rule (fallback profile stays available)",
                    );
                });
                ui.add_space(10.);
                card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let mut shift = None;
                    Grid::new("auto")
                        .striped(true)
                        .spacing([24., 8.])
                        .show(ui, |ui| {
                            ui.strong("Priority");
                            ui.strong("Profile");
                            ui.strong("Player");
                            ui.strong("Game rules").on_hover_text(
                                "Use title:fragment to match part of a focused window title",
                            );
                            ui.end_row();
                            for (i, p) in self.bank.list.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label((i + 1).to_string());
                                    if ui
                                        .add_enabled(unlocked && i > 0, Button::new("Move up"))
                                        .clicked()
                                    {
                                        shift = Some(i)
                                    }
                                });
                                ui.label(&p.name);
                                ui.add_enabled(
                                    unlocked,
                                    DragValue::new(&mut p.actions.player).range(0..=4),
                                )
                                .on_hover_text("0 matches all players");
                                ui.add_enabled(
                                    unlocked,
                                    TextEdit::singleline(&mut p.actions.game)
                                        .desired_width(370.)
                                        .hint_text("game.exe, title:game name"),
                                );
                                ui.end_row();
                            }
                        });
                    if let Some(i) = shift {
                        self.bank.list.swap(i - 1, i);
                        if self.bank.index == i {
                            self.bank.index -= 1
                        } else if self.bank.index == i - 1 {
                            self.bank.index += 1
                        }
                    }
                });
                if unlocked && ui.button("New profile").clicked() {
                    let p = Profile {
                        name: format!("Profile {}", self.bank.list.len() + 1),
                        ..Default::default()
                    };
                    self.bank.list.push(p);
                }
            }
            3 => {
                ui.heading("Output Slots");
                #[cfg(not(windows))]
 ui.collapsing("Check Linux joystick order",|ui|{
 ui.label("Games may count other joysticks before virtual pads. Refresh after starting all players. Linux indices are a clue, games can choose their own order.");
 if ui.button("Scan joystick devices").clicked(){self.joysticks=joysticks();}
 for (name,id,selected) in &mut self.joysticks{if id.is_empty(){ui.label(name.as_str());}else{ui.checkbox(selected,format!("Exclude {name} ({id})"));}}
 if let Some(command)=filter_command(&self.joysticks){
 ui.label("For this game only. All matching models will be hidden in supporting SDL games. Remove the option to undo.");
 ui.monospace(&command);
 if ui.button("Copy Steam launch option").clicked(){ui.ctx().copy_text(command);}
 }
 });
                if self.dsu.as_ref().is_some_and(crate::dsu::Stream::stopped) {
                    self.dsu = None;
                    self.notice = "DSU stream ended".into()
                }
                ui.horizontal(|ui| {
                    if self.dsu.is_some() {
                        if ui.button("Stop DSU").clicked() {
                            self.dsu = None
                        }
                    } else if ui
                        .add_enabled(
                            dev.is_some() && !self.prefs.monitor,
                            Button::new("Start DSU"),
                        )
                        .clicked()
                    {
                        match crate::dsu::Stream::ordered(
                            dev.unwrap(),
                            self.port,
                            self.dsu_all,
                            self.prefs.dsu_windows,
                            self.more.order(),
                        ) {
                            Ok(s) => self.dsu = Some(s),
                            Err(e) => self.notice = e.to_string(),
                        }
                    }
                    ui.label("DSU • 127.0.0.1");
                    ui.add_enabled_ui(self.dsu.is_none(), |ui| {
                        ui.add(DragValue::new(&mut self.port).range(1024..=65535));
                        ui.checkbox(&mut self.prefs.dsu_windows, "DS4Windows motion axes");
                        ui.checkbox(&mut self.dsu_all, "Share all connected pads (up to 4)");
                    });
                });
                ui.add_space(8.);
                card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    Grid::new("slots").spacing([34., 10.]).show(ui, |ui| {
                        for s in ["Slot", "Type", "State", "Source", "Profile"] {
                            ui.strong(s);
                        }
                        ui.end_row();
                        for s in [
                            "1",
                            MODES[self.bank.list[idx].output_mode],
                            if unlocked {
                                "Stopped"
                            } else if dev.is_none() {
                                "Waiting"
                            } else {
                                "Connected"
                            },
                            if let Some(d) = dev {
                                crate::pad::model(d.pid).unwrap_or("Gamepad")
                            } else {
                                "None"
                            },
                            self.bank.list[idx].name.as_str(),
                        ] {
                            ui.label(s);
                        }
                        ui.end_row();
                    });
                });
                ui.label(if cfg!(windows) {
                    "Ctrl+Shift+F12 stops all outputs. Hold the keys until output stops."
                } else {
                    "Ctrl+Shift+Esc stops all outputs while DS4Linux has focus."
                });
                ui.label("Start and Stop below control slot 1. Additional slots use a snapshot of the chosen profile.");
                ui.add_enabled_ui(!self.prefs.monitor, |ui| {
                    self.more
                        .panel(ui, &self.bank, &mut self.notice, self.dsu.is_some())
                });
                if ui.button("Configure output").clicked() {
                    self.page = 1;
                    self.tab = 1
                }
            }
            4 => {
                ui.heading("Settings");
                #[cfg(windows)]
                ui.horizontal_wrapped(|ui| {
                    ui.label("Windows preview • Xbox and PS4 output require ViGEmBus");
                    if ui.button("Check virtual driver").clicked() {
                        self.notice = if vigem_client::Client::connect().is_ok() {
                            "ViGEmBus connected".into()
                        } else {
                            "ViGEmBus unavailable. Desktop, Native and PadScope work without it."
                                .into()
                        };
                    }
                });
                ui.collapsing("Compatibility and diagnostics",|ui|{
let mut summary=format!("DS4Linux {} / {}\n",env!("CARGO_PKG_VERSION"),std::env::consts::ARCH);
if let Some(d)=dev{summary+=&format!("{} / {} / {:.0} Hz / {} rejected reports\n",crate::pad::model(d.pid).unwrap_or("Controller"),if d.bt{"Bluetooth"}else{"USB"},rate,d.rejected_count());}
#[cfg(not(windows))]
for (name,path)in [("Virtual input","/dev/uinput"),("Extended USB HID","/dev/uhid")]{let ok=std::fs::OpenOptions::new().read(true).write(true).open(path).is_ok();summary+=&format!("{name} access • {}\n",if ok{"available"}else{"unavailable"});}
#[cfg(not(windows))]if let Some(w)=&self.worker{if let Ok(m)=w.stats.try_lock(){summary+=&format!("Reports {} / last gap {} µs / evdev readback {}\n",m.n,m.gap,m.readback.as_ref().is_some_and(Result::is_ok));}}
ui.monospace(&summary);if ui.button("Copy anonymous summary").clicked(){ui.ctx().copy_text(summary);}
ui.label("No identifiers, filenames or profiles included. Virtual output can coexist with Steam Input or raw HID. Check for duplicate input in your game.");
ui.label("Alt+1 through Alt+7 switches pages. See Output Slots for the stop shortcut.");});
                #[cfg(not(windows))]
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        Slider::new(&mut self.prefs.idle_bt, 0..=120)
                            .text("Bluetooth idle disconnect")
                            .suffix(" min"),
                    );
                    ui.label("0 disables");
                    if let Some(d) = dev.filter(|d| d.bt && !self.prefs.monitor) {
                        if ui.button("Disconnect Bluetooth").clicked() {
                            self.bt_stop(d)
                        }
                    }
                });
                #[cfg(not(windows))]
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            self.tray.as_ref().is_some_and(|t| !t.is_closed()),
                            Button::new("Hide to tray"),
                        )
                        .clicked()
                    {
                        ui.ctx().send_viewport_cmd(ViewportCommand::Visible(false))
                    }
                    for (name, on) in [
                        ("Enable login launch", true),
                        ("Disable login launch", false),
                    ] {
                        if ui.button(name).clicked() {
                            self.notice =
                                crate::integration::startup(on).unwrap_or_else(|e| e.to_string())
                        }
                    }
                });
                ui.add_space(8.);
                card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.strong("Interface");
                    #[cfg(not(windows))]
ui.checkbox(&mut self.prefs.minimized,"Start minimized when a tray is available");
#[cfg(not(windows))]
ui.checkbox(&mut self.prefs.notify, "Desktop notifications");
                    ui.checkbox(&mut self.readings, "Show controller readings");
                    ui.checkbox(
                        &mut self.preview_enabled,
                        "Show local preview in profile editor",
                    );
                    ui.checkbox(&mut self.prefs.nav,"Navigate pages with L1 / R1 and profile tabs with D-pad left / right while focused and stopped");ui.checkbox(&mut self.prefs.diagram, "Interactive diagram in Profiles");
                    ui.horizontal(|ui| {
                        ui.label("Theme");
                        for (i, t) in ["System", "Light", "Dark"].iter().enumerate() {
                            ui.selectable_value(&mut self.prefs.theme, i, *t);
                        }
                    });
                    ui.label("Interface preferences are saved automatically.");
                    ui.separator();
                    ui.strong("Controller output");
                    #[cfg(not(windows))]ui.add_enabled(
                        unlocked,
                        Checkbox::new(
                            &mut self.bank.list[idx].grab,
                            "Exclusive gamepad input for this profile",
                        ),
                    );
                    ui.label("Games can also read the physical controller. Disable duplicate mappings.");
                    ui.separator();
                    ui.strong("Profile storage");
self.backups(ui,unlocked&&self.more.active()==0&&self.resume.is_none()&&self.recording.is_none()&&!self.blocked&&self.dsu.is_none());
                    if let Ok(p) = Bank::path() {
                        ui.monospace(p.display().to_string());
let backup=p.with_extension("backup.json");
ui.horizontal_wrapped(|ui|{
let idle=unlocked&&self.more.active()==0&&self.resume.is_none()&&self.recording.is_none();
if ui.add_enabled(idle&&!self.blocked,Button::new("Back up all profiles")).on_hover_text("Replace profiles.backup.json with the current bank").clicked(){
self.notice=self.bank.save(&backup).map(|_|"Backup saved".to_owned()).unwrap_or_else(|e|e.to_string());
}
if ui.add_enabled(idle&&self.saved==self.bank&&backup.exists(),Button::new("Preview backup")).clicked(){
match Bank::load(&backup){
Ok(b)=>{self.bank=b;self.active=None;self.delete=None;self.pick=None;self.notice=if self.blocked{"Backup loaded. Move the damaged profiles.json aside and restart before restoring.".into()}else{"Backup loaded. Review profiles, then Save all or Revert all.".into()};}
Err(e)=>self.notice=e.to_string()
}
}
});
                    }
                    #[cfg(not(windows))]
ui.label("The original PadScope folder keeps previous profiles available.");
                    #[cfg(not(windows))]
self.updates.show(ui);ui.label(concat!(
                        "DS4Linux   ",
                        env!("CARGO_PKG_VERSION"),
                        "   /   GPL-3.0"
                    ));
                });
            }
            5 => {
                self.more.traces(ui);
                ui.strong("Player 1");
                self.scope
                    .panel(ui, self.worker.as_ref(), self.bank.list[idx].output_mode);
                if let Some(d) = dev {
                    ui.label(format!(
                        "{} reports    Bluetooth checksum rejects {}    {}",
                        if self.latest.basic { "Basic" } else { "Full" },
                        d.rejected_count(),
                        status
                    ));
                }
            }
            _ => {
                ui.horizontal(|ui| {
                    ui.heading("Log");
                    if ui.button("Clear").clicked() {
                        self.log.clear()
                    }
                });
                ui.label("Elapsed time since launch. The latest 200 events stay in memory.");
                ui.separator();
                self.log_tools(ui);
            }
        }
    }
}

#[cfg(not(windows))]
fn joysticks() -> Vec<(String, String, bool)> {
    let mut found = vec![];
    for node in std::fs::read_dir("/sys/class/input")
        .into_iter()
        .flatten()
        .flatten()
    {
        let Some(n) = node
            .file_name()
            .to_str()
            .and_then(|s| s.strip_prefix("js")?.parse::<usize>().ok())
        else {
            continue;
        };
        let path = node.path().join("device");
        let read = |name: &str| {
            std::fs::read_to_string(path.join(name))
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        let (Ok(v), Ok(p)) = (
            u16::from_str_radix(&read("id/vendor"), 16),
            u16::from_str_radix(&read("id/product"), 16),
        ) else {
            continue;
        };
        let label = read("name");
        found.push((n, label, format!("0x{v:04x}/0x{p:04x}")));
    }
    found.sort_by_key(|x| x.0);
    let virtual_ids = found
        .iter()
        .filter(|(_, name, _)| name.starts_with("DS4Linux "))
        .map(|x| x.2.clone())
        .collect::<Vec<_>>();
    found
        .into_iter()
        .map(|(i, label, id)| {
            let id = if virtual_ids.contains(&id) {
                String::new()
            } else {
                id
            };
            (format!("js{i}  {label}"), id, false)
        })
        .collect()
}
#[cfg(not(windows))]
fn filter_command(devices: &[(String, String, bool)]) -> Option<String> {
    let ids = devices
        .iter()
        .filter(|(_, id, selected)| *selected && !id.is_empty())
        .map(|(_, id, _)| id.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    (!ids.is_empty()).then(|| {
        format!(
            "SDL_GAMECONTROLLER_IGNORE_DEVICES={} %command%",
            ids.into_iter().collect::<Vec<_>>().join(",")
        )
    })
}
#[cfg(all(test, not(windows)))]
#[test]
fn filter_game() {
    let mut list = vec![("other".into(), "0x00e0/0x0000".into(), false)];
    assert!(filter_command(&list).is_none());
    list[0].2 = true;
    list.push(list[0].clone());
    assert_eq!(
        filter_command(&list).unwrap(),
        "SDL_GAMECONTROLLER_IGNORE_DEVICES=0x00e0/0x0000 %command%"
    );
}
