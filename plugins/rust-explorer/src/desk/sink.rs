//! The desktop stays under every window. Windows keeps only Explorer's own desktop there: a program that sends its window to
//! the bottom (7 Sidebar and other gadgets that are not "always on top") put it under ours, where nobody could see it.
use super::*;

const TIMER: usize = 12;

pub fn start(h: HWND) {
    unsafe { SetTimer(h, TIMER, 500, Some(tick)) };
}

/// Another desktop, or the layer of a wallpaper program: these belong under our window or fight for the same place.
fn is_backdrop(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW")
}

unsafe extern "system" fn tick(h: HWND, _: u32, _: usize, _: u32) {
    unsafe {
        let mut w = GetWindow(h, GW_HWNDNEXT);
        while !w.is_null() {
            if IsWindowVisible(w) != 0 && IsIconic(w) == 0 {
                let mut name = [0u16; 32];
                let n = GetClassNameW(w, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
                if !is_backdrop(&String::from_utf16_lossy(&name[..n])) {
                    SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                    return;
                }
            }
            w = GetWindow(w, GW_HWNDNEXT);
        }
    }
}
