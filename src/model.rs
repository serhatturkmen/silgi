//! Platformdan bağımsız veri tipleri ve saf yardımcı fonksiyonlar.
//! Buradaki her şey Linux'ta da test edilebilir.

use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Desktop,
    Store,
}

/// Kayıt defteri kökü.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hive {
    LocalMachine,
    CurrentUser,
}

impl Hive {
    pub fn short(self) -> &'static str {
        match self {
            Hive::LocalMachine => "HKLM",
            Hive::CurrentUser => "HKCU",
        }
    }
}

/// Kayıt defterindeki bir anahtarın tam yeri.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegPath {
    pub hive: Hive,
    /// 32-bit görünüm (WOW6432Node) mü?
    pub wow32: bool,
    pub path: String,
}

impl RegPath {
    pub fn display(&self) -> String {
        format!("{}\\{}", self.hive.short(), self.path)
    }
}

#[derive(Clone, Debug)]
pub struct Program {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub size_kb: u64,
    /// YYYYMMDD
    pub install_date: String,
    pub install_location: String,
    pub uninstall_cmd: String,
    pub quiet_uninstall_cmd: String,
    pub icon_path: String,
    /// Kaldırma kaydının yeri (masaüstü programlar için).
    pub reg: Option<RegPath>,
    /// Store paketlerinde PackageFullName.
    pub package_full_name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftoverKind {
    File,
    Folder,
    Registry,
}

impl LeftoverKind {
    pub fn label(self) -> &'static str {
        match self {
            LeftoverKind::File => crate::i18n::t("Dosya", "File"),
            LeftoverKind::Folder => crate::i18n::t("Klasör", "Folder"),
            LeftoverKind::Registry => crate::i18n::t("Kayıt", "Registry"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    High,
    Medium,
}

#[derive(Clone, Debug)]
pub struct Leftover {
    pub kind: LeftoverKind,
    /// Dosya sistemi yolu ya da kayıt anahtarı.
    pub path: String,
    pub reg: Option<RegPath>,
    pub size_bytes: u64,
    pub confidence: Confidence,
    pub program: String,
}

// ---------------------------------------------------------------------------
// Biçimlendirme
// ---------------------------------------------------------------------------

/// Türkçe biçimde boyut: "1,2 GB", "340 MB".
pub fn format_size(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let text = if unit == 0 || value >= 100.0 || (value * 10.0).round() % 10.0 == 0.0 {
        format!("{:.0}", value)
    } else {
        format!("{:.1}", value)
    };
    let text = if crate::i18n::is_en() { text } else { text.replace('.', ",") };
    format!("{} {}", text, UNITS[unit])
}

/// "20231105" -> "05.11.2023"
pub fn format_date(yyyymmdd: &str) -> String {
    let d: String = yyyymmdd.chars().filter(|c| c.is_ascii_digit()).collect();
    if d.len() != 8 {
        return String::new();
    }
    format!("{}.{}.{}", &d[6..8], &d[4..6], &d[0..4])
}

/// Liste avatarı için baş harfler.
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut out = String::new();
    for (i, word) in words.iter().enumerate() {
        let c = word.chars().next().unwrap();
        // Sürüm numaralarını atla: "Audacity 3.6.4" -> "Au", "7-Zip" -> "7Z"
        if i > 0 && !c.is_alphabetic() {
            continue;
        }
        out.extend(c.to_uppercase());
        if out.chars().count() == 2 {
            return out;
        }
    }
    match (out.chars().count(), words.first()) {
        (0, _) => "?".into(),
        (1, Some(w)) => {
            let second: String = w.chars().skip(1).take(1).flat_map(|c| c.to_lowercase()).collect();
            format!("{out}{second}")
        }
        _ => out,
    }
}

/// İsimden sabit bir renk tonu (0-359) üretir.
pub fn hue_for(name: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in name.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    h % 360
}

// ---------------------------------------------------------------------------
// Kaldırma komutu
// ---------------------------------------------------------------------------

/// "%SystemRoot%\x" gibi ortam değişkenlerini açar.
pub fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if end > 0 => {
                let var = &after[..end];
                match std::env::var(var) {
                    Ok(v) => out.push_str(&v),
                    Err(_) => {
                        out.push('%');
                        out.push_str(var);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// "C:\x\app.exe,0" -> ("C:\x\app.exe", 0)
pub fn parse_icon_path(s: &str) -> Option<(String, i32)> {
    let s = expand_env(s.trim().trim_matches('"'));
    if s.is_empty() {
        return None;
    }
    if let Some((path, idx)) = s.rsplit_once(',') {
        if let Ok(i) = idx.trim().parse::<i32>() {
            return Some((path.trim().trim_matches('"').to_string(), i));
        }
    }
    Some((s, 0))
}

pub fn is_msi_command(cmd: &str) -> bool {
    let l = cmd.trim().trim_start_matches('"').to_ascii_lowercase();
    l.starts_with("msiexec") || l.contains("\\msiexec.exe")
}

/// Kaldırma komutunu çalıştırılabilir dosya + argümanlara ayırır.
/// Tırnaksız ve boşluk içeren yollar için `exists` ile en kısa geçerli
/// ".exe" önekini arar.
pub fn split_command(cmd: &str, exists: impl Fn(&str) -> bool) -> (String, String) {
    let cmd = cmd.trim();
    if let Some(rest) = cmd.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            let exe = rest[..end].to_string();
            let args = rest[end + 1..].trim().to_string();
            return (exe, args);
        }
        return (rest.to_string(), String::new());
    }
    // Tırnaksız: boşluklarda bölüp, sonu .exe ile biten ve var olan ilk öneki seç.
    let bytes: Vec<(usize, char)> = cmd.char_indices().collect();
    for (i, c) in &bytes {
        if *c == ' ' {
            let candidate = &cmd[..*i];
            if candidate.to_ascii_lowercase().ends_with(".exe") && exists(candidate) {
                return (candidate.to_string(), cmd[*i + 1..].trim().to_string());
            }
        }
    }
    if exists(cmd) {
        return (cmd.to_string(), String::new());
    }
    // Son çare: ilk boşluğa kadar.
    match cmd.split_once(' ') {
        Some((a, b)) => (a.to_string(), b.trim().to_string()),
        None => (cmd.to_string(), String::new()),
    }
}

/// MSI komutunu kaldırma moduna çevirir: "/I{GUID}" -> "/X{GUID}".
pub fn msi_uninstall_args(args: &str, quiet: bool) -> String {
    let mut out = String::new();
    for part in args.split_whitespace() {
        let lower = part.to_ascii_lowercase();
        if lower.starts_with("/i") && part.len() > 2 {
            out.push_str("/X");
            out.push_str(&part[2..]);
        } else if lower == "/i" {
            out.push_str("/X");
        } else if quiet && (lower.starts_with("/q") || lower == "/passive") {
            continue;
        } else {
            out.push_str(part);
        }
        out.push(' ');
    }
    if quiet {
        out.push_str("/qn /norestart");
    }
    out.trim().to_string()
}

// ---------------------------------------------------------------------------
// Kalıntı eşleştirme
// ---------------------------------------------------------------------------

/// Karşılaştırma için normalleştirilmiş ad: küçük harf, yalnız harf/rakam.
pub fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

const NAME_NOISE: &[&str] = &[
    "x64", "x86", "64bit", "32bit", "64-bit", "32-bit", "(x64)", "(x86)", "(64-bit)", "(32-bit)",
    "version", "sürüm", "update", "setup", "installer", "®", "™", "(r)", "(tm)", "for", "windows",
];

/// Program adından tarama için anahtar kelimeler çıkarır.
/// Sürüm numaralarını, mimari etiketlerini ve parantezleri atar.
pub fn name_tokens(name: &str) -> Vec<String> {
    let mut cleaned = String::new();
    let mut depth = 0;
    for c in name.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => cleaned.push(c),
            _ => {}
        }
    }
    let words: Vec<&str> = cleaned
        .split_whitespace()
        .filter(|w| {
            let l = w.to_lowercase();
            !NAME_NOISE.contains(&l.as_str())
                && !is_version_word(w)
                && !(l.starts_with('v') && l[1..].chars().next().is_some_and(|c| c.is_ascii_digit()))
                && l != "-"
        })
        .collect();

    let mut tokens = Vec::new();
    let full = normalize(&words.join(" "));
    if full.chars().count() >= 3 {
        tokens.push(full);
    }
    if words.len() > 1 {
        let first = normalize(words[0]);
        // "VLC", "OBS", "GIMP" gibi kısaltmalar kısa olsa da ayırt edicidir.
        let acronym = words[0].chars().count() >= 3
            && words[0].chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
        if (first.chars().count() >= 5 || acronym) && !is_generic_word(&first) {
            tokens.push(first);
        }
    }
    tokens.dedup();
    tokens
}

const PUBLISHER_NOISE: &[&str] = &[
    "inc", "inc.", "ltd", "ltd.", "llc", "corp", "corp.", "corporation", "gmbh", "co", "co.", "s.a.",
    "sa", "ag", "bv", "b.v.", "limited", "software", "a.s.", "a.ş.", "srl", "s.r.l.", "oy", "ab",
    "pty", "company", "technologies", "",
];

fn is_version_word(w: &str) -> bool {
    let starts_digit = w.chars().next().is_some_and(|c| c.is_ascii_digit());
    let no_letters = !w.chars().any(|c| c.is_alphabetic());
    starts_digit && (w.contains('.') || no_letters)
}

fn is_generic_word(w: &str) -> bool {
    const GENERIC: &[&str] = &[
        "microsoft", "windows", "google", "intel", "update", "driver", "drivers", "runtime",
        "service", "services", "system", "tools", "common", "program", "programs", "player",
        "studio", "office", "adobe", "apple", "client", "java", "visual", "redistributable",
    ];
    GENERIC.contains(&w)
}

/// Asla silinmeyecek klasör/anahtar adları (normalleştirilmiş).
pub fn is_protected_name(normalized: &str) -> bool {
    const PROTECTED: &[&str] = &[
        "microsoft", "windows", "windowsapps", "commonfiles", "internetexplorer", "windowsdefender",
        "windowsnt", "windowsmail", "windowsmediaplayer", "windowsphotoviewer", "windowspowershell",
        "windowssidebar", "msbuild", "referenceassemblies", "packages", "temp", "classes",
        "policies", "wow6432node", "clients", "registeredapplications", "dotnet", "nvidia",
        "nvidiacorporation", "intel", "amd", "realtek", "programs", "startmenu", "desktop",
        "documents", "downloads", "appdata", "local", "locallow", "roaming", "programdata",
        "programfiles", "programfilesx86", "users", "public", "system32", "syswow64", "drivers",
        "fonts", "google", "mozilla", "apple", "adobe", "oracle", "java", "python", "git",
        "applicationdata", "crashdumps", "d3dscache", "history", "inetcache", "comms",
        "connecteddevicesplatform", "virtualstore", "software", "system", "default", "all users",
        "allusers", "defaultuser",
    ];
    PROTECTED.contains(&normalized)
}

/// Dosya sistemi yolu silinmek için güvenli mi? Kök dizinler, sistem
/// klasörleri ve kullanıcı profili kökleri her zaman reddedilir.
pub fn is_safe_to_delete(path: &str) -> bool {
    let p = path.trim().trim_end_matches(['\\', '/']).replace('/', "\\");
    if p.is_empty() {
        return false;
    }
    let parts: Vec<&str> = p.split('\\').filter(|s| !s.is_empty()).collect();
    // "C:" ya da "C:\X" gibi çok sığ yollar
    if parts.len() < 2 {
        return false;
    }
    let lower = p.to_lowercase();
    let first_dir = parts.get(1).map(|s| s.to_lowercase()).unwrap_or_default();
    // Windows dizini altında hiçbir şey silinmez.
    if first_dir == "windows" {
        return false;
    }
    // Program Files / ProgramData köklerinin kendisi
    if parts.len() == 2
        && ["program files", "program files (x86)", "programdata", "users", "windows"]
            .contains(&first_dir.as_str())
    {
        return false;
    }
    // C:\Users\<ad> ve onun doğrudan alt klasörleri (Desktop, AppData...)
    if first_dir == "users" && parts.len() <= 4 {
        // C:\Users\ad\Desktop\kısayol.lnk (5 parça) izinli; C:\Users\ad\AppData (4) değil.
        if parts.len() < 4 {
            return false;
        }
        let third = parts[3].to_lowercase();
        if ["appdata", "desktop", "documents", "downloads", "pictures", "music", "videos"]
            .contains(&third.as_str())
        {
            return false;
        }
    }
    // AppData\Local, Roaming, LocalLow köklerinin kendisi
    if lower.ends_with("\\appdata\\local")
        || lower.ends_with("\\appdata\\roaming")
        || lower.ends_with("\\appdata\\locallow")
        || lower.ends_with("\\appdata\\local\\programs")
        || lower.ends_with("\\start menu\\programs")
    {
        return false;
    }
    // Son klasör adı korumalı mı?
    let last = normalize(parts.last().unwrap());
    if is_protected_name(&last) {
        return false;
    }
    true
}

/// Kayıt anahtarı silinmek için güvenli mi?
pub fn is_safe_registry_key(path: &str) -> bool {
    let parts: Vec<&str> = path.split('\\').filter(|s| !s.is_empty()).collect();
    if parts.len() < 2 {
        return false;
    }
    let last = normalize(parts.last().unwrap());
    if is_protected_name(&last) {
        return false;
    }
    let lower = path.to_lowercase();
    // Kaldırma kayıtları açıkça izinli; diğerleri SOFTWARE altında olmalı.
    if lower.contains("\\currentversion\\uninstall\\") {
        return true;
    }
    lower.starts_with("software\\") && !lower.starts_with("software\\microsoft\\") && !lower.starts_with("software\\classes")
}

/// Bir klasör adı tarama anahtarlarıyla nasıl eşleşiyor?
pub fn match_confidence(folder_name: &str, tokens: &[String]) -> Option<Confidence> {
    let n = normalize(folder_name);
    if n.chars().count() < 3 || is_protected_name(&n) {
        return None;
    }
    if tokens.contains(&n) {
        return Some(Confidence::High);
    }
    if tokens
        .iter()
        .any(|t| t.chars().count() >= 6 && (n.starts_with(t.as_str()) || t.starts_with(n.as_str()) && n.chars().count() >= 6))
    {
        return Some(Confidence::Medium);
    }
    None
}

/// Bir programın kalıntılarını aramak için kullanılan anahtarlar.
#[derive(Debug, Default)]
pub struct ScanTokens {
    /// Kök klasörlerde (Program Files, AppData...) aranacak adlar.
    pub top: Vec<String>,
    /// Yayıncı klasörünün içinde aranacak adlar ("Mozilla\Firefox").
    pub inner: Vec<String>,
    /// İçine bakılacak yayıncı klasörü adları. Bu klasörlerin kendisi
    /// yalnızca silinebilir bir adsa ve içi tamamen eşleşirse önerilir.
    pub publisher_dirs: Vec<String>,
}

pub fn scan_tokens(name: &str, publisher: &str) -> ScanTokens {
    let top = name_tokens(name);
    let mut inner = top.clone();
    let mut publisher_dirs = Vec::new();

    let pub_words: Vec<String> = publisher
        .split(|c: char| c.is_whitespace() || c == ',')
        .map(|w| w.to_lowercase())
        .filter(|w| !PUBLISHER_NOISE.contains(&w.as_str()))
        .collect();
    let pub_full = normalize(&pub_words.join(" "));
    if pub_full.chars().count() >= 3 {
        publisher_dirs.push(pub_full.clone());
    }
    if let Some(first) = pub_words.first() {
        let f = normalize(first);
        if f.chars().count() >= 3 && !publisher_dirs.contains(&f) {
            publisher_dirs.push(f);
        }
    }
    // Ad yayıncıyla başlıyorsa geri kalanı da iç anahtar olur:
    // "Mozilla Firefox" + "Mozilla" -> "firefox"
    if let Some(first_pub) = pub_words.first() {
        let lower = name.to_lowercase();
        if let Some(rest) = lower.strip_prefix(first_pub.as_str()) {
            for t in name_tokens(rest.trim()) {
                if t.chars().count() >= 3 && !inner.contains(&t) && !is_generic_word(&t) {
                    inner.push(t);
                }
            }
        }
    }
    ScanTokens { top, inner, publisher_dirs }
}

/// Klasörün toplam boyutu (en fazla `limit` dosya sayılır).
pub fn dir_size(path: &Path, limit: usize) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    let mut seen = 0usize;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            seen += 1;
            if seen > limit {
                return total;
            }
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                // Bağlantıları (junction/symlink) takip etme.
                if !e.file_type().map(|t| t.is_symlink()).unwrap_or(true) {
                    stack.push(e.path());
                }
            } else {
                total += meta.len();
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_turkish() {
        assert_eq!(format_size(0), "");
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1536), "1,5 KB");
        assert_eq!(format_size(350 * 1024 * 1024), "350 MB");
        assert_eq!(format_size(6 * 1024 * 1024), "6 MB");
        assert_eq!(format_size(1288490188), "1,2 GB");
    }

    #[test]
    fn dates() {
        assert_eq!(format_date("20231105"), "05.11.2023");
        assert_eq!(format_date("2023-11-05"), "05.11.2023");
        assert_eq!(format_date(""), "");
    }

    #[test]
    fn initials_work() {
        assert_eq!(initials("Visual Studio Code"), "VS");
        assert_eq!(initials("7-Zip"), "7Z");
        assert_eq!(initials("Audacity 3.6.4"), "Au");
        assert_eq!(initials("GIMP 2.10"), "Gi");
        assert_eq!(initials(""), "?");
    }

    #[test]
    fn quoted_command() {
        let (e, a) = split_command(r#""C:\Program Files\X\uninst.exe" /S"#, |_| false);
        assert_eq!(e, r"C:\Program Files\X\uninst.exe");
        assert_eq!(a, "/S");
    }

    #[test]
    fn unquoted_command_with_spaces() {
        let exists = |p: &str| p == r"C:\Program Files\My App\unins000.exe";
        let (e, a) = split_command(r"C:\Program Files\My App\unins000.exe /SILENT", exists);
        assert_eq!(e, r"C:\Program Files\My App\unins000.exe");
        assert_eq!(a, "/SILENT");
    }

    #[test]
    fn env_and_icons() {
        std::env::set_var("SILGI_TEST_DIR", r"C:\Win");
        assert_eq!(expand_env(r"%SILGI_TEST_DIR%\x.exe"), r"C:\Win\x.exe");
        assert_eq!(expand_env("100%"), "100%");
        assert_eq!(
            parse_icon_path(r#""C:\a b\app.exe",2"#),
            Some((r"C:\a b\app.exe".to_string(), 2))
        );
        assert_eq!(parse_icon_path(r"C:\x\a.ico"), Some((r"C:\x\a.ico".to_string(), 0)));
        assert_eq!(parse_icon_path(""), None);
    }

    #[test]
    fn msi() {
        assert!(is_msi_command("MsiExec.exe /I{1234}"));
        assert!(is_msi_command(r#""C:\Windows\System32\msiexec.exe" /X{1}"#));
        assert!(!is_msi_command(r"C:\x\uninstall.exe"));
        assert_eq!(msi_uninstall_args("/I{ABC}", false), "/X{ABC}");
        assert_eq!(msi_uninstall_args("/I{ABC} /qb", true), "/X{ABC} /qn /norestart");
    }

    #[test]
    fn tokens() {
        assert_eq!(name_tokens("Mozilla Firefox (x64 tr)"), vec!["mozillafirefox", "mozilla"]);
        assert_eq!(name_tokens("7-Zip 23.01 (x64)"), vec!["7zip"]);
        assert_eq!(name_tokens("VLC media player"), vec!["vlcmediaplayer", "vlc"]);
        assert_eq!(name_tokens("Notepad++ v8.6"), vec!["notepad"]);
        let t = name_tokens("Microsoft Visual Studio Code");
        assert!(!t.contains(&"microsoft".to_string()));
    }

    #[test]
    fn safety_paths() {
        assert!(!is_safe_to_delete(r"C:\"));
        assert!(!is_safe_to_delete(r"C:\Windows\System32\foo"));
        assert!(!is_safe_to_delete(r"C:\Program Files"));
        assert!(!is_safe_to_delete(r"C:\Program Files\Common Files"));
        assert!(!is_safe_to_delete(r"C:\Users\serhat"));
        assert!(!is_safe_to_delete(r"C:\Users\serhat\AppData"));
        assert!(!is_safe_to_delete(r"C:\Users\serhat\AppData\Local"));
        assert!(!is_safe_to_delete(r"C:\Users\serhat\Desktop"));
        assert!(!is_safe_to_delete(r"C:\Program Files\Microsoft"));
        assert!(is_safe_to_delete(r"C:\Program Files\VideoLAN"));
        assert!(is_safe_to_delete(r"C:\Users\serhat\AppData\Roaming\vlc"));
        assert!(is_safe_to_delete(r"C:\Users\serhat\Desktop\VLC.lnk"));
    }

    #[test]
    fn safety_registry() {
        assert!(!is_safe_registry_key(r"SOFTWARE"));
        assert!(!is_safe_registry_key(r"SOFTWARE\Microsoft\Office"));
        assert!(!is_safe_registry_key(r"SOFTWARE\Classes\foo"));
        assert!(!is_safe_registry_key(r"SOFTWARE\Policies"));
        assert!(is_safe_registry_key(r"SOFTWARE\VideoLAN"));
        assert!(is_safe_registry_key(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\VLC media player"
        ));
    }

    #[test]
    fn matching() {
        let t = name_tokens("VLC media player");
        assert_eq!(match_confidence("VLC Media Player", &t), Some(Confidence::High));
        assert_eq!(match_confidence("Microsoft", &t), None);
        let t = name_tokens("Mozilla Firefox");
        assert_eq!(match_confidence("Mozilla Firefox", &t), Some(Confidence::High));
        assert_eq!(match_confidence("Mozilla", &t), None); // korumalı ad
        assert_eq!(match_confidence("Firefox", &t), None);
    }

    #[test]
    fn scan_tokens_publisher_folder() {
        let s = scan_tokens("Mozilla Firefox (x64 tr)", "Mozilla");
        assert!(s.publisher_dirs.contains(&"mozilla".to_string()));
        assert!(s.inner.contains(&"firefox".to_string()));
        assert_eq!(match_confidence("Firefox", &s.inner), Some(Confidence::High));
    }
}
