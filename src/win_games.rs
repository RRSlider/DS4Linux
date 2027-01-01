use crate::bridge::Profile;
use std::collections::HashSet;
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    System::Diagnostics::ToolHelp::*,
    UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId},
};
fn processes() -> (HashSet<String>, HashSet<String>) {
    let mut all = HashSet::new();
    let mut active = HashSet::new();
    // Toolhelp writes into an initialized fixed-size entry. The snapshot is owned here.
    unsafe {
        let mut pid = 0;
        let w = GetForegroundWindow();
        GetWindowThreadProcessId(w, &mut pid);
        let mut title = [0u16; 1024];
        let n = GetWindowTextW(w, title.as_mut_ptr(), 1024);
        if n > 0 {
            active.insert(format!(
                "\0{}",
                String::from_utf16_lossy(&title[..n as usize]).to_lowercase()
            ));
        }
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if h != INVALID_HANDLE_VALUE {
            let mut p = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut ok = Process32FirstW(h, &mut p);
            while ok != 0 {
                let end = p
                    .szExeFile
                    .iter()
                    .position(|&x| x == 0)
                    .unwrap_or(p.szExeFile.len());
                let name = String::from_utf16_lossy(&p.szExeFile[..end]).to_lowercase();
                if pid == p.th32ProcessID {
                    active.insert(name.clone());
                }
                all.insert(name);
                ok = Process32NextW(h, &mut p);
            }
            CloseHandle(h);
        }
    }
    (all, active)
}
#[cfg(test)]
pub fn running() -> HashSet<String> {
    processes().0
}
pub fn match_running(list: &[Profile], fallback: usize) -> usize {
    let (all, active) = processes();
    let hit = crate::actions::choose(list, &active, usize::MAX);
    if hit != usize::MAX {
        return hit;
    }
    list.iter()
        .position(|p| {
            !p.actions.foreground
                && p.actions
                    .game
                    .split(',')
                    .any(|s| all.contains(&s.trim().to_lowercase()))
        })
        .unwrap_or(fallback)
}

#[test]
fn executable_rule_selects_this_process() {
    let name = std::env::current_exe()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_uppercase();
    let mut profile = Profile::default();
    profile.actions.game = name;
    assert_eq!(match_running(&[profile], 1), 0);
}
