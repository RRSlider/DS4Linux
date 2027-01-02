use super::*;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
#[serde(default)]
pub(super) struct Preferences {
    pub calibration: std::collections::BTreeMap<String, ([i8; 4], [i16; 2], i16)>,
    pub links: std::collections::BTreeMap<String, String>,
    pub monitor: bool,
    pub nav: bool,
    pub minimized: bool,
    pub dsu_windows: bool,
    pub idle_bt: u16,
    pub theme: usize,
    pub readings: bool,
    pub preview: bool,
    pub diagram: bool,
    pub notify: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            calibration: Default::default(),
            links: Default::default(),
            monitor: false,
            nav: false,
            minimized: false,
            dsu_windows: false,
            idle_bt: 0,
            theme: 0,
            readings: true,
            preview: true,
            diagram: true,
            notify: false,
        }
    }
}
impl Preferences {
    fn path() -> io::Result<PathBuf> {
        Ok(Bank::path()?.with_file_name("interface.json"))
    }
    pub fn load() -> Self {
        Self::path()
            .and_then(fs::read)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    fn store(&self) -> io::Result<()> {
        self.store_to(Self::path()?)
    }
    fn store_to(&self, path: PathBuf) -> io::Result<()> {
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
        let mut f = fs::File::create_new(&tmp)?;
        f.write_all(&serde_json::to_vec(self)?)?;
        f.sync_all()?;
        fs::rename(tmp, path)
    }
}
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if !path.is_absolute() {
        return Err(io::Error::other(
            "Enter a full filename including the folder",
        ));
    }
    let mut out = fs::File::create_new(path)?;
    out.write_all(bytes)?;
    out.sync_all()
}
const LIMIT: u64 = 4_000_000;
fn export_profile(path: &Path, b: &Bank) -> io::Result<()> {
    let data = serde_json::to_vec(b)?;
    if data.len() as u64 > LIMIT || b.conflict().is_some() {
        return Err(io::Error::other(
            "Resolve conflicting actions or reduce the profile below 4 MB",
        ));
    }
    write_new(path, &data)
}
fn import(path: &Path) -> io::Result<Profile> {
    if !path.is_absolute() || !path.is_file() || path.metadata()?.len() > LIMIT {
        return Err(io::Error::other("Choose a DS4Linux profile up to 4 MB"));
    }
    let bank = Bank::load(path)?;
    if bank.list.len() != 1 || bank.conflict().is_some() {
        return Err(io::Error::other(
            "Expected a single conflict-free DS4Linux profile",
        ));
    }
    Ok(bank.list.into_iter().next().unwrap())
}
impl Controls {
    pub fn paint_theme(&mut self, ctx: &Context) {
        let dark = match self.prefs.theme {
            1 => false,
            2 => true,
            _ => ctx.system_theme() == Some(Theme::Dark),
        };
        crate::DARK.set(dark);
        if self.last_dark != Some(dark) {
            self.last_dark = Some(dark);
            let mut v = if dark {
                Visuals::dark()
            } else {
                Visuals::light()
            };
            v.override_text_color = Some(crate::ink());
            v.selection.bg_fill = if dark {
                Color32::from_rgb(39, 74, 108)
            } else {
                Color32::from_rgb(202, 227, 253)
            };
            v.selection.stroke.color = crate::blue();
            v.widgets.inactive.weak_bg_fill = if dark {
                Color32::from_rgb(47, 60, 78)
            } else {
                Color32::from_rgb(231, 237, 244)
            };
            ctx.set_visuals(v)
        }
        self.prefs.readings = self.readings;
        self.prefs.preview = self.preview_enabled;
        if self.prefs != self.last_prefs {
            if let Err(e) = self.prefs.store() {
                self.notice = e.to_string()
            }
            self.last_prefs = self.prefs.clone()
        }
    }
    pub(super) fn manage(&mut self, ui: &mut Ui) {
        let bank = &mut self.bank;
        ui.collapsing("Create from preset", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, title) in [
                    if cfg!(windows) {
                        "Xbox 360"
                    } else {
                        "Standard pad"
                    },
                    "PlayStation",
                    "Gyro mouse",
                    "Driving",
                    "Desktop",
                    "Flick Stick",
                    "Native",
                ]
                .iter()
                .enumerate()
                {
                    if ui.button(*title).clicked() {
                        let mut p = Profile {
                            name: format!("{} {}", title, bank.list.len() + 1),
                            ..Default::default()
                        };
                        match i {
                            0 => p.output_mode = 0,
                            1 => p.output_mode = 1,
                            6 => p.output_mode = 3,
                            2 => {
                                p.actions.pointer = 1;
                                p.actions.gyro = true;
                            }
                            3 => {
                                p.output_mode = 0;
                                p.actions.motion.steering = true;
                            }
                            4 => {
                                p = Profile {
                                    name: p.name,
                                    ..Profile::desktop()
                                }
                            }
                            5 => {
                                p.actions.motion.flick = true;
                                p.actions.gyro = true;
                                p.actions.pointer = 1;
                            }
                            _ => {}
                        }
                        bank.index = bank.list.len();
                        bank.list.push(p);
                    }
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(bank.list.len() > 1, Button::new("Delete profile"))
                .clicked()
            {
                self.delete = Some(bank.index)
            }
            ui.collapsing("Import / export", |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.add(
                        TextEdit::singleline(&mut self.filename)
                            .desired_width(355.)
                            .hint_text("Absolute .json or .xml path"),
                    ).changed(){self.pending_pack.clear();}
                    let path = Path::new(&self.filename);
                    if ui.button("Share layout").on_hover_text("Includes bindings and macros. Excludes device links, calibration, hardware effects and game rules.").clicked(){
 self.notice=share(path,&bank.list[bank.index]).map(|_|"Saved a portable layout".into()).unwrap_or_else(|e|e.to_string());
 }
 if ui.button("Inspect file").clicked(){
 self.pending_pack.clear();
 match inspect(path,&bank.list[bank.index]){
 Ok((items,note))=>{self.pending_pack=items;self.import_notes=note;self.notice="Review the inspection report before importing.".into();}
 Err(e)=>self.notice=e.to_string()
 }
 }
 if !self.pending_pack.is_empty(){
 ui.label(format!("{} reviewed drafts • includes mappings and possible macros",self.pending_pack.len()));
 if ui.button("Append reviewed drafts as Native").clicked(){
 bank.index=bank.list.len();bank.list.append(&mut self.pending_pack);self.notice="Added inactive drafts. Review each mapping and select output before saving.".into();
 }
 if ui.button("Discard drafts").clicked(){self.pending_pack.clear();}
 }
 if ui.button("Share tuning").on_hover_text("Save just stick and trigger settings to a new file").clicked(){
 let b=Bank{index:0,list:vec![tuning_only(&bank.list[bank.index])]};
 self.notice=export_profile(path,&b).map(|_|"Tuning saved without bindings or device settings".into()).unwrap_or_else(|e|e.to_string());
 }
 if ui.button("Import tuning only").on_hover_text("Create an inactive draft. Discard buttons, macros, rules, identity and hardware effects.").clicked(){
 match import(path){Ok(p)=>{bank.index=bank.list.len();bank.list.push(tuning_only(&p));self.notice="Tuning imported. Choose a virtual output after reviewing the draft.".into();},Err(e)=>self.notice=e.to_string()}
 }
 if ui.button("Export").clicked() {
                        let b = Bank {
                            index: 0,
                            list: vec![bank.list[bank.index].clone()],
                        };
                        self.notice = match export_profile(path, &b) {
                            Ok(()) => "Exported profile".into(),
                            Err(e) => e.to_string(),
                        }
                    }
                    if ui.button("Import").clicked() {
                        if path
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("xml"))
                        {
                            match crate::migrate::load(path) {
                                Ok((p, n)) => {
                                    bank.index = bank.list.len();
                                    bank.list.push(p);
                                    self.import_notes = n;
                                    self.notice = "XML loaded • review import details".into()
                                }
                                Err(e) => self.notice = e.to_string(),
                            }
                            return;
                        }
                        match import(path) {
                            Ok(mut p) => {
                                p.uid.clear();
                                p.actions.game.clear();
                                bank.index = bank.list.len();
                                bank.list.push(p);
                                self.notice =
                                    "Imported. Review controls before starting. Game rules cleared."
                                        .into()
                            }
                            Err(e) => self.notice = e.to_string(),
                        }
                    }
                });
            });
        });
        if let Some(i) = self.delete {
            if i >= bank.list.len() {
                self.delete = None;
                return;
            }
            Modal::new(Id::new("delete")).show(ui.ctx(), |ui| {
                ui.label(format!("Delete {}?", bank.list[i].name));
                ui.horizontal(|ui| {
                    if ui.button("Delete").clicked() {
                        bank.list.remove(i);
                        bank.index = i.min(bank.list.len() - 1);
                        self.delete = None
                    }
                    if ui.button("Cancel").clicked() {
                        self.delete = None
                    }
                });
            });
        }
    }
    pub(super) fn diagram(&mut self, ui: &mut Ui) {
        if !self.prefs.diagram {
            return;
        }
        let f = self.latest;
        let (area, paint) = ui.allocate_painter(vec2(ui.available_width(), 342.), Sense::hover());
        let at = |x: f32, y: f32| area.rect.center() + vec2(x, y + 10.);
        let back = crate::line();
        let edge = crate::card_color();
        paint.rect_filled(
            Rect::from_center_size(at(0., -47.), vec2(310., 176.)),
            25.,
            back,
        );
        for s in [-1., 1.] {
            let poly = |points: &[(f32, f32)], color| {
                paint.add(Shape::convex_polygon(
                    {
                        let mut v: Vec<_> = points.iter().map(|&(x, y)| at(s * x, y)).collect();
                        if s < 0. {
                            v.reverse()
                        }
                        v
                    },
                    color,
                    Stroke::NONE,
                ));
            };
            poly(
                &[
                    (84., -104.),
                    (120., -134.),
                    (174., -134.),
                    (188., -121.),
                    (201., -95.),
                    (217., -45.),
                    (233., 10.),
                    (241., 53.),
                    (243., 86.),
                    (241., 111.),
                    (237., 126.),
                    (230., 138.),
                    (219., 147.),
                    (205., 151.),
                    (191., 151.),
                    (177., 147.),
                    (165., 138.),
                    (153., 122.),
                    (143., 102.),
                    (119., 41.),
                    (84., -56.),
                ],
                back,
            );
            poly(
                &[
                    (243., 78.),
                    (241., 111.),
                    (237., 126.),
                    (230., 138.),
                    (219., 147.),
                    (205., 151.),
                    (191., 151.),
                    (177., 147.),
                    (165., 138.),
                    (153., 122.),
                    (143., 102.),
                ],
                Color32::from_black_alpha(38),
            );
            paint.circle_filled(at(s * 74., 6.), 46., back);
            paint.circle_stroke(at(s * 74., 6.), 36., Stroke::new(2_f32, edge));
            paint.circle_stroke(at(s * 147., -60.), 56., Stroke::new(2_f32, edge));
            paint.text(
                at(s * 96., -125.),
                Align2::CENTER_CENTER,
                if s < 0. { "SHARE" } else { "OPTIONS" },
                FontId::proportional(9.),
                crate::ink(),
            );
        }
        for row in 0..3 {
            for col in -2..=2 {
                paint.circle_filled(at(col as f32 * 6., -34. + row as f32 * 5.), 1.7, edge);
            }
        }
        let nodes = PAD_NODES;
        let mut pick = None;
        for (i, (x, y, name)) in nodes.iter().enumerate() {
            let center = at(*x as f32, *y as f32);
            let size = pad_size(i);
            let rect = Rect::from_center_size(center, size);
            let r = ui.interact(rect, ui.id().with(("pad", i)), Sense::click());
            let held = if i < 14 {
                f.buttons & (1 << i) != 0
            } else {
                let n = (i - 14) * 2;
                [n, (n + 1) % 8, (n + 7) % 8]
                    .iter()
                    .any(|j| f.buttons & (1 << (14 + j)) != 0)
            };
            let tint = if held {
                crate::mint()
            } else if r.hovered() || self.pick == Some(i) {
                crate::blue()
            } else {
                crate::card_color()
            };
            paint.rect_filled(
                rect,
                if i >= 13 || (4..=7).contains(&i) {
                    6.
                } else {
                    30.
                },
                tint,
            );
            let fg = if tint == crate::card_color() {
                crate::ink()
            } else {
                crate::bg()
            };
            if i >= 14 {
                let v = [Vec2::UP, Vec2::RIGHT, Vec2::DOWN, Vec2::LEFT][i - 14];
                let ortho = vec2(-v.y, v.x);
                paint.add(Shape::convex_polygon(
                    vec![
                        center + v * 6.,
                        center - v * 4. + ortho * 6.,
                        center - v * 4. - ortho * 6.,
                    ],
                    fg,
                    Stroke::NONE,
                ));
            }
            if i < 4 {
                let color = if tint != edge {
                    fg
                } else {
                    crate::shade(
                        [[172, 38, 112], [26, 92, 179], [194, 44, 48], [0, 115, 86]][i],
                        [
                            [249, 136, 196],
                            [121, 187, 255],
                            [255, 130, 131],
                            [75, 224, 183],
                        ][i],
                    )
                };
                let pen = Stroke::new(2_f32, color);
                let pos = |x, y| center + vec2(x, y);
                match i {
                    0 => {
                        paint.rect_stroke(rect.shrink(8.5), 1., pen, StrokeKind::Middle);
                    }
                    1 => {
                        for d in [-7., 7.] {
                            paint.line_segment([pos(-7., d), pos(7., -d)], pen);
                        }
                    }
                    2 => {
                        paint.circle_stroke(center, 8., pen);
                    }
                    _ => {
                        paint.add(Shape::closed_line(
                            vec![pos(0., -8.), pos(9., 7.), pos(-9., 7.)],
                            pen,
                        ));
                    }
                }
            }
            if i == 13 {
                paint.line_segment(
                    [center + vec2(-57., -36.), center + vec2(57., -36.)],
                    Stroke::new(3_f32, {
                        let p = &self.bank.list[self.current()];
                        let c = self
                            .worker
                            .as_ref()
                            .and_then(|w| w.stats.lock().ok()?.color)
                            .or_else(|| {
                                p.lighting
                                    .color(p.rgb, ui.input(|i| i.time as f32), self.scope.sim)
                            })
                            .unwrap_or(p.rgb);
                        Color32::from_rgb(c[0], c[1], c[2])
                    }),
                );
            }
            paint.text(
                center,
                Align2::CENTER_CENTER,
                if i == 10 || i == 11 { "" } else { *name },
                FontId::proportional(12.),
                fg,
            );
            if i == 10 || i == 11 {
                let n = (i - 10) * 2;
                paint.circle_filled(
                    center
                        + vec2(
                            (f.axis[n] as f32 - 128.) / 6.,
                            (f.axis[n + 1] as f32 - 128.) / 6.,
                        ),
                    3.,
                    crate::blue(),
                );
            }
            if i == 13 {
                for (x, y) in f.touch.into_iter().flatten() {
                    paint.circle_filled(
                        rect.min
                            + vec2(
                                x as f32 / 1920. * rect.width(),
                                y as f32 / 942. * rect.height(),
                            ),
                        4.,
                        crate::mint(),
                    );
                }
            }
            if r.clicked() {
                pick = Some(i)
            }
            r.on_hover_text(format!(
                "{} to {}",
                SRC[i],
                DEST[self.bank.list[self.current()].map[i]]
            ));
        }
        if let Some(i) = pick {
            self.pick = Some(i)
        }
        if let Some(i) = self.pick {
            let idx = self.current();
            let dest = &mut self.bank.list[idx].map[i];
            ui.horizontal(|ui| {
                ui.label(SRC[i]);
                ui.add_enabled_ui(self.worker.is_none(), |ui| {
                    ComboBox::from_id_salt("quick")
                        .selected_text(DEST[*dest])
                        .show_ui(ui, |ui| {
                            for (j, k) in DEST.iter().enumerate() {
                                ui.selectable_value(dest, j, *k);
                            }
                        });
                });
                if ui.button("Done").clicked() {
                    self.pick = None
                }
            });
        }
    }
    pub(super) fn log_tools(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Filter");
            ui.text_edit_singleline(&mut self.filter);
            if ui.button("Export visible log").clicked() {
                let path = Bank::path().map(|p| {
                    p.with_file_name(format!(
                        "session-{}.txt",
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs()
                    ))
                });
                self.notice = match path.and_then(|p| {
                    fs::create_dir_all(p.parent().unwrap())?;
                    write_new(&p, self.visible().join("\n").as_bytes())?;
                    Ok(p)
                }) {
                    Ok(p) => p.display().to_string(),
                    Err(e) => e.to_string(),
                }
            }
        });
        for line in self.visible() {
            ui.monospace(line);
        }
    }
    fn visible(&self) -> Vec<&str> {
        let q = self.filter.to_lowercase();
        self.log
            .iter()
            .filter(|l| l.to_lowercase().contains(&q))
            .map(String::as_str)
            .collect()
    }
}
#[test]
fn roundtrip() {
    let path = std::env::temp_dir().join(format!("ds4linux-export-{}.json", std::process::id()));
    let b = Bank {
        list: vec![Profile::default()],
        index: 0,
    };
    write_new(&path, &serde_json::to_vec(&b).unwrap()).unwrap();
    assert_eq!(import(&path).unwrap(), b.list[0]);
    assert!(write_new(&path, b"").is_err());
    fs::remove_file(path).unwrap();
}
const PAD_NODES: [(i32, i32, &str); 18] = [
    (113, -60, ""),
    (147, -26, ""),
    (181, -60, ""),
    (147, -94, ""),
    (-147, -135, "L1"),
    (147, -135, "R1"),
    (-147, -160, "L2"),
    (147, -160, "R2"),
    (-96, -103, ""),
    (96, -103, ""),
    (-74, 6, "L3"),
    (74, 6, "R3"),
    (0, 11, "PS"),
    (0, -89, "Touchpad"),
    (-147, -89, ""),
    (-118, -60, ""),
    (-147, -31, ""),
    (-176, -60, ""),
];
fn pad_size(i: usize) -> Vec2 {
    match i {
        13 => vec2(152., 86.),
        8 | 9 => vec2(18., 27.),
        10 | 11 => Vec2::splat(56.),
        4..=7 => vec2(54., 21.),
        14.. => Vec2::splat(26.),
        _ => Vec2::splat(31.),
    }
}
#[test]
fn diagram_hits() {
    for (i, &(x, y, _)) in PAD_NODES.iter().enumerate() {
        let rect = Rect::from_center_size(pos2(x as f32, y as f32), pad_size(i));
        assert!(rect.top() >= -181. && rect.bottom() <= 161.);
        for (j, &(a, b, _)) in PAD_NODES.iter().enumerate().take(i) {
            assert!(
                !rect.intersects(Rect::from_center_size(
                    pos2(a as f32, b as f32),
                    pad_size(j)
                )),
                "{i} overlaps {j}"
            );
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Backup {
    format: String,
    bank: Bank,
    settings: Preferences,
    devices: bool,
}
impl Backup {
    fn encode(bank: &Bank, prefs: &Preferences, devices: bool) -> io::Result<Vec<u8>> {
        let mut settings = prefs.clone();
        if !devices {
            settings.links.clear();
            settings.calibration.clear();
        }
        let data = serde_json::to_vec(&Self {
            format: "DS4Linux/1".into(),
            bank: bank.clone(),
            settings,
            devices,
        })?;
        Self::decode(&data)?;
        Ok(data)
    }
    fn decode(data: &[u8]) -> io::Result<Self> {
        if data.len() > 32_000_000 {
            return Err(io::Error::other("Backup exceeds 32 MB"));
        }
        let mut b: Self = serde_json::from_slice(data)?;
        b.bank = Bank::checked(b.bank)?;
        let s = &b.settings;
        if b.format != "DS4Linux/1"
            || b.bank.conflict().is_some()
            || s.theme > 2
            || s.idle_bt > 120
            || s.calibration.values().any(|(c, b, r)| {
                c.iter().any(|x| x.unsigned_abs() > 24)
                    || b.iter().chain([r]).any(|x| x.unsigned_abs() > 100)
            })
        {
            return Err(io::Error::other("Invalid or conflicting backup"));
        }
        Ok(b)
    }
    fn read(path: &Path) -> io::Result<Self> {
        use std::io::Read;
        if !path.is_absolute() || !path.is_file() {
            return Err(io::Error::other("Choose an absolute backup filename"));
        }
        let mut data = vec![];
        fs::File::open(path)?
            .take(32_000_001)
            .read_to_end(&mut data)?;
        Self::decode(&data)
    }
    fn restore(self, old: &Bank, prefs: &Preferences) -> io::Result<Self> {
        self.restore_to(old, prefs, Bank::path()?)
    }
    fn restore_to(mut self, old: &Bank, prefs: &Preferences, path: PathBuf) -> io::Result<Self> {
        let recovery = path.with_extension(format!(
            "before-{}.json",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        ));
        fs::create_dir_all(path.parent().unwrap())?;
        write_new(&recovery, &Self::encode(old, prefs, true)?)?;
        self.settings.monitor = prefs.monitor;
        if !self.devices {
            self.settings.calibration.clone_from(&prefs.calibration);
            self.settings.links.clone_from(&prefs.links);
        }
        self.bank.save(&path)?;
        if let Err(e) = self
            .settings
            .store_to(path.with_file_name("interface.json"))
        {
            old.save(&path)?;
            return Err(e);
        }
        Ok(self)
    }
}
impl Controls {
    pub(super) fn backups(&mut self, ui: &mut Ui, idle: bool) {
        ui.collapsing("Portable backup and restore",|ui|{
 ui.label("Includes all profiles, macros, game rules and interface settings. Use trusted backups only. Login launch is separate.");
 ui.checkbox(&mut self.devices,"Include controller IDs, profile links and remembered calibration");
 if ui.text_edit_singleline(&mut self.filename).changed(){self.snapshot=None;}
 ui.label("Enter a full filename. Save edits and stop all outputs before restoring.");
 let path=Path::new(&self.filename);
 if ui.add_enabled(idle,Button::new("Write new backup")).clicked(){
 self.notice=Backup::encode(&self.bank,&self.prefs,self.devices).and_then(|b|write_new(path,&b)).map(|_|"Backup written".into()).unwrap_or_else(|e|e.to_string());}
 ui.add_enabled_ui(idle&&self.bank==self.saved,|ui|{
 if ui.button("Inspect backup").clicked(){self.snapshot=Backup::read(path).map_err(|e|self.notice=e.to_string()).ok();}
 if let Some(b)=&self.snapshot{
 ui.label(format!("Replace profiles and preferences • {} profiles • {} controller links",b.bank.list.len(),b.settings.links.len()));
 ui.label(if b.devices{"Replace device settings"}else{"Keep local device settings"});
 for p in &b.bank.list{ui.label(format!("{} • {}",p.name,p.actions.game));}
 if ui.button("Create recovery copy and restore").clicked(){
 match self.snapshot.take().unwrap().restore(&self.bank,&self.prefs){
 Ok(b)=>{self.bank=b.bank;self.saved=self.bank.clone();self.prefs=b.settings;self.readings=self.prefs.readings;self.preview_enabled=self.prefs.preview;self.last_prefs=self.prefs.clone();self.active=None;self.delete=None;self.pick=None;self.restore_at=None;self.notice="Restored. Recovery copy saved beside profiles.json.".into();}
 Err(e)=>self.notice=e.to_string()}
 }
 if ui.button("Discard preview").clicked(){self.snapshot=None;}
 }
 });
 });
    }
}
#[test]
fn backup_privacy_and_validation() {
    let mut prefs = Preferences::default();
    prefs.links.insert("secret-controller".into(), "a".into());
    let bank = Bank {
        index: 0,
        list: vec![Profile::desktop()],
    };
    for devices in [true, false] {
        let bytes = Backup::encode(&bank, &prefs, devices).unwrap();
        let mut b = Backup::decode(&bytes).unwrap();
        assert_eq!(b.settings.links.len(), usize::from(devices));
        assert!(bank == b.bank);
        b.bank.index = 2;
        assert!(Backup::decode(&serde_json::to_vec(&b).unwrap()).is_err());
    }
}

fn tuning_only(src: &Profile) -> Profile {
    let t = &src.tuning;
    Profile {
        name: "Shared tuning".into(),
        output_mode: 3,
        grab: false,
        zone: src.zone,
        curves: src.curves,
        flip: src.flip,
        flip_x: src.flip_x,
        swap: src.swap,
        tuning: crate::tuning::Tuning {
            precise: t.precise.clone(),
            anti: t.anti,
            max: t.max,
            snap: t.snap,
            custom: t.custom,
            points: t.points,
            trigger_min: t.trigger_min,
            trigger_max: t.trigger_max,
            trigger_curve: t.trigger_curve,
            threshold: t.threshold,
            debounce: t.debounce,
            ..crate::tuning::Tuning::current()
        },
        ..Profile::default()
    }
}
#[test]
fn sharing_discards_actions() {
    let mut p = Profile::desktop();
    p.actions.game = "private".into();
    p.tuning.outer = [25, 26];
    p.force = [80, 90];
    p.uid = "id".into();
    p.zone = [5, 6];
    let q = tuning_only(&p);
    assert_eq!(q.zone, p.zone);
    assert_eq!(q.output_mode, 3);
    assert!(!q.grab);
    assert_eq!(q.tuning.outer, [17; 2]);
    assert_eq!(q.actions, Default::default());
    assert_eq!(q.map, Profile::default().map);
    assert_eq!(q.force, [0; 2]);
    assert!(q.uid.is_empty());
}

#[test]
fn restore_recovery_and_rollback() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("ds4-restore-{}", std::process::id()));
    fs::create_dir(&root)?;
    let old = Bank {
        list: vec![Profile::desktop()],
        index: 0,
    };
    let new = Bank {
        list: vec![Profile::default()],
        index: 0,
    };
    let mut prefs = Preferences {
        monitor: true,
        ..Default::default()
    };
    prefs.links.insert("test".into(), "local".into());
    for fail in [true, false] {
        let dir = root.join(fail.to_string());
        let dest = dir.join("profiles.json");
        old.save(&dest)?;
        if fail {
            fs::create_dir(dir.join("interface.json"))?;
        }
        let result = Backup::decode(&Backup::encode(&new, &Preferences::default(), false)?)?
            .restore_to(&old, &prefs, dest.clone());
        assert_eq!(result.is_err(), fail);
        assert!(Bank::load(&dest)? == if fail { old.clone() } else { new.clone() });
        if !fail {
            let p = result?.settings;
            assert!(p.monitor);
            assert_eq!(prefs.links, p.links);
        }
        let backup = fs::read_dir(&dir)?
            .flatten()
            .find(|e| e.file_name().to_string_lossy().contains("before-"))
            .unwrap();
        assert!(Backup::read(&backup.path())?.bank == old);
    }
    fs::remove_dir_all(root)
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LayoutFile {
    ds4linux_layout: u16,
    profile: Profile,
}
fn portable(mut p: Profile) -> Profile {
    p.uid.clear();
    p.actions.game.clear();
    p.actions.temporary.clear();
    p.actions.player = 0;
    p.actions.foreground = false;
    p.center = [0; 4];
    p.actions.bias = [0; 2];
    p.actions.roll_bias = 0;
    p.output_mode = 3;
    p.force = [0; 2];
    p.waveform = 0;
    p.tactile = false;
    p.grab = false;
    p.join = false;
    p.persistent = false;
    p.reserve = false;
    p.lighting = Default::default();
    p.gain = [0; 2];
    p.native_click = false;
    for s in &mut p.actions.sequences {
        for step in &mut s.steps {
            step.rumble = [0; 2];
            step.led = None;
        }
    }
    p
}
fn share(path: &Path, p: &Profile) -> io::Result<()> {
    let profile = portable(p.clone());
    let b = Bank::checked(Bank {
        list: vec![profile.clone()],
        index: 0,
    })?;
    let bytes = serde_json::to_vec_pretty(&LayoutFile {
        ds4linux_layout: 1,
        profile,
    })?;
    if b.conflict().is_some() || bytes.len() as u64 > LIMIT {
        return Err(io::Error::other(
            "Check profile conflicts and 4 MB size limit",
        ));
    }
    write_new(path, &bytes)
}
pub(super) fn inspect(path: &Path, current: &Profile) -> io::Result<(Vec<Profile>, String)> {
    if !path.is_absolute() || !path.is_file() || path.metadata()?.len() > LIMIT {
        return Err(io::Error::other(
            "Choose an absolute profile path up to 4 MB",
        ));
    }
    let mut report = String::from(
        "Review bindings before using a mapped output. Imported drafts start in Native mode.\n",
    );
    let bank = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("xml"))
    {
        let (p, notes) = crate::migrate::load(path)?;
        report.push_str(&notes);
        Bank {
            index: 0,
            list: vec![p],
        }
    } else {
        let json: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
        if json.get("ds4linux_layout").is_some() {
            let file: LayoutFile = serde_json::from_value(json)?;
            if file.ds4linux_layout != 1 {
                return Err(io::Error::other("Unsupported layout version"));
            }
            Bank {
                index: 0,
                list: vec![file.profile],
            }
        } else {
            serde_json::from_value(json)?
        }
    };
    let b = Bank::checked(bank)?;
    if let Some(e) = b.conflict() {
        return Err(io::Error::other(e));
    }
    let base = serde_json::to_value(current)?;
    let mut drafts = vec![];
    for p in b.list {
        let mut p = portable(p);
        let value = serde_json::to_value(&p)?;
        let changes = value
            .as_object()
            .unwrap()
            .iter()
            .filter(|(k, v)| base[*k] != **v)
            .map(|(k, _)| k.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        report.push_str(&format!(
            "\n{} • {} macros\nChanged fields compared with {} — {}\n",
            p.name,
            p.actions.sequences.len(),
            current.name,
            changes
        ));
        for (i, k) in p.map.iter().enumerate() {
            if current.map[i] != *k {
                report.push_str(&format!(
                    "{} — {} → {}\n",
                    crate::bridge::SRC[i],
                    crate::bridge::DEST[current.map[i]],
                    crate::bridge::DEST[*k]
                ));
            }
        }
        p.name = format!("{} (draft)", p.name);
        p.ensure_id();
        drafts.push(p);
    }
    Ok((drafts, report))
}
#[test]
fn share_review() {
    let p = Profile {
        uid: "secret".into(),
        force: [30, 30],
        waveform: 40,
        center: [2; 4],
        ..Default::default()
    };
    let path = std::env::temp_dir().join(format!("ds4linux-share-{}.json", std::process::id()));
    share(&path, &p).unwrap();
    assert!(share(&path, &p).is_err());
    let (profiles, _) = inspect(&path, &p).unwrap();
    let q = &profiles[0];
    assert_ne!(q.uid, p.uid);
    assert_eq!(
        (q.output_mode, q.waveform, q.force, q.center),
        (3, 0, [0; 2], [0; 4])
    );
    let s = fs::read_to_string(&path).unwrap();
    assert!(!s.contains("secret"));
    fs::write(&path, s.replace("layout\": 1", "layout\": 2")).unwrap();
    assert!(inspect(&path, &p).is_err());
    fs::remove_file(path).unwrap();
}
