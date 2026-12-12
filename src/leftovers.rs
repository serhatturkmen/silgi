//! Dosya sistemi kalıntılarını bulur. Platformdan bağımsızdır; tarama
//! kökleri dışarıdan verilir, böylece geçici klasörlerle test edilebilir.

use crate::model::{
    dir_size, is_safe_to_delete, match_confidence, normalize, scan_tokens, Confidence, Kind,
    Leftover, LeftoverKind, Program,
};
use std::path::{Path, PathBuf};

pub struct ScanRoots {
    /// Program Files, ProgramData, AppData gibi klasörler.
    pub dirs: Vec<PathBuf>,
    /// Başlat menüsü ve masaüstü gibi kısayol klasörleri.
    pub shortcut_dirs: Vec<PathBuf>,
}

pub fn scan_files(p: &Program, roots: &ScanRoots) -> Vec<Leftover> {
    if p.kind == Kind::Store {
        return Vec::new();
    }
    let tokens = scan_tokens(&p.name, &p.publisher);
    let mut found: Vec<(PathBuf, LeftoverKind, Confidence)> = Vec::new();

    // 1) Kurulum klasörü: en güvenilir ipucu.
    let loc = p.install_location.trim().trim_matches('"');
    if !loc.is_empty() {
        let path = PathBuf::from(loc);
        if path.is_dir() {
            found.push((path, LeftoverKind::Folder, Confidence::High));
        }
    }

    // 2) Bilinen kök klasörler.
    for root in &roots.dirs {
        let Ok(entries) = std::fs::read_dir(root) else { continue };
        for e in entries.flatten() {
            if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(c) = match_confidence(&name, &tokens.top) {
                found.push((e.path(), LeftoverKind::Folder, c));
                continue;
            }
            // Yayıncı klasörüne gir: "AppData\Roaming\Mozilla\Firefox"
            if tokens.publisher_dirs.contains(&normalize(&name)) {
                let Ok(children) = std::fs::read_dir(e.path()) else { continue };
                for c in children.flatten() {
                    if !c.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        continue;
                    }
                    let cname = c.file_name().to_string_lossy().to_string();
                    if let Some(conf) = match_confidence(&cname, &tokens.inner) {
                        found.push((c.path(), LeftoverKind::Folder, conf));
                    }
                }
            }
        }
    }

    // 3) Kısayollar ve başlat menüsü klasörleri.
    let mut all_tokens = tokens.top.clone();
    all_tokens.extend(tokens.inner.iter().cloned());
    for dir in &roots.shortcut_dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            if is_dir {
                if let Some(c) = match_confidence(&stem, &all_tokens) {
                    found.push((path, LeftoverKind::Folder, c));
                }
            } else if path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("lnk") || x.eq_ignore_ascii_case("url"))
            {
                if let Some(c) = match_confidence(&stem, &all_tokens) {
                    found.push((path, LeftoverKind::File, c));
                }
            }
        }
    }

    finalize(found, &p.name)
}

/// Tekrarları ve başka bir sonucun içinde kalan yolları atar, güvenlik
/// kontrolünden geçmeyenleri eler ve boyutları hesaplar.
fn finalize(mut found: Vec<(PathBuf, LeftoverKind, Confidence)>, program: &str) -> Vec<Leftover> {
    found.sort_by_key(|(p, _, c)| (p.as_os_str().len(), *c));
    let mut kept: Vec<(PathBuf, LeftoverKind, Confidence)> = Vec::new();
    for (path, kind, conf) in found {
        let s = path.to_string_lossy().to_string();
        if !is_safe_to_delete(&s) {
            continue;
        }
        let key = s.to_lowercase();
        let nested = kept.iter().any(|(k, _, _)| {
            let kl = k.to_string_lossy().to_lowercase();
            key == kl || is_inside(&key, &kl)
        });
        if !nested {
            kept.push((path, kind, conf));
        }
    }
    kept.into_iter()
        .map(|(path, kind, confidence)| {
            let size_bytes = match kind {
                LeftoverKind::Folder => dir_size(&path, 200_000),
                _ => std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
            };
            Leftover {
                kind,
                path: path.to_string_lossy().to_string(),
                reg: None,
                size_bytes,
                confidence,
                program: program.to_string(),
            }
        })
        .collect()
}

fn is_inside(child: &str, parent: &str) -> bool {
    let parent = parent.trim_end_matches(['\\', '/']);
    child.len() > parent.len()
        && child.starts_with(parent)
        && matches!(child.as_bytes()[parent.len()], b'\\' | b'/')
}

#[allow(dead_code)]
pub fn exists(p: &str) -> bool {
    Path::new(p).exists()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Kind;

    fn program(name: &str, publisher: &str, loc: &str) -> Program {
        Program {
            id: name.into(),
            kind: Kind::Desktop,
            name: name.into(),
            publisher: publisher.into(),
            version: String::new(),
            size_kb: 0,
            install_date: String::new(),
            install_location: loc.into(),
            uninstall_cmd: String::new(),
            quiet_uninstall_cmd: String::new(),
            icon_path: String::new(),
            reg: None,
            package_full_name: String::new(),
        }
    }

    #[test]
    fn finds_folders_and_shortcuts() {
        let base = std::env::temp_dir().join(format!("silgi-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let pf = base.join("users/serhat/pf");
        let roaming = base.join("users/serhat/roaming");
        let start = base.join("users/serhat/start");
        for d in [
            pf.join("VideoLAN/VLC"),
            roaming.join("vlc"),
            roaming.join("Mozilla/Firefox/Profiles"),
            roaming.join("Mozilla/Thunderbird"),
            roaming.join("Microsoft"),
            start.join("VideoLAN"),
        ] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(pf.join("VideoLAN/VLC/vlc.exe"), b"1234").unwrap();
        std::fs::write(start.join("VLC media player.lnk"), b"x").unwrap();

        let roots = ScanRoots { dirs: vec![pf.clone(), roaming.clone()], shortcut_dirs: vec![start.clone()] };

        let vlc = program("VLC media player", "VideoLAN", &pf.join("VideoLAN/VLC").to_string_lossy());
        let res = scan_files(&vlc, &roots);
        let paths: Vec<String> = res.iter().map(|l| l.path.replace('\\', "/")).collect();
        assert!(paths.iter().any(|p| p.ends_with("VideoLAN/VLC")), "{paths:?}");
        assert!(paths.iter().any(|p| p.ends_with("VLC media player.lnk")), "{paths:?}");
        assert!(!paths.iter().any(|p| p.ends_with("Microsoft")));
        let vlc_dir = res.iter().find(|l| l.path.replace('\\', "/").ends_with("VideoLAN/VLC")).unwrap();
        assert_eq!(vlc_dir.size_bytes, 4);

        let ff = program("Mozilla Firefox (x64 tr)", "Mozilla", "");
        let res = scan_files(&ff, &roots);
        let paths: Vec<String> = res.iter().map(|l| l.path.replace('\\', "/")).collect();
        assert!(paths.iter().any(|p| p.ends_with("Mozilla/Firefox")), "{paths:?}");
        assert!(!paths.iter().any(|p| p.ends_with("Thunderbird")));
        assert!(!paths.iter().any(|p| p.ends_with("Mozilla")));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn nested_results_are_merged() {
        assert!(is_inside(r"c:\a\b\c", r"c:\a\b"));
        assert!(!is_inside(r"c:\a\bc", r"c:\a\b"));
    }
}
