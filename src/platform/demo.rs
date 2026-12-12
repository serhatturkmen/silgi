//! Windows dışında çalışan demo: arayüzü geliştirmek ve ekran görüntüsü
//! almak için örnek programlar ve sahte kaldırma akışı sunar.

use super::Outcome;
use crate::model::*;
use std::time::Duration;

fn p(name: &str, publisher: &str, version: &str, mb: u64, date: &str, quiet: bool) -> Program {
    Program {
        id: format!("demo|{name}"),
        kind: Kind::Desktop,
        name: name.into(),
        publisher: publisher.into(),
        version: version.into(),
        size_kb: mb * 1024,
        install_date: date.into(),
        install_location: format!(r"C:\Program Files\{name}"),
        uninstall_cmd: format!(r#""C:\Program Files\{name}\uninstall.exe""#),
        quiet_uninstall_cmd: if quiet { "x /S".into() } else { String::new() },
        icon_path: String::new(),
        reg: Some(RegPath { hive: Hive::LocalMachine, wow32: false, path: format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{name}") }),
        package_full_name: String::new(),
    }
}

pub fn list_desktop_programs() -> Vec<Program> {
    let mut v = vec![
        p("7-Zip 24.08 (x64)", "Igor Pavlov", "24.08", 6, "20250312", true),
        p("Audacity 3.6.4", "Audacity Team", "3.6.4", 98, "20241104", false),
        p("Discord", "Discord Inc.", "1.0.9172", 412, "20251022", false),
        p("Docker Desktop", "Docker Inc.", "4.38.0", 3210, "20250201", false),
        p("Git", "The Git Development Community", "2.47.1", 342, "20241130", true),
        p("GIMP 2.10.38", "The GIMP Team", "2.10.38", 486, "20240611", false),
        p("Google Chrome", "Google LLC", "131.0.6778.140", 612, "20251201", false),
        p("HandBrake 1.9.0", "HandBrake Team", "1.9.0", 74, "20250115", false),
        p("JetBrains RubyMine 2024.3", "JetBrains s.r.o.", "243.22562.220", 2870, "20241211", false),
        p("Microsoft Edge", "Microsoft Corporation", "131.0.2903.112", 734, "20251205", false),
        p("Mozilla Firefox (x64 tr)", "Mozilla", "133.0.3", 254, "20251119", true),
        p("Node.js", "Node.js Foundation", "22.12.0", 98, "20241203", true),
        p("Notepad++ (64-bit x64)", "Notepad++ Team", "8.7.4", 15, "20250108", true),
        p("OBS Studio", "OBS Project", "30.2.3", 389, "20240917", false),
        p("PostgreSQL 16", "PostgreSQL Global Development Group", "16.6", 1180, "20241115", false),
        p("PowerToys (Preview) x64", "Microsoft Corporation", "0.87.0", 512, "20241210", true),
        p("Python 3.12.8 (64-bit)", "Python Software Foundation", "3.12.8", 124, "20241204", true),
        p("Ruby 3.3.6-1-x64", "RubyInstaller Team", "3.3.6-1", 960, "20241106", false),
        p("Slack", "Slack Technologies Inc.", "4.41.105", 380, "20250120", false),
        p("Spotify", "Spotify AB", "1.2.52.442", 330, "20250105", false),
        p("Steam", "Valve Corporation", "2.10.91.91", 1450, "20240702", false),
        p("Telegram Desktop", "Telegram FZ-LLC", "5.9.0", 142, "20241201", false),
        p("VLC media player", "VideoLAN", "3.0.21", 168, "20240813", true),
        p("Microsoft Visual Studio Code", "Microsoft Corporation", "1.96.2", 402, "20251212", true),
        p("WinRAR 7.01 (64-bit)", "win.rar GmbH", "7.01.0", 9, "20240709", true),
        p("Zoom Workplace", "Zoom Video Communications, Inc.", "6.3.1", 291, "20241116", false),
    ];
    v.sort_by_key(|p| p.name.to_lowercase());
    v
}

pub fn list_store_programs() -> Vec<Program> {
    std::thread::sleep(Duration::from_millis(600));
    ["Hesap Makinesi", "Fotoğraflar", "Hava Durumu", "Xbox", "Kamera", "Spotify Music", "WhatsApp", "Netflix"]
        .iter()
        .map(|n| Program {
            id: format!("appx|{n}"),
            kind: Kind::Store,
            name: n.to_string(),
            publisher: "Microsoft Corporation".into(),
            version: "11.2410.0.0".into(),
            size_kb: 0,
            install_date: String::new(),
            install_location: String::new(),
            uninstall_cmd: String::new(),
            quiet_uninstall_cmd: String::new(),
            icon_path: String::new(),
            reg: None,
            package_full_name: n.to_string(),
        })
        .collect()
}

pub fn still_installed(_p: &Program) -> bool {
    false
}

pub fn run_uninstall(p: &Program, _quiet: bool) -> Outcome {
    std::thread::sleep(Duration::from_millis(1200));
    if p.name.starts_with("Steam") {
        Outcome::StillPresent
    } else {
        Outcome::Removed
    }
}

pub fn create_restore_point() -> Result<(), String> {
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}

pub fn scan_leftovers(p: &Program, include_entry: bool) -> Vec<Leftover> {
    if p.kind == Kind::Store {
        return Vec::new();
    }
    std::thread::sleep(Duration::from_millis(500));
    let short = p.name.split_whitespace().next().unwrap_or("App").to_string();
    let mut v = vec![
        Leftover { kind: LeftoverKind::Folder, path: format!(r"C:\Users\serhat\AppData\Roaming\{short}"), reg: None, size_bytes: 48_000_000, confidence: Confidence::High, program: p.name.clone() },
        Leftover { kind: LeftoverKind::Folder, path: format!(r"C:\Users\serhat\AppData\Local\{short}\Cache"), reg: None, size_bytes: 212_000_000, confidence: Confidence::High, program: p.name.clone() },
        Leftover { kind: LeftoverKind::File, path: format!(r"C:\Users\serhat\Desktop\{short}.lnk"), reg: None, size_bytes: 1_400, confidence: Confidence::High, program: p.name.clone() },
        Leftover { kind: LeftoverKind::Registry, path: format!(r"HKCU\SOFTWARE\{short}"), reg: None, size_bytes: 0, confidence: Confidence::High, program: p.name.clone() },
        Leftover { kind: LeftoverKind::Folder, path: format!(r"C:\ProgramData\{short}Updater"), reg: None, size_bytes: 3_100_000, confidence: Confidence::Medium, program: p.name.clone() },
    ];
    if include_entry {
        v.push(Leftover { kind: LeftoverKind::Registry, path: tf!(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{}  (kaldırma kaydı)", r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{}  (uninstall entry)", p.name), reg: None, size_bytes: 0, confidence: Confidence::High, program: p.name.clone() });
    }
    v
}

pub fn delete_leftover(_l: &Leftover) -> Result<(), String> {
    std::thread::sleep(Duration::from_millis(60));
    Ok(())
}

pub fn open_location(_p: &Program) {}

pub fn open_backups() {}

pub fn load_icon(_p: &Program, _size: u32) -> Option<(u32, u32, Vec<u8>)> {
    None
}
