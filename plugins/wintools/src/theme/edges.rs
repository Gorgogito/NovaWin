//! The edges Windows draws in light colours whatever the theme: the line under the menu bar and the frame of a control.
use super::fill;
use crate::gui::*;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Graphics::Gdi::*, UI::Shell::DefSubclassProc};
use novawin_common::style::{self, pal};

/// Covers the light line between the menu bar and the client area.
pub(super) fn menu_line(h: HWND) {
    if style::style().light() || unsafe { GetMenu(h).is_null() || IsIconic(h) != 0 } {
        return;
    }
    unsafe {
        let (mut win, mut r): (RECT, RECT) = std::mem::zeroed();
        GetWindowRect(h, &mut win);
        GetClientRect(h, &mut r);
        MapWindowPoints(h, null_mut(), (&mut r as *mut RECT).cast(), 2);
        let (left, right, top) = (r.left - win.left, r.right - win.left, r.top - win.top);
        let dc = GetWindowDC(h);
        fill(dc, &RECT { left, right, top: top - 1, bottom: top }, pal().line);
        ReleaseDC(h, dc);
    }
}

/// On a control with a sunken edge: in a dark style the edge is one line of the palette's colour.
pub(super) unsafe extern "system" fn edge_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let result = unsafe { DefSubclassProc(h, msg, wp, lp) };
    if msg == WM_NCPAINT && !style::style().light() {
        let p = pal();
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            let (w, b) = (r.right - r.left, r.bottom - r.top);
            let dc = GetWindowDC(h);
            for (i, colour) in [p.line, p.bg].into_iter().enumerate() {
                let i = i as i32;
                let brush = CreateSolidBrush(colour);
                FrameRect(dc, &RECT { left: i, top: i, right: w - i, bottom: b - i }, brush);
                DeleteObject(brush);
            }
            ReleaseDC(h, dc);
        }
    }
    result
}

/// Repaints the frame after a style switch.
pub(super) fn refresh(h: HWND) {
    unsafe { RedrawWindow(h, null(), null_mut(), RDW_INVALIDATE | RDW_FRAME) };
}
