//! İşletim sistemine dokunan her şey burada. Windows dışında (geliştirme ve
//! testler için) örnek verilerle çalışan bir demo uygulaması kullanılır.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(not(windows))]
mod demo;
#[cfg(not(windows))]
pub use self::demo::*;

/// Kaldırıcının sonucu.
#[derive(Debug)]
pub enum Outcome {
    /// Program kayıtlardan kalktı.
    Removed,
    /// Kaldırıcı bitti ama kayıt duruyor (iptal edilmiş olabilir).
    StillPresent,
    /// Kaldırıcı hiç çalışmadı.
    Failed(String),
}

/// Kalıntı yedeklerinin (ve kayıt dışa aktarımlarının) tutulduğu klasör.
pub fn backup_dir() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Silgi").join("yedekler")
}
