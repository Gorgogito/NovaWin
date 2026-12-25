//! Other programs' docked bars (7 Sidebar, a dock, a launcher): the space they reserve with SHAppBarMessage.
//! Every such call comes to our "Shell_TrayWnd" first. With Explorer running it is handed on and only written down here;
//! without Explorer nobody else keeps the list, so the bar answers itself. Either way the work area the bar sets leaves that
//! space free: before, maximized windows went under the sidebar.

use super::*;

/// Posted to the bar when the reserved space changed.
pub(crate) const APPBARS_CHANGED: u32 = WM_APP + 47;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct AppBar {
    hwnd: isize,
    callback: u32,
    edge: u32,
    /// Empty until the program sets its place.
    rc: [i32; 4],
}

thread_local! {
    static LIST: std::cell::RefCell<Vec<AppBar>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Whether the bar takes a sane strip of this monitor: some programs set a rectangle as large as the screen, or a stale one.
fn on(m: [i32; 4], a: &AppBar) -> bool {
    let [l, t, r, b] = a.rc;
    let (x, y) = (l + (r - l) / 2, t + (b - t) / 2);
    let thick = if matches!(a.edge, ABE_LEFT | ABE_RIGHT) { (r - l, m[2] - m[0]) } else { (b - t, m[3] - m[1]) };
    r > l && b > t && (m[0]..m[2]).contains(&x) && (m[1]..m[3]).contains(&y) && thick.0 <= thick.1 / 2
}

/// What the bars in `list` leave of `work` on the monitor `m`.
fn left_by(list: &[AppBar], m: [i32; 4], mut work: [i32; 4]) -> [i32; 4] {
    for a in list.iter().filter(|a| on(m, a)) {
        match a.edge {
            ABE_LEFT => work[0] = work[0].max(a.rc[2]),
            ABE_TOP => work[1] = work[1].max(a.rc[3]),
            ABE_RIGHT => work[2] = work[2].min(a.rc[0]),
            _ => work[3] = work[3].min(a.rc[1]),
        }
    }
    work
}

/// Where a bar that asks for `rc` on `edge` may stand inside `area`: moved off what is taken there, its thickness kept.
fn fit(edge: u32, mut rc: [i32; 4], area: [i32; 4]) -> [i32; 4] {
    let (near, far, side) = match edge {
        ABE_LEFT => (0, 2, true),
        ABE_RIGHT => (2, 0, true),
        ABE_TOP => (1, 3, false),
        _ => (3, 1, false),
    };
    let start = near < far;
    let push = if start { (area[near] - rc[near]).max(0) } else { (area[near] - rc[near]).min(0) };
    rc[near] += push;
    rc[far] = if start { (rc[far] + push).min(area[far]) } else { (rc[far] + push).max(area[far]) };
    let (a, b) = if side { (1, 3) } else { (0, 2) };
    rc[a] = rc[a].max(area[a]);
    rc[b] = rc[b].min(area[b]);
    rc
}

/// What the other programs' bars leave of `work` on the monitor `m`.
pub(crate) fn leave(m: [i32; 4], work: [i32; 4]) -> [i32; 4] {
    LIST.with_borrow(|l| left_by(l, m, work))
}

/// Runs `f` on shell32's shared copy of the caller's APPBARDATA (uEdge at 0x0C, rc at 0x10).
pub(crate) unsafe fn with_shared(h: usize, pid: u32, f: impl FnOnce(*mut u8)) -> bool {
    if h == 0 || pid == 0 {
        return false;
    }
    let lib = LoadLibraryW(wide("shlwapi.dll").as_ptr());
    if lib.is_null() {
        return false;
    }
    let (Some(lock), Some(unlock)) = (GetProcAddress(lib, c"SHLockShared".as_ptr().cast()), GetProcAddress(lib, c"SHUnlockShared".as_ptr().cast())) else {
        return false;
    };
    let lock: unsafe extern "system" fn(HANDLE, u32) -> *mut core::ffi::c_void = std::mem::transmute(lock);
    let unlock: unsafe extern "system" fn(*mut core::ffi::c_void) -> i32 = std::mem::transmute(unlock);
    let p = lock(h as HANDLE, pid);
    if p.is_null() {
        return false;
    }
    f(p.cast());
    unlock(p);
    true
}

pub(crate) unsafe fn write_rect(base: *mut u8, rc: [i32; 4]) {
    for (i, v) in rc.into_iter().enumerate() {
        base.add(0x10 + i * 4).cast::<i32>().write_unaligned(v);
    }
}

/// The caller's bar as written in the message: hWnd at 4, uCallbackMessage at 8, uEdge at 0x0C, rc at 0x10.
fn asked(d: &[u8]) -> AppBar {
    let u = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    AppBar { hwnd: u(4) as i32 as isize, callback: u(8), edge: u(0x0C), rc: std::array::from_fn(|i| u(0x10 + i * 4) as i32) }
}

fn ours(hwnd: isize) -> bool {
    hwnd == BAR.load(Relaxed)
}

/// Tells the bar that the reserved space changed, and the other programs that they may have to move.
unsafe fn tell(from: isize) {
    PostMessageW(BAR.load(Relaxed) as HWND, APPBARS_CHANGED, 0, 0);
    moved(from);
}

/// ABN_POSCHANGED to every bar but `from`: each asks for its place again.
pub(crate) unsafe fn moved(from: isize) {
    for a in LIST.with_borrow(|l| l.clone()) {
        if a.hwnd != from && a.callback != 0 {
            PostMessageW(a.hwnd as HWND, a.callback, ABN_POSCHANGED as usize, 0);
        }
    }
}

/// Writes the bar down. true = its place changed.
fn put(list: &mut Vec<AppBar>, mut a: AppBar) -> bool {
    let Some(old) = list.iter_mut().find(|x| x.hwnd == a.hwnd) else {
        list.push(a);
        return true;
    };
    if a.callback == 0 {
        a.callback = old.callback; // only ABM_NEW has to name it
    }
    let changed = (old.edge, old.rc) != (a.edge, a.rc);
    *old = a;
    changed
}

fn drop_bar(hwnd: isize) -> bool {
    LIST.with_borrow_mut(|l| {
        let n = l.len();
        l.retain(|a| a.hwnd != hwnd);
        l.len() != n
    })
}

/// A call that Explorer has just answered: its outcome is kept. Explorer does not always count our bar while its own taskbar is
/// hidden and put the sidebar over the end of ours, so the answer is moved off our bar.
pub(crate) unsafe fn seen(d: &[u8]) {
    let Some((msg, h, pid)) = tray::appbar_request(d) else { return };
    let mut a = asked(d);
    if ours(a.hwnd) {
        return;
    }
    let changed = match msg {
        ABM_REMOVE => drop_bar(a.hwnd),
        ABM_QUERYPOS | ABM_SETPOS => {
            with_shared(h, pid, |p| {
                a.rc = std::array::from_fn(|i| p.add(0x10 + i * 4).cast::<i32>().read_unaligned());
                if let Some(m) = monitor_of(a.rc) {
                    a.rc = fit(a.edge, a.rc, own_work(m));
                    write_rect(p, a.rc);
                }
            });
            msg == ABM_SETPOS && LIST.with_borrow_mut(|l| put(l, a))
        }
        _ => false,
    };
    if changed {
        PostMessageW(BAR.load(Relaxed) as HWND, APPBARS_CHANGED, 0, 0); // Explorer tells the other programs itself
    }
}

/// Answers a call when Explorer is not there. None = not about a bar's place.
pub(crate) unsafe fn serve(d: &[u8]) -> Option<LRESULT> {
    let (msg, h, pid) = tray::appbar_request(d)?;
    let mut a = asked(d);
    if !matches!(msg, ABM_NEW | ABM_REMOVE | ABM_QUERYPOS | ABM_SETPOS) {
        return None;
    }
    if ours(a.hwnd) {
        return Some(1); // place() has its own rules, and calls moved()
    }
    match msg {
        // registered already: yes again, the program is only answering TaskbarCreated
        ABM_NEW => LIST.with_borrow_mut(|l| if !l.iter().any(|x| x.hwnd == a.hwnd) { l.push(AppBar { rc: [0; 4], ..a }) }),
        ABM_REMOVE => if drop_bar(a.hwnd) { tell(a.hwnd) },
        _ => {
            if let Some(m) = monitor_of(a.rc) {
                a.rc = fit(a.edge, a.rc, LIST.with_borrow(|l| left_by(&before(l, &a), m, own_work(m))));
                with_shared(h, pid, |p| write_rect(p, a.rc));
            }
            if msg == ABM_SETPOS && LIST.with_borrow_mut(|l| put(l, a)) {
                tell(a.hwnd);
            }
        }
    }
    Some(1)
}

unsafe fn monitor_of(rc: [i32; 4]) -> Option<[i32; 4]> {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let m = &mut mi;
    (GetMonitorInfoW(MonitorFromRect(&second::rect(rc), MONITOR_DEFAULTTONEAREST), m) != 0)
        .then_some([m.rcMonitor.left, m.rcMonitor.top, m.rcMonitor.right, m.rcMonitor.bottom])
}

/// The bars that `a` has to make room for: those of its own direction that registered earlier; a side bar also for all the
/// ones along the top and bottom, which take the whole width.
fn before(list: &[AppBar], a: &AppBar) -> Vec<AppBar> {
    let side = |x: &AppBar| matches!(x.edge, ABE_LEFT | ABE_RIGHT);
    let at = list.iter().position(|x| x.hwnd == a.hwnd).unwrap_or(list.len());
    list.iter().enumerate().filter(|(i, x)| x.hwnd != a.hwnd && if side(x) == side(a) { *i < at } else { side(a) }).map(|(_, x)| *x).collect()
}

/// Forgets the bars whose program ended without a word. The next check of the work area then gives the space back.
pub(crate) unsafe fn prune() {
    LIST.with_borrow_mut(|l| l.retain(|a| IsWindow(a.hwnd as HWND) != 0));
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: [i32; 4] = [0, 0, 2560, 1440];
    const WORK: [i32; 4] = [0, 0, 2560, 1395]; // our bar at the bottom

    fn bar(hwnd: isize, edge: u32, rc: [i32; 4]) -> AppBar {
        AppBar { hwnd, callback: 1, edge, rc }
    }

    #[test]
    fn a_sidebar_keeps_its_own_space() {
        let sidebar = bar(1, ABE_RIGHT, fit(ABE_RIGHT, [2410, 0, 2560, 1440], WORK));
        assert_eq!(sidebar.rc, [2410, 0, 2560, 1395]);
        assert_eq!(left_by(&[sidebar], M, WORK), [0, 0, 2410, 1395]);
        assert_eq!(left_by(&[bar(1, ABE_LEFT, [0, 0, 150, 1440])], M, WORK), [150, 0, 2560, 1395]);
        assert_eq!(left_by(&[bar(1, ABE_TOP, [0, 0, 2560, 30])], M, WORK), [0, 30, 2560, 1395]);
    }

    #[test]
    fn other_monitors_and_senseless_rectangles_reserve_nothing() {
        let sidebar = bar(1, ABE_RIGHT, [2410, 0, 2560, 1440]);
        assert_eq!(left_by(&[sidebar], [2560, 0, 4480, 1080], [2560, 0, 4480, 1040]), [2560, 0, 4480, 1040]);
        for rc in [M, [0; 4], [2600, 0, 2500, 1440]] {
            assert_eq!(left_by(&[bar(1, ABE_RIGHT, rc)], M, WORK), WORK);
        }
    }

    #[test]
    fn bars_on_one_edge_stand_side_by_side() {
        let first = bar(1, ABE_RIGHT, [2410, 0, 2560, 1395]);
        let mut list = vec![first, bar(2, ABE_RIGHT, [0; 4])];
        let area = |l: &[AppBar], a: &AppBar| left_by(&before(l, a), M, WORK);
        let second = bar(2, ABE_RIGHT, fit(ABE_RIGHT, [2460, 0, 2560, 1440], area(&list, &list[1])));
        assert_eq!(second.rc, [2310, 0, 2410, 1395]);
        assert!(put(&mut list, second) && !put(&mut list, second));
        assert_eq!(area(&list, &first), WORK); // the first one does not move for the second
        assert_eq!(left_by(&list, M, WORK), [0, 0, 2310, 1395]);
    }

    #[test]
    fn a_program_may_ask_with_the_whole_screen() {
        assert_eq!(fit(ABE_RIGHT, M, [0, 0, 2410, 1395]), [0, 0, 2410, 1395]);
        assert_eq!(fit(ABE_TOP, [0, 0, 2560, 40], [0, 30, 2560, 1395]), [0, 30, 2560, 70]);
    }

    #[test]
    fn the_callback_of_the_registration_is_kept() {
        let mut list = vec![bar(1, 0, [0; 4])];
        assert!(put(&mut list, AppBar { callback: 0, ..bar(1, ABE_LEFT, [0, 0, 100, 1395]) }));
        assert_eq!(list[0].callback, 1);
    }
}
