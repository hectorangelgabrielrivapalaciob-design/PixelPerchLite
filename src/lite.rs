//! Lite mode, for slow PCs and Windows 10: the same look, but the app looks
//! less often at what the PC is doing. On by default before Windows 11
//! (`[general] lite` in config.toml sets it by hand). Also says which Windows
//! this is, as the Mica and blur of Windows 11 don't exist before it.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// The first build of Windows 11.
pub const WINDOWS_11: u32 = 22000;
/// The first build with Mica behind a window (Windows 11 22H2).
pub const MICA: u32 = 22621;

static ON: AtomicBool = AtomicBool::new(false);

/// From the config, at the start and at every change.
pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// `usual`, or `slow` in lite mode.
pub fn pick<T>(usual: T, slow: T) -> T {
    choose(on(), usual, slow)
}

fn choose<T>(lite: bool, usual: T, slow: T) -> T {
    if lite { slow } else { usual }
}

/// Windows' build number, as the system itself says it (not the manifest's).
pub fn windows_build() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| {
        use windows::Wdk::System::SystemServices::RtlGetVersion;
        use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
        let mut v = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
        let _ = unsafe { RtlGetVersion(&mut v) };
        v.dwBuildNumber
    })
}

/// Lite mode starts on before Windows 11, where PCs like this are common.
pub fn default_on() -> bool {
    windows_build() < WINDOWS_11
}

/// Windows draws Mica behind windows (Windows 11 22H2 and later).
pub fn has_mica() -> bool {
    windows_build() >= MICA
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lite_mode_takes_the_slower_value() {
        assert_eq!(choose(false, 100, 200), 100);
        assert_eq!(choose(true, 100, 200), 200);
    }
}
