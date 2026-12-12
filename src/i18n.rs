//! Basit iki dilli destek (Türkçe / English).
//! Rust tarafındaki metinler `t("Türkçe", "English")` ile seçilir;
//! arayüzde aynı işi `L.t(...)` yapar.

/// `tf!("{} öge", "{} items", n)`: dile göre format!.
macro_rules! tf {
    ($tr:literal, $en:literal $(, $a:expr)* $(,)?) => {
        if $crate::i18n::is_en() { format!($en $(, $a)*) } else { format!($tr $(, $a)*) }
    };
}

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}

pub fn is_en() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn t<'a>(tr: &'a str, en: &'a str) -> &'a str {
    if is_en() {
        en
    } else {
        tr
    }
}

/// Ayar boşsa sistem diline bak: Türkçe değilse İngilizce.
pub fn resolve(setting: &str) -> bool {
    match setting {
        "en" => true,
        "tr" => false,
        _ => !system_is_turkish(),
    }
}

#[cfg(windows)]
fn system_is_turkish() -> bool {
    // LANG_TURKISH = 0x1F (birincil dil kimliği alt 10 bittir)
    let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    (id & 0x3ff) == 0x1f
}

#[cfg(not(windows))]
fn system_is_turkish() -> bool {
    std::env::var("LANG").map(|l| l.starts_with("tr")).unwrap_or(true)
}
