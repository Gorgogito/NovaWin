//! Один экземпляр диспетчера задач: второй запуск поднимает уже открытое окно, а не открывает второе.
//! Ключ — именованный мьютекс в сеансе (`Local\`); окно ищем по свойству окна, а если экземпляр старой
//! сборки — по заголовку. Ни то, ни другое не требует доступа к чужому процессу: перезапуск с правами
//! администратора идёт через границу целостности (UAC), где `OpenProcess` уже не работает.
use std::{
    mem, ptr,
    sync::atomic::{AtomicIsize, Ordering},
};
use winapi::{
    shared::{
        minwindef::{BOOL, FALSE, LPARAM, TRUE},
        windef::{HWND, RECT},
        winerror::ERROR_ALREADY_EXISTS,
    },
    um::{
        errhandlingapi::GetLastError,
        handleapi::CloseHandle,
        processthreadsapi::GetCurrentProcessId,
        synchapi::CreateMutexW,
        winnt::HANDLE,
        winuser::*,
    },
};

/// Мьютекс в пространстве имён сеанса: у каждого пользователя свой диспетчер задач, и это правильно.
const MUTEX: &str = "Local\\RTaskMgr-SingleInstance";
/// Сообщение «покажи окно»: его посылает второй запуск первому.
const ACTIVATE: &str = "RTaskMgr-Activate-Window";
/// Свойство главного окна — метка, по которой второй запуск находит окно первого, не трогая его процесс.
const MARK: &str = "RTaskMgr-Main-Window";

/// Дескриптор мьютекса живёт до конца процесса — систему сама закроет его при выходе.
static HELD: AtomicIsize = AtomicIsize::new(0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn claim_named(name: &str) -> bool {
    unsafe {
        let h = CreateMutexW(ptr::null_mut(), FALSE, wide(name).as_ptr());
        let err = GetLastError();
        if h.is_null() {
            // ERROR_ACCESS_DENIED: мьютекс создан процессом с более высокими правами (запуск через UAC) —
            // значит, экземпляр уже есть, и мы не имеем права даже открыть его объект.
            return false;
        }
        if err == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            return false;
        }
        HELD.store(h as isize, Ordering::SeqCst);
        true
    }
}

/// true — мы единственный экземпляр; false — диспетчер задач уже запущен (в этом же сеансе).
pub fn claim() -> bool {
    claim_named(MUTEX)
}

/// Помечает главное окно свойством: так его находит второй запуск, даже если первый работает с правами
/// администратора (чужой процесс тогда недоступен, а свойство окна — доступно).
pub fn mark_window(hwnd: HWND) {
    unsafe { SetPropW(hwnd, wide(MARK).as_ptr(), 1 as HANDLE) };
}

struct Find {
    me: u32,
    found: HWND,
}

unsafe extern "system" fn find_cb(hwnd: HWND, l: LPARAM) -> BOOL {
    unsafe {
        let f = &mut *(l as *mut Find);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != f.me && !GetPropW(hwnd, wide(MARK).as_ptr()).is_null() {
            f.found = hwnd;
            return FALSE; // нашли — обход заканчиваем
        }
        TRUE
    }
}

/// Поднимает окно уже запущенного экземпляра: разворачивает из трея/с панели задач и отдаёт фокус.
/// false — окно не нашлось (например, первый экземпляр ещё стартует) — тогда просто выходим.
pub fn activate_existing(title: &str) -> bool {
    let me = unsafe { GetCurrentProcessId() };
    let mut f = Find { me, found: ptr::null_mut() };
    unsafe { EnumWindows(Some(find_cb), &mut f as *mut Find as LPARAM) };
    // помеченного окна нет (экземпляр старой сборки) — берём по заголовку
    let hwnd = if f.found.is_null() { unsafe { FindWindowW(ptr::null(), wide(title).as_ptr()) } } else { f.found };
    if hwnd.is_null() {
        return false;
    }
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else {
            ShowWindow(hwnd, SW_SHOW);
        }
        // просим приложение показать себя «по-своему» (свежие цифры, сброс таймера); из процесса с низкой
        // целостностью UIPI это сообщение может не дойти — тогда работает ShowWindow выше
        let m = RegisterWindowMessageW(wide(ACTIVATE).as_ptr());
        if m != 0 {
            PostMessageW(hwnd, m, 0, 0);
        }
        SetForegroundWindow(hwnd);
        // Windows вправе не отдать фокус фоновому процессу — тогда хотя бы мигаем в панели задач
        let mut fi: FLASHWINFO = mem::zeroed();
        fi.cbSize = mem::size_of::<FLASHWINFO>() as u32;
        fi.hwnd = hwnd;
        fi.dwFlags = FLASHW_ALL | FLASHW_TIMERNOFG;
        fi.uCount = 2;
        FlashWindowEx(&mut fi);
    }
    true
}

/// Идентификатор сообщения «покажи окно» для уже работающего экземпляра. 0 — не зарегистрировалось.
pub fn activate_message() -> u32 {
    unsafe { RegisterWindowMessageW(wide(ACTIVATE).as_ptr()) }
}

/// Where to open a window saved at `pos` (logical pixels). A monitor left of or above the main one has negative coordinates;
/// if no monitor shows the title bar there any more (unplugged), the window moves back to the main one.
pub fn usable_position(pos: (i32, i32), width: i32, scale: f64) -> (i32, i32) {
    let px = |v: i32| (f64::from(v) * scale) as i32;
    let title = RECT { left: px(pos.0), top: px(pos.1), right: px(pos.0 + width), bottom: px(pos.1 + TITLE) };
    let shown = unsafe {
        let mut mi: MONITORINFO = mem::zeroed();
        mi.cbSize = mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromRect(&title, MONITOR_DEFAULTTONULL), &mut mi) != 0 && can_grab(&title, &mi.rcMonitor, scale)
    };
    if shown { pos } else { (pos.0.clamp(-200, 6000), pos.1.clamp(0, 4000)) }
}

const TITLE: i32 = 32; // height of a title bar, logical pixels

/// Is enough of the title bar on this monitor to drag the window by it? The three buttons at its right end take about 140 pixels.
fn can_grab(title: &RECT, monitor: &RECT, scale: f64) -> bool {
    let w = title.right.min(monitor.right) - title.left.max(monitor.left);
    let h = title.bottom.min(monitor.bottom) - title.top.max(monitor.top);
    f64::from(w) >= 200.0 * scale && f64::from(h) >= f64::from(TITLE / 2) * scale
}

/// After a display change (e.g. RDP), we can find the normal window at the minimized coordinates
/// (-32000, -32000). SW_RESTORE alone then succeeds without showing any pixels.
/// Check the restored HWND against all monitors, including those left of the primary.
pub fn ensure_on_screen(hwnd: HWND) {
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 || IsZoomed(hwnd) != 0
            || !MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL).is_null() {
            return;
        }
        let mut r = mem::zeroed();
        if GetWindowRect(hwnd, &mut r) == 0 || r.right <= r.left || r.bottom <= r.top {
            return;
        }
        let place = novawin_common::place::centered(r.right - r.left, r.bottom - r.top);
        SetWindowPos(hwnd, ptr::null_mut(), place.x, place.y, place.w, place.h, SWP_NOACTIVATE | SWP_NOZORDER);
    }
}

/// The place of a window inside the work area, or `None` when it stays as it is: a window larger than the work area always
/// moves, one that only sticks out does when nobody placed it (`first`: the default position of a first run).
fn fitted(w: &RECT, work: &RECT, first: bool) -> Option<[i32; 4]> {
    let (ww, wh) = (work.right - work.left, work.bottom - work.top);
    let (cx, cy) = (w.right - w.left, w.bottom - w.top);
    let out = w.right > work.right || w.bottom > work.bottom;
    if cx <= ww && cy <= wh && !(first && out) {
        return None;
    }
    let (nx, ny) = (cx.min(ww), cy.min(wh));
    Some([w.left.min(work.right - nx).max(work.left), w.top.min(work.bottom - ny).max(work.top), nx, ny])
}

/// On a small screen (1024x768) the default size does not fit: the bottom of the window was under the taskbar.
pub fn fit_to_screen(hwnd: HWND, first: bool) {
    unsafe {
        let mut r = mem::zeroed();
        let mut mi: MONITORINFO = mem::zeroed();
        mi.cbSize = mem::size_of::<MONITORINFO>() as u32;
        if IsIconic(hwnd) != 0 || IsZoomed(hwnd) != 0 || GetWindowRect(hwnd, &mut r) == 0
            || GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
            return;
        }
        if let Some([x, y, w, h]) = fitted(&r, &mi.rcWork, first) {
            SetWindowPos(hwnd, ptr::null_mut(), x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_larger_than_the_work_area_is_fitted() {
        let work = RECT { left: 0, top: 0, right: 1024, bottom: 720 };
        let win = |x: i32, y: i32, w: i32, h: i32| RECT { left: x, top: y, right: x + w, bottom: y + h };
        assert_eq!(fitted(&win(150, 60, 1016, 779), &work, false), Some([8, 0, 1016, 720]));
        assert_eq!(fitted(&win(150, 60, 860, 600), &work, true), None);
        assert_eq!(fitted(&win(200, 200, 860, 600), &work, true), Some([164, 120, 860, 600]));
        assert_eq!(fitted(&win(200, 200, 860, 600), &work, false), None, "the user put it there");
        assert_eq!(fitted(&win(-300, 10, 860, 600), &work, false), None);
    }

    #[test]
    fn a_saved_position_needs_a_title_bar_to_grab() {
        let left = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
        let main = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let title = |x: i32, y: i32| RECT { left: x, top: y, right: x + 860, bottom: y + TITLE };
        assert!(can_grab(&title(-1700, 100), &left, 1.0));
        assert!(can_grab(&title(-200, 100), &main, 1.0));
        assert!(!can_grab(&title(-1700, 100), &main, 1.0));
        assert!(!can_grab(&title(-859, 100), &main, 1.0), "one column of pixels is not enough");
        assert!(!can_grab(&title(100, -31), &main, 1.0), "nor is one row");
        assert!(!can_grab(&title(-725, 100), &main, 1.0), "135 pixels on the right are only the window buttons");
        // no monitor there: back to the main one
        assert_eq!(usable_position((-15000, -15000), 860, 1.0), (-200, 0), "the title bar is on the screen again");
        assert_eq!(usable_position((40, 40), 860, 1.0), (40, 40));
    }

    #[test]
    fn recover_stranded_rdp_window_without_moving_usable_windows() {
        unsafe {
            // A real top-level window, isolated from the running Task Manager and its settings.
            let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, wide("STATIC").as_ptr(), ptr::null(),
                WS_OVERLAPPEDWINDOW, -32000, -32000, 860, 560, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
            assert!(!hwnd.is_null());
            struct TestWindow(HWND);
            impl Drop for TestWindow {
                fn drop(&mut self) { unsafe { DestroyWindow(self.0); } }
            }
            let _window = TestWindow(hwnd);
            let bounds = || {
                let mut r = mem::zeroed();
                assert_ne!(GetWindowRect(hwnd, &mut r), 0);
                (r.left, r.top, r.right, r.bottom)
            };
            let offscreen = bounds();
            ensure_on_screen(hwnd);
            assert_eq!(bounds(), offscreen, "hidden tray window must stay put");
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(hwnd, ptr::null_mut(), -32000, -32000, 860, 560, SWP_NOZORDER | SWP_NOACTIVATE);
            assert!(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL).is_null());
            ensure_on_screen(hwnd);
            assert!(!MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL).is_null(), "RDP restore left the window at {:?}", bounds());
            let (x, y, _, _) = bounds();
            SetWindowPos(hwnd, ptr::null_mut(), x + 12, y + 9, 420, 300, SWP_NOZORDER | SWP_NOACTIVATE);
            let good = bounds();
            ensure_on_screen(hwnd);
            assert_eq!(bounds(), good);
            ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
            ensure_on_screen(hwnd);
            assert_ne!(IsIconic(hwnd), 0);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(hwnd, ptr::null_mut(), -32000, -32000, 4200, 2500, SWP_NOZORDER | SWP_NOACTIVATE);
            ensure_on_screen(hwnd);
            assert!(!MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL).is_null());
        }
    }

    #[test]
    fn mutex_is_taken_only_once() {
        // своё имя на процесс: не мешаем настоящему диспетчеру, если он запущен
        let name = format!("Local\\RTaskMgr-Test-{}", std::process::id());
        assert!(claim_named(&name), "первый запрос должен взять мьютекс");
        assert!(!claim_named(&name), "второй запрос должен увидеть занятый мьютекс");
    }
}
