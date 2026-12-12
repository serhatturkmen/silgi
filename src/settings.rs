//! Basit ayar dosyası: %LOCALAPPDATA%\Silgi\ayarlar.ini

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub dark: bool,
    pub quiet: bool,
    pub restore: bool,
    pub scan: bool,
    /// "tr", "en" ya da boş (sistem dili)
    pub lang: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { dark: true, quiet: false, restore: false, scan: true, lang: String::new() }
    }
}

fn path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Silgi").join("ayarlar.ini")
}

impl Settings {
    pub fn parse(text: &str) -> Self {
        let mut s = Settings::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let on = matches!(v.trim(), "1" | "true" | "evet");
            match k.trim() {
                "koyu_tema" => s.dark = on,
                "sessiz" => s.quiet = on,
                "geri_yukleme" => s.restore = on,
                "kalinti_tara" => s.scan = on,
                "dil" => s.lang = v.trim().to_string(),
                _ => {}
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        let b = |x: bool| if x { "1" } else { "0" };
        format!(
            "koyu_tema={}\nsessiz={}\ngeri_yukleme={}\nkalinti_tara={}\ndil={}\n",
            b(self.dark),
            b(self.quiet),
            b(self.restore),
            b(self.scan),
            self.lang
        )
    }

    pub fn load() -> Self {
        std::fs::read_to_string(path()).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    pub fn save(&self) {
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(p, self.to_text());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let s = Settings { dark: false, quiet: true, restore: true, scan: false, lang: "en".into() };
        assert_eq!(Settings::parse(&s.to_text()), s);
        assert_eq!(Settings::parse(""), Settings::default());
    }
}
