//! Windows uygulaması: kayıt defteri, Store paketleri, kaldırıcılar,
//! simgeler, Çöp Kutusu ve kayıt yedekleri.

use super::Outcome;
use crate::leftovers::{scan_files, ScanRoots};
use crate::model::*;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use winreg::enums::*;
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

fn hkey(h: Hive) -> RegKey {
    match h {
        Hive::LocalMachine => RegKey::predef(HKEY_LOCAL_MACHINE),
        Hive::CurrentUser => RegKey::predef(HKEY_CURRENT_USER),
    }
}

fn view(wow32: bool) -> u32 {
    if wow32 {
        KEY_WOW64_32KEY
    } else {
        KEY_WOW64_64KEY
    }
}

fn open(r: &RegPath, access: u32) -> std::io::Result<RegKey> {
    hkey(r.hive).open_subkey_with_flags(&r.path, access | view(r.wow32))
}

fn s(key: &RegKey, name: &str) -> String {
    key.get_value::<String, _>(name).unwrap_or_default().trim().to_string()
}

fn dword(key: &RegKey, name: &str) -> u32 {
    key.get_value::<u32, _>(name).unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Program listesi
// ---------------------------------------------------------------------------

pub fn list_desktop_programs() -> Vec<Program> {
    let sources = [
        (Hive::LocalMachine, false),
        (Hive::LocalMachine, true),
        (Hive::CurrentUser, false),
        (Hive::CurrentUser, true),
    ];
    let mut out: Vec<Program> = Vec::new();
    for (hive, wow32) in sources {
        // 32-bit HKCU görünümü çoğu sistemde 64-bit ile aynıdır; tekrarları sonra eleriz.
        let Ok(root) = hkey(hive).open_subkey_with_flags(UNINSTALL_KEY, KEY_READ | view(wow32)) else {
            continue;
        };
        for sub in root.enum_keys().flatten() {
            let Ok(k) = root.open_subkey_with_flags(&sub, KEY_READ) else { continue };
            let name = s(&k, "DisplayName");
            let uninstall = s(&k, "UninstallString");
            if name.is_empty() || uninstall.is_empty() {
                continue;
            }
            if dword(&k, "SystemComponent") == 1 || !s(&k, "ParentKeyName").is_empty() {
                continue;
            }
            let release = s(&k, "ReleaseType").to_lowercase();
            if release.contains("update") || release.contains("hotfix") {
                continue;
            }
            let reg = RegPath { hive, wow32, path: format!(r"{UNINSTALL_KEY}\{sub}") };
            out.push(Program {
                id: format!("{}|{}|{}", hive.short(), wow32 as u8, sub),
                kind: Kind::Desktop,
                name,
                publisher: s(&k, "Publisher"),
                version: s(&k, "DisplayVersion"),
                size_kb: dword(&k, "EstimatedSize") as u64,
                install_date: s(&k, "InstallDate"),
                install_location: s(&k, "InstallLocation"),
                uninstall_cmd: uninstall,
                quiet_uninstall_cmd: s(&k, "QuietUninstallString"),
                icon_path: s(&k, "DisplayIcon"),
                reg: Some(reg),
                package_full_name: String::new(),
            });
        }
    }
    // Aynı ad + sürüm iki görünümde de varsa birini tut.
    out.sort_by_key(|p| p.name.to_lowercase());
    out.dedup_by(|a, b| a.name == b.name && a.version == b.version && a.uninstall_cmd == b.uninstall_cmd);
    out
}

#[derive(serde::Deserialize)]
struct AppxJson {
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "Full", default)]
    full: String,
    #[serde(rename = "Publisher", default)]
    publisher: Option<String>,
    #[serde(rename = "Version", default)]
    version: Option<String>,
    #[serde(rename = "Location", default)]
    location: Option<String>,
    #[serde(rename = "Display", default)]
    display: Option<String>,
}

const APPX_SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Get-AppxPackage | Where-Object { -not $_.IsFramework -and -not $_.NonRemovable -and $_.SignatureKind -ne 'System' -and -not $_.IsResourcePackage } | ForEach-Object {
  $m = Get-AppxPackageManifest $_
  [pscustomobject]@{
    Name = $_.Name; Full = $_.PackageFullName; Version = $_.Version.ToString();
    Location = $_.InstallLocation;
    Publisher = [string]$m.Package.Properties.PublisherDisplayName;
    Display = [string]$m.Package.Properties.DisplayName
  }
} | ConvertTo-Json -Compress
"#;

fn powershell(script: &str) -> std::io::Result<std::process::Output> {
    Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
}

/// "Microsoft.WindowsCalculator" -> "Windows Calculator"
fn pretty_package_name(name: &str) -> String {
    let last = name.rsplit('.').next().unwrap_or(name);
    let mut out = String::new();
    let mut prev_lower = false;
    for c in last.chars() {
        if c.is_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = c.is_lowercase();
        out.push(c);
    }
    out
}

pub fn list_store_programs() -> Vec<Program> {
    let Ok(output) = powershell(APPX_SCRIPT) else { return Vec::new() };
    let text = String::from_utf8_lossy(&output.stdout);
    let text = text.trim().trim_start_matches('\u{feff}');
    if text.is_empty() {
        return Vec::new();
    }
    let items: Vec<AppxJson> = if text.starts_with('[') {
        serde_json::from_str(text).unwrap_or_default()
    } else {
        serde_json::from_str::<AppxJson>(text).map(|x| vec![x]).unwrap_or_default()
    };
    let mut out: Vec<Program> = items
        .into_iter()
        .filter(|a| !a.full.is_empty())
        .map(|a| {
            let display = a.display.unwrap_or_default();
            let name = if display.is_empty() || display.starts_with("ms-resource:") {
                pretty_package_name(&a.name)
            } else {
                display
            };
            let publisher = a.publisher.unwrap_or_default();
            let publisher = if publisher.starts_with("ms-resource:") { String::new() } else { publisher };
            Program {
                id: format!("appx|{}", a.full),
                kind: Kind::Store,
                name,
                publisher,
                version: a.version.unwrap_or_default(),
                size_kb: 0,
                install_date: String::new(),
                install_location: a.location.unwrap_or_default(),
                uninstall_cmd: String::new(),
                quiet_uninstall_cmd: String::new(),
                icon_path: String::new(),
                reg: None,
                package_full_name: a.full,
            }
        })
        .collect();
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

// ---------------------------------------------------------------------------
// Kaldırma
// ---------------------------------------------------------------------------

pub fn still_installed(p: &Program) -> bool {
    match p.kind {
        Kind::Desktop => p.reg.as_ref().is_some_and(|r| open(r, KEY_READ).is_ok()),
        Kind::Store => {
            let script = format!(
                "if (Get-AppxPackage | Where-Object {{ $_.PackageFullName -eq '{}' }}) {{ exit 1 }} else {{ exit 0 }}",
                p.package_full_name.replace('\'', "''")
            );
            powershell(&script).map(|o| o.status.code() == Some(1)).unwrap_or(true)
        }
    }
}

/// NSIS ve Inno Setup kaldırıcıları kendilerini geçici klasöre kopyalayıp
/// hemen çıkar. Asıl işi yapan bu yardımcı süreçler hâlâ çalışıyor mu?
fn helper_running() -> bool {
    let Ok(out) = Command::new("tasklist.exe")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    text.lines().any(|l| {
        let name = l.trim_start_matches('"').split('"').next().unwrap_or("");
        name.starts_with("au_.exe")
            || name.starts_with("un_a.exe")
            || name.starts_with("un.exe")
            || (name.starts_with("_iu") && name.ends_with(".tmp"))
            || (name.starts_with("unins") && name.ends_with(".tmp"))
    })
}

pub fn run_uninstall(p: &Program, quiet: bool) -> Outcome {
    if p.kind == Kind::Store {
        let script = format!(
            "Remove-AppxPackage -Package '{}'",
            p.package_full_name.replace('\'', "''")
        );
        return match powershell(&script) {
            Ok(o) if o.status.success() && !still_installed(p) => Outcome::Removed,
            Ok(o) => Outcome::Failed(String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or(crate::i18n::t("Kaldırılamadı", "Could not uninstall")).to_string()),
            Err(e) => Outcome::Failed(e.to_string()),
        };
    }

    let use_quiet_cmd = quiet && !p.quiet_uninstall_cmd.is_empty();
    let raw = expand_env(if use_quiet_cmd { &p.quiet_uninstall_cmd } else { &p.uninstall_cmd });
    let (exe, args) = split_command(&raw, |x| Path::new(x).exists());

    let mut cmd = if is_msi_command(&raw) {
        let mut c = Command::new("msiexec.exe");
        c.raw_arg(msi_uninstall_args(&args, quiet && !use_quiet_cmd));
        c
    } else {
        if !Path::new(&exe).exists() {
            return Outcome::Failed(tf!("Kaldırıcı bulunamadı: {exe}", "Uninstaller not found: {exe}"));
        }
        let mut c = Command::new(&exe);
        if !args.is_empty() {
            c.raw_arg(&args);
        }
        c
    };

    let status = match cmd.status() {
        Ok(s) => s,
        Err(e) => return Outcome::Failed(tf!("Kaldırıcı başlatılamadı: {e}", "Could not start uninstaller: {e}")),
    };

    // Yardımcı süreçler bitene ya da kayıt silinene kadar bekle (en fazla 30 dk).
    let start = Instant::now();
    std::thread::sleep(Duration::from_millis(800));
    while start.elapsed() < Duration::from_secs(1800) {
        if !still_installed(p) {
            return Outcome::Removed;
        }
        if !helper_running() {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    if !still_installed(p) {
        Outcome::Removed
    } else if status.code() == Some(1602) {
        Outcome::Failed(crate::i18n::t("Kaldırma iptal edildi", "Uninstall cancelled").into())
    } else {
        Outcome::StillPresent
    }
}

pub fn create_restore_point() -> Result<(), String> {
    let o = powershell(
        "Checkpoint-Computer -Description 'Silgi - kaldirma oncesi' -RestorePointType 'APPLICATION_UNINSTALL' -ErrorAction Stop",
    )
    .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(crate::i18n::t("Geri yükleme noktası oluşturulamadı (Sistem Koruması kapalı olabilir)", "Could not create a restore point (System Protection may be off)").into())
    }
}

// ---------------------------------------------------------------------------
// Kalıntılar
// ---------------------------------------------------------------------------

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_dir())
}

fn scan_roots() -> ScanRoots {
    let mut dirs = Vec::new();
    for v in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData", "APPDATA", "LOCALAPPDATA"] {
        if let Some(p) = env_path(v) {
            if !dirs.contains(&p) {
                dirs.push(p);
            }
        }
    }
    if let Some(local) = env_path("LOCALAPPDATA") {
        dirs.push(local.join("Programs"));
        if let Some(parent) = local.parent() {
            dirs.push(parent.join("LocalLow"));
        }
    }
    let mut shortcut_dirs = Vec::new();
    if let Some(a) = env_path("APPDATA") {
        shortcut_dirs.push(a.join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(pd) = env_path("ProgramData") {
        shortcut_dirs.push(pd.join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(u) = env_path("USERPROFILE") {
        shortcut_dirs.push(u.join("Desktop"));
    }
    if let Some(p) = env_path("PUBLIC") {
        shortcut_dirs.push(p.join("Desktop"));
    }
    ScanRoots { dirs, shortcut_dirs }
}

fn scan_registry(p: &Program) -> Vec<Leftover> {
    let tokens = scan_tokens(&p.name, &p.publisher);
    let mut out = Vec::new();
    let roots = [(Hive::CurrentUser, false), (Hive::LocalMachine, false), (Hive::LocalMachine, true)];
    for (hive, wow32) in roots {
        let Ok(sw) = hkey(hive).open_subkey_with_flags("SOFTWARE", KEY_READ | view(wow32)) else { continue };
        for name in sw.enum_keys().flatten() {
            let mut push = |path: String, conf: Confidence| {
                let reg = RegPath { hive, wow32, path };
                if is_safe_registry_key(&reg.path) && !out.iter().any(|l: &Leftover| l.reg.as_ref() == Some(&reg)) {
                    out.push(Leftover {
                        kind: LeftoverKind::Registry,
                        path: format!("{}{}", reg.display(), if wow32 { "  (32-bit)" } else { "" }),
                        reg: Some(reg),
                        size_bytes: 0,
                        confidence: conf,
                        program: p.name.clone(),
                    });
                }
            };
            if let Some(c) = match_confidence(&name, &tokens.top) {
                push(format!(r"SOFTWARE\{name}"), c);
                continue;
            }
            if tokens.publisher_dirs.contains(&normalize(&name)) {
                if let Ok(pk) = sw.open_subkey_with_flags(&name, KEY_READ) {
                    for child in pk.enum_keys().flatten() {
                        if let Some(c) = match_confidence(&child, &tokens.inner) {
                            push(format!(r"SOFTWARE\{name}\{child}"), c);
                        }
                    }
                }
            }
        }
    }
    out
}

/// `include_entry`: kaldırma kaydı hâlâ duruyorsa onu da listeye ekle
/// (zorla kaldırmada ya da kaldırıcı kaydı silmediğinde).
pub fn scan_leftovers(p: &Program, include_entry: bool) -> Vec<Leftover> {
    let mut out = scan_files(p, &scan_roots());
    out.extend(scan_registry(p));
    if include_entry {
        if let Some(r) = &p.reg {
            if open(r, KEY_READ).is_ok() {
                out.push(Leftover {
                    kind: LeftoverKind::Registry,
                    path: tf!("{}  (kaldırma kaydı)", "{}  (uninstall entry)", r.display()),
                    reg: Some(r.clone()),
                    size_bytes: 0,
                    confidence: Confidence::High,
                    program: p.name.clone(),
                });
            }
        }
    }
    out
}

/// Dosyaları Çöp Kutusu'na taşır; kayıt anahtarlarını önce .reg olarak
/// yedekler, sonra siler.
pub fn delete_leftover(l: &Leftover) -> Result<(), String> {
    match (&l.kind, &l.reg) {
        (LeftoverKind::Registry, Some(r)) => {
            if !is_safe_registry_key(&r.path) {
                return Err("Korumalı kayıt anahtarı".into());
            }
            let dir = super::backup_dir();
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let safe_name: String = r.path.rsplit('\\').next().unwrap_or("anahtar")
                .chars()
                .map(|c| if c.is_alphanumeric() { c } else { '_' })
                .collect();
            let file = dir.join(format!("{stamp}_{safe_name}.reg"));
            let full = format!(r"{}\{}", r.hive.short(), r.path);
            let o = Command::new("reg.exe")
                .arg("export")
                .arg(&full)
                .arg(&file)
                .arg("/y")
                .arg(if r.wow32 { "/reg:32" } else { "/reg:64" })
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| e.to_string())?;
            if !o.status.success() {
                return Err("Kayıt yedeklenemedi, silme yapılmadı".into());
            }
            let (parent, child) = r.path.rsplit_once('\\').ok_or("Geçersiz anahtar")?;
            let parent_key = hkey(r.hive)
                .open_subkey_with_flags(parent, KEY_ALL_ACCESS | view(r.wow32))
                .map_err(|e| format!("Erişim reddedildi: {e}"))?;
            parent_key.delete_subkey_all(child).map_err(|e| e.to_string())
        }
        _ => {
            if !is_safe_to_delete(&l.path) {
                return Err("Korumalı konum".into());
            }
            if !Path::new(&l.path).exists() {
                return Ok(());
            }
            trash::delete(&l.path).map_err(|e| e.to_string())
        }
    }
}

pub fn open_location(p: &Program) {
    let loc = p.install_location.trim().trim_matches('"');
    if !loc.is_empty() && Path::new(loc).exists() {
        let _ = Command::new("explorer.exe").arg(loc).spawn();
    } else if let Some((icon, _)) = parse_icon_path(&p.icon_path) {
        let _ = Command::new("explorer.exe").raw_arg(format!("/select,\"{icon}\"")).spawn();
    }
}

pub fn open_backups() {
    let dir = super::backup_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = Command::new("explorer.exe").arg(dir).spawn();
}

// ---------------------------------------------------------------------------
// Simgeler
// ---------------------------------------------------------------------------

/// Program simgesini RGBA olarak çıkarır.
pub fn load_icon(p: &Program, size: u32) -> Option<(u32, u32, Vec<u8>)> {
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    let (path, index) = parse_icon_path(&p.icon_path)?;
    if !Path::new(&path).exists() {
        return None;
    }
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let n = size as i32;
    unsafe {
        let mut hicon: HICON = std::ptr::null_mut();
        let mut id: u32 = 0;
        let got = PrivateExtractIconsW(wide.as_ptr(), index, n, n, &mut hicon, &mut id, 1, 0);
        if got == 0 || got == u32::MAX || hicon.is_null() {
            return None;
        }
        let mut info: ICONINFO = std::mem::zeroed();
        if GetIconInfo(hicon, &mut info) == 0 {
            DestroyIcon(hicon);
            return None;
        }
        let hdc = CreateCompatibleDC(std::ptr::null_mut());
        let read = |bmp: HBITMAP| -> Option<Vec<u8>> {
            if bmp.is_null() {
                return None;
            }
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = n;
            bmi.bmiHeader.biHeight = -n;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut buf = vec![0u8; (size * size * 4) as usize];
            let lines = GetDIBits(hdc, bmp, 0, size, buf.as_mut_ptr().cast(), &mut bmi, DIB_RGB_COLORS);
            (lines > 0).then_some(buf)
        };
        let color = read(info.hbmColor);
        let mask = read(info.hbmMask);
        DeleteDC(hdc);
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask);
        }
        DestroyIcon(hicon);

        let mut px = color?;
        let has_alpha = px.chunks(4).any(|c| c[3] != 0);
        for (i, c) in px.chunks_mut(4).enumerate() {
            c.swap(0, 2); // BGRA -> RGBA
            if !has_alpha {
                let transparent = mask.as_ref().map(|m| m[i * 4] != 0).unwrap_or(false);
                c[3] = if transparent { 0 } else { 255 };
            }
        }
        Some((size, size, px))
    }
}
