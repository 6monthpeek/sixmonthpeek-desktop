//! "Show desktop" does more than minimise. Some windows do not let themselves be minimised, those of administrators for
//! one, so Explorer also lifts the desktop over everything: over windows that stay on top as well. A bar that stays on top
//! is out of sight then, and nobody tells it. All that can be heard is that Explorer changed the order of the windows.
use crate::util::{hwnd, id};
use crate::wins::class_of;
use std::cell::Cell;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::IntersectRect;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK, WINEVENTPROC};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Does the desktop lie over this window?
pub fn over(h: isize) -> bool {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(hwnd(h), &mut r).is_err() {
            return false;
        }
        let mut above = GetWindow(hwnd(h), GW_HWNDPREV);
        // Never for ever, though the order changes while it is walked through.
        for _ in 0..500 {
            let Ok(w) = above else { return false };
            let (mut q, mut both) = (RECT::default(), RECT::default());
            if IsWindowVisible(w).as_bool() && GetWindowRect(w, &mut q).is_ok() && IntersectRect(&mut both, &r, &q).as_bool() && desktop(w) {
                return true;
            }
            above = GetWindow(w, GW_HWNDPREV);
        }
        false
    }
}
/// Which of the two is lifted depends on the version of Windows.
fn desktop(h: HWND) -> bool {
    matches!(class_of(id(h)).as_str(), "Progman" | "WorkerW")
}

thread_local! {
    static EXPLORER: Cell<(u32, Option<HWINEVENTHOOK>)> = const { Cell::new((0, None)) };
}

/// Have `hook` called when Explorer, and nobody else, changes the order of its windows. Needs a thread with a message loop.
/// Call it again now and then: Explorer may have been started anew, and costs nothing to look at.
pub(crate) fn listen(hook: WINEVENTPROC) {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid));
        let (was, old) = EXPLORER.get();
        // In permanent mode the desktop is ours, and stays where it is.
        if pid == 0 || pid == was || pid == GetCurrentProcessId() {
            return;
        }
        if let Some(old) = old {
            let _ = UnhookWinEvent(old);
        }
        let e = EVENT_OBJECT_REORDER;
        EXPLORER.set((pid, Some(SetWinEventHook(e, e, None, hook, pid, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS))));
    }
}
/// Is this event about the windows of the whole screen, and not about the rows of some list?
pub(crate) fn of_windows(h: HWND) -> bool {
    h == unsafe { GetDesktopWindow() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};

    unsafe extern "system" fn nothing(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    /// Far from every screen, where nobody sees it.
    fn window(class: PCWSTR, x: i32) -> HWND {
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(nothing), lpszClassName: class, ..Default::default() });
            CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, None, WS_POPUP, x, -31000, 100, 100, None, None, None, None).unwrap()
        }
    }
    fn on_top(h: HWND) {
        unsafe { SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) }.unwrap();
    }

    #[test]
    fn the_desktop_over_a_bar() {
        let (bar, other, elsewhere) = (window(w!("LiftedTestBar"), -31000), window(w!("LiftedTestOther"), -31000), window(w!("WorkerW"), -30000));
        for class in [w!("WorkerW"), w!("Progman")] {
            let desk = window(class, -31000);
            on_top(bar);
            assert!(!over(id(bar)), "it is not shown yet");
            on_top(desk);
            assert!(over(id(bar)) && !over(id(desk)));
            on_top(bar);
            assert!(!over(id(bar)), "raised again");
            on_top(desk);
            unsafe {
                let _ = ShowWindow(desk, SW_HIDE);
            }
            assert!(!over(id(bar)), "lowered again");
            unsafe { DestroyWindow(desk) }.unwrap();
        }
        // Menus and tips of others may lie over the bar, and so may a desktop where the bar is not.
        on_top(other);
        on_top(elsewhere);
        assert!(!over(id(bar)));
        for h in [bar, other, elsewhere] {
            unsafe { DestroyWindow(h) }.unwrap();
        }
        assert!(!over(id(bar)), "gone");
    }
}
