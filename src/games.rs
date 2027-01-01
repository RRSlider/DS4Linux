use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU32, Ordering},
};
static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FOCUS: AtomicU32 = AtomicU32::new(0);
static TITLE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
struct Feed;
#[zbus::interface(name = "org.ds4linux.Focus")]
impl Feed {
    fn changed(&self, pid: String, caption: String) {
        *TITLE.lock().unwrap() = caption.to_lowercase();
        READY.store(true, Ordering::Release);
        FOCUS.store(pid.parse().unwrap_or(0), Ordering::Relaxed);
    }
}
pub struct Helper {
    _bus: zbus::blocking::Connection,
    script: PathBuf,
    tags: Vec<String>,
}
fn kwin(args: &[&str]) -> Result<String, String> {
    let o = Command::new("/usr/bin/qdbus6")
        .arg("org.kde.KWin")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().into())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).into())
    }
}
impl Helper {
    pub fn run() -> Result<Self, String> {
        READY.store(false, Ordering::Release);
        let tag = format!("ds4linux_{}", std::process::id());
        let name = format!("org.ds4linux.{tag}");
        let bus = zbus::blocking::connection::Builder::session()
            .and_then(|b| b.name(name.as_str()))
            .and_then(|b| b.serve_at("/Focus", Feed))
            .and_then(|b| b.build())
            .map_err(|e| e.to_string())?;
        let script =
            PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("Missing session directory")?)
                .join(format!("{tag}.js"));

        let body = format!(
            r#"function report() {{ var w=workspace.activeWindow; callDBus("{name}","/Focus","org.ds4linux.Focus","Changed",String(w?w.pid:0),String(w?w.caption:"")); }} var prev=null; function watch() {{ if(prev) prev.captionChanged.disconnect(report); prev=workspace.activeWindow; if(prev) prev.captionChanged.connect(report); report(); }} watch(); workspace.windowActivated.connect(watch);"#
        );
        fs::write(&script, body).map_err(|e| e.to_string())?;
        let mut helper = Self {
            _bus: bus,
            script,
            tags: vec![],
        };
        // KWin sometimes reuses a numeric ID still occupied by another script.
        // Never run or stop a pre-existing object. Release only our own named registrations.
        let mut started = false;
        for index in 0..8 {
            let before = kwin(&[])?;
            let label = format!("{tag}_{index}");
            let id = kwin(&[
                "/Scripting",
                "org.kde.kwin.Scripting.loadScript",
                helper.script.to_str().unwrap_or(""),
                &label,
            ])?
            .parse::<u32>()
            .map_err(|_| "KWin declined script")?;
            helper.tags.push(label);
            let object = format!("/Scripting/Script{id}");
            if before.lines().any(|v| v.trim() == object) {
                continue;
            }
            kwin(&[&object, "org.kde.kwin.Script.run"])?;
            started = true;
            break;
        }
        if !started {
            return Err("No KWin focus response. All script slots busy.".into());
        }
        for _ in 0..50 {
            if READY.load(Ordering::Acquire) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if !READY.load(Ordering::Acquire) {
            return Err("No KWin focus response. Using process rules instead.".into());
        }
        Ok(helper)
    }
}
impl Drop for Helper {
    fn drop(&mut self) {
        for tag in self.tags.iter().rev() {
            let _ = kwin(&["/Scripting", "org.kde.kwin.Scripting.unloadScript", tag]);
        }
        let _ = fs::remove_file(&self.script);
        READY.store(false, Ordering::Release);
        FOCUS.store(0, Ordering::Relaxed);
    }
}
pub fn focus() -> Option<HashSet<String>> {
    let pid = FOCUS.load(Ordering::Relaxed);
    if pid == 0 {
        return READY.load(Ordering::Acquire).then(HashSet::new);
    }
    let mut out = HashSet::new();
    process(&PathBuf::from(format!("/proc/{pid}")), &mut out);
    out.insert(format!("\0{}", TITLE.lock().unwrap()));
    Some(out)
}
fn vdf<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let mut parts = line.split('"');
    if parts.nth(1)?.eq_ignore_ascii_case(key) {
        parts.nth(1)
    } else {
        None
    }
}
pub fn steam() -> Vec<(String, String)> {
    let Some(home) = std::env::var_os("HOME") else {
        return vec![];
    };
    let mut roots = HashSet::new();
    for dir in [
        ".steam/steam",
        ".local/share/Steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ] {
        let root = PathBuf::from(&home).join(dir);
        if let Ok(data) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            for l in data.lines() {
                if let Some(path) = vdf(l, "path") {
                    roots.insert(PathBuf::from(path));
                }
            }
        }
        roots.insert(root);
    }
    let mut games = vec![];
    let mut dirs = std::collections::HashMap::new();
    for root in roots {
        if let Ok(files) = fs::read_dir(root.join("steamapps")) {
            for file in files.flatten() {
                let n = file.file_name();
                let Some(id) = n
                    .to_str()
                    .and_then(|s| s.strip_prefix("appmanifest_"))
                    .and_then(|s| s.strip_suffix(".acf"))
                    .and_then(|s| s.parse::<u32>().ok())
                else {
                    continue;
                };
                if let Ok(data) = fs::read_to_string(file.path()) {
                    if let Some(name) = data.lines().find_map(|l| vdf(l, "name")) {
                        if let Some(folder) = data.lines().find_map(|l| vdf(l, "installdir")) {
                            dirs.insert(folder.to_lowercase(), id);
                        }
                        games.push((name.to_owned(), format!("steam:{id}")))
                    }
                }
            }
        }
    }
    *LIBRARY.write().unwrap() = dirs;
    games.sort();
    games.dedup();
    games
}
static LIBRARY: std::sync::LazyLock<std::sync::RwLock<std::collections::HashMap<String, u32>>> =
    std::sync::LazyLock::new(Default::default);
fn add_path(p: &str, out: &mut HashSet<String>) {
    let p = p.replace('\\', "/").to_lowercase();
    if let Some(game) = p
        .split_once("/steamapps/common/")
        .and_then(|(_, s)| s.split('/').next())
    {
        if let Some(id) = LIBRARY.read().unwrap().get(game) {
            out.insert(format!("steam:{id}"));
        }
    }
    if let Some(t) = p
        .split("/compatdata/")
        .nth(1)
        .and_then(|s| s.split('/').next())
        .and_then(|s| s.parse::<u32>().ok())
    {
        out.insert(format!("steam:{t}"));
    }
    if let Some(name) = p.rsplit('/').next() {
        if name.ends_with(".exe") || name.ends_with("_libretro.so") {
            out.insert(name.to_owned());
        }
    }
}
pub fn process(dir: &Path, out: &mut HashSet<String>) {
    if !dir
        .metadata()
        .is_ok_and(|m| std::os::unix::fs::MetadataExt::uid(&m) == unsafe { libc::getuid() })
    {
        return;
    }
    let Ok(comm) = fs::read_to_string(dir.join("comm")) else {
        return;
    };
    let name = comm.trim().to_lowercase();
    out.insert(name.clone());
    if let Ok(exe) = fs::read_link(dir.join("exe")) {
        add_path(&exe.to_string_lossy(), out);
        out.insert(exe.to_string_lossy().to_lowercase());
        if let Some(n) = exe.file_name() {
            out.insert(n.to_string_lossy().to_lowercase());
        }
    }
    if let Ok(group) = fs::read_to_string(dir.join("cgroup")) {
        for s in group.split("steam-").skip(1) {
            if let Ok(n) = s
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .unwrap_or("")
                .parse::<u32>()
            {
                out.insert(format!("steam:{n}"));
            }
        }
    }
    if name.contains("wine")
        || name.ends_with(".exe")
        || name.contains("proton")
        || name.contains("retroarch")
        || name == "python3"
    {
        if let Ok(args) = fs::read(dir.join("cmdline")) {
            for a in args.split(|b| *b == 0).take(12) {
                let arg = String::from_utf8_lossy(a);
                if name != "python3" || arg.contains("/Proton") {
                    add_path(&arg, out);
                }
            }
        }
    }
    if let Ok(cwd) = fs::read_link(dir.join("cwd")) {
        let cwd = cwd.to_string_lossy();
        add_path(&cwd, out);
        if let Some((root, rel)) = cwd.split_once("/steamapps/common/") {
            if let Some(game) = rel.split('/').next() {
                if let Ok(id) = fs::read_to_string(
                    Path::new(root)
                        .join("steamapps/common")
                        .join(game)
                        .join("steam_appid.txt"),
                ) {
                    if let Ok(n) = id.trim().parse::<u32>() {
                        out.insert(format!("steam:{n}"));
                    }
                }
            }
        }
    }
}
#[test]
fn paths() {
    let mut n = HashSet::new();
    add_path("/a/compatdata/111/pfx/Game.EXE", &mut n);
    add_path("/cores/foo_libretro.so", &mut n);
    assert!(n.contains("steam:111") && n.contains("game.exe") && n.contains("foo_libretro.so"));
    assert_eq!(vdf("\t\"name\"   \"Example\"", "name"), Some("Example"))
}
#[test]
#[ignore]
fn installed() {
    let games = steam();
    println!("{} Steam entries", games.len());
    assert!(!games.is_empty());
}
#[test]
#[ignore]
fn kwin_session_or_fallback() {
    match Helper::run() {
        Ok(_h) => {
            assert!(READY.load(Ordering::Acquire));
            println!("KWin callback received");
        }
        Err(e) => {
            println!("{e}");
            assert!(focus().is_none());
            assert!(e.contains("No KWin focus response"))
        }
    }
}
