//! Explorer's own taskbar after our bar is gone: the mode it keeps in the registry, and a taskbar left half built.

use super::explorer::{ensure_explorer_shell, explorer_shell, mark_autostart_done, wait};
use crate::{proc, reg};
use windows_sys::Win32::{Foundation::{HWND, RECT}, UI::WindowsAndMessaging::{FindWindowExW, GetWindowRect}};

const EXPLORER: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer";
const REG_BINARY: u32 = 3;
/// The byte of a `StuckRects3` value that holds the mode, and its auto-hide bit.
const MODE: usize = 8;
const AUTOHIDE: u8 = 1;

/// `data` (a `StuckRects3` value) with auto-hide on or off; `None` when it says so already or is not such a value.
fn with_autohide(data: &[u8], on: bool) -> Option<Vec<u8>> {
    let old = *data.get(MODE)?;
    let new = if on { old | AUTOHIDE } else { old & !AUTOHIDE };
    (new != old).then(|| {
        let mut v = data.to_vec();
        v[MODE] = new;
        v
    })
}

/// Writes the user's auto-hide choice where Explorer reads it at start. Explorer saves its mode at sign-out, so after a
/// restart with our bar up the registry holds the auto-hide the bar asked for, and `ABM_SETSTATE` does not change it: the
/// next Explorer came up with a hidden taskbar although the bar was removed.
pub fn save_taskbar_autohide(on: bool) {
    for key in ["StuckRects3", "MMStuckRects3"] {
        let key = format!(r"{EXPLORER}\{key}");
        for (name, ty, data) in reg::values(&key) {
            if let Some(new) = with_autohide(&data, on).filter(|_| ty == REG_BINARY) {
                let _ = reg::set_value(&key, &name, ty, &new);
            }
        }
    }
}

fn child(parent: HWND, class: &str) -> HWND {
    let class: Vec<u16> = class.encode_utf16().chain([0]).collect();
    unsafe { FindWindowExW(parent, std::ptr::null_mut(), class.as_ptr(), std::ptr::null()) }
}

/// Explorer's taskbar exists but its notification area has no size: it was hidden while Explorer was still building it.
/// Such a taskbar stays an empty strip for good; showing it again or changing its mode does not help.
fn half_built() -> bool {
    let tray = child(std::ptr::null_mut(), "Shell_TrayWnd");
    if tray.is_null() {
        return false;
    }
    let area = child(tray, "TrayNotifyWnd");
    let mut r: RECT = unsafe { std::mem::zeroed() };
    !area.is_null() && unsafe { GetWindowRect(area, &mut r) } != 0 && (r.right <= r.left || r.bottom <= r.top)
}

/// After Explorer's taskbar was given back: starts Explorer again when its taskbar is still half built after five seconds.
/// Call it with our bar gone, or the bar would hide the new taskbar too.
pub fn repair_taskbar() {
    wait(50, || !half_built());
    if half_built() && explorer_shell() {
        mark_autostart_done();
        proc::kill_shell_explorers();
        ensure_explorer_shell();
    }
}

#[cfg(test)]
mod tests {
    use super::with_autohide;

    #[test]
    fn only_the_auto_hide_bit_changes() {
        let mut v = vec![0x30, 0, 0, 0, 0xFE, 0xFF, 0xFF, 0xFF, 3, 0, 0, 0, 3];
        let off = with_autohide(&v, false).unwrap();
        assert_eq!(off[8], 2);
        assert_eq!(with_autohide(&off, true).unwrap(), v);
        assert_eq!(with_autohide(&off, false), None); // nothing to write
        v.truncate(8);
        assert_eq!(with_autohide(&v, true), None); // not a taskbar value
    }
}
