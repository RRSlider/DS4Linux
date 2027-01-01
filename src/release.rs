use std::{io, process::Command, thread};
pub const PAGE: &str = "https://github.com/RRSlider/DS4Linux/releases/latest";
fn version(s: &str) -> Option<[u32; 3]> {
    s.trim_start_matches('v')
        .split('.')
        .map(str::parse)
        .collect::<Result<Vec<_>, _>>()
        .ok()?
        .try_into()
        .ok()
}
fn check() -> io::Result<String> {
    let out = Command::new("curl")
        .args([
            "-q",
            "-fsS",
            "--max-time",
            "10",
            "--max-filesize",
            "524288",
            "https://api.github.com/repos/RRSlider/DS4Linux/releases/latest",
        ])
        .output()?;
    if !out.status.success() {
        return Err(io::Error::other("GitHub release lookup failed"));
    }
    let json: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    let tag = json["tag_name"].as_str().unwrap_or_default();
    let latest = version(tag).ok_or(io::Error::other("Unknown release format"))?;
    Ok(if Some(latest) > version(env!("CARGO_PKG_VERSION")) {
        format!("{tag} available. Open releases to download.")
    } else {
        format!("Up to date. Latest release is {tag}.")
    })
}
#[derive(Default)]
pub struct Updates(Option<thread::JoinHandle<io::Result<String>>>, String);
impl Updates {
    pub fn show(&mut self, ui: &mut eframe::egui::Ui) {
        if self.0.as_ref().is_some_and(|h| h.is_finished()) {
            self.1 = self
                .0
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("Check failed")))
                .unwrap_or_else(|e| e.to_string());
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.0.is_none(),
                    eframe::egui::Button::new("Check for updates"),
                )
                .clicked()
            {
                self.1 = "Checking GitHub…".into();
                self.0 = Some(thread::spawn(check));
            }
            ui.hyperlink_to("Open releases", PAGE);
            ui.label(&self.1);
        });
    }
}
#[test]
fn ordering() {
    assert!(version("v1.10.0") > version("1.9.9"));
    assert_eq!(version("v1.0.0-rc"), None);
}
#[test]
#[ignore]
fn online_release() {
    println!("{}", check().unwrap())
}
