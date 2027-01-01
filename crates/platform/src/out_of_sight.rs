//! Explorer shows its taskbar again whenever it likes, and above all when a strip is reserved at the edge it is at, as a dock needs
//! one. Somebody looks after that here until it has stayed away (`core/eye.rs`), on a thread of its own: the interface may be busy,
//! and Explorer may take seconds to answer.
//!
//! It is made see-through as well. That is done by Windows and not by Explorer, so nothing is seen of how it comes and goes. What
//! was done to it is written on the window itself. Whoever gives the taskbar back finds it there: this program, its guard, or the
//! next one that is started.
use crate::taskbar::{cover, explorer_bars, kept};
use smooth_core::eye::Eye;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard, Once, PoisonError};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;

const MARK: PCWSTR = w!("SixmonthpeekVeil");
const LOOK: u32 = WM_APP + 1;
/// Who looks after it.
static THREAD: AtomicU32 = AtomicU32::new(0);
/// Held by whoever puts a veil on or takes it off, so that none is put on while the taskbar is being given back.
static HANDS: Mutex<()> = Mutex::new(());

fn hands() -> MutexGuard<'static, ()> {
    HANDS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// From now on, until it is given back. Costs nothing while Explorer leaves it alone.
pub fn watch() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| crate::util::thread("taskbar-eye", run));
    shown();
}
/// Explorer has shown one. `wins.rs` hears it.
pub fn shown() {
    let thread = THREAD.load(SeqCst);
    if thread != 0 {
        // Should it not arrive, it is because the thread has not begun to listen, and then it looks first of all.
        let _ = unsafe { PostThreadMessageW(thread, LOOK, WPARAM(0), LPARAM(0)) };
    }
}

fn run() {
    let (mut eye, mut timer) = (Eye::default(), 0);
    let mut look = |due: bool| {
        if !due && !eye.told() {
            return;
        }
        let bars = explorer_bars();
        let seen = kept() && bars.iter().any(|h| unsafe { IsWindowVisible(*h) }.as_bool());
        cover();
        veil_all(&bars);
        unsafe {
            match eye.looked(seen) {
                // The same number again sets the same timer anew.
                Some(ms) => timer = SetTimer(None, timer, ms, None),
                None if timer != 0 => {
                    let _ = KillTimer(None, timer);
                    timer = 0;
                }
                None => {}
            }
        }
    };
    unsafe {
        let mut m = MSG::default();
        // Makes the queue, so that nothing is lost that is posted from now on.
        let _ = PeekMessageW(&mut m, None, WM_USER, WM_USER, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), SeqCst);
        look(true);
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            match m.message {
                LOOK => look(false),
                WM_TIMER => look(true),
                _ => {
                    DispatchMessageW(&m);
                }
            }
        }
    }
}

/// This waits for Explorer, but only where there is no veil yet.
fn veil_all(bars: &[HWND]) {
    for h in bars.iter().copied().filter(|h| !veiled(*h)) {
        let _held = hands();
        if kept() {
            veil(h);
        }
        // Another process may have given it back in the meantime (`--restore`), and has not seen this one.
        if !kept() {
            unveil(h);
        }
    }
}
fn veiled(h: HWND) -> bool {
    !unsafe { GetPropW(h, MARK) }.is_invalid()
}
fn style(h: HWND) -> isize {
    unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) }
}
fn veil(h: HWND) {
    let was = style(h);
    // Somebody else has done something like it. That is left as it is.
    if was & WS_EX_LAYERED.0 as isize != 0 {
        return;
    }
    unsafe {
        // The mark comes first: with the style alone nothing is drawn either, and whoever gives it back has to know.
        if SetPropW(h, MARK, Some(HANDLE(1 as _))).is_ok() {
            SetWindowLongPtrW(h, GWL_EXSTYLE, was | WS_EX_LAYERED.0 as isize);
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
        }
    }
}
fn unveil(h: HWND) {
    if veiled(h) {
        unsafe {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongPtrW(h, GWL_EXSTYLE, style(h) & !(WS_EX_LAYERED.0 as isize));
            let _ = RemovePropW(h, MARK);
        }
    }
}
/// Takes the veil off whatever still has one, and says whether any had. From any process, and it waits for Explorer.
pub fn lift(bars: &[HWND]) -> bool {
    let _held = hands();
    bars.iter().filter(|h| veiled(**h)).map(|h| unveil(*h)).count() > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(ex: WINDOW_EX_STYLE) -> HWND {
        unsafe { CreateWindowExW(ex, w!("STATIC"), None, WS_POPUP, 0, 0, 40, 10, None, None, None, None).unwrap() }
    }
    fn alpha(h: HWND) -> Option<u8> {
        let (mut a, mut how) = (0, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
        unsafe { GetLayeredWindowAttributes(h, None, Some(&mut a), Some(&mut how)) }.ok().map(|()| a)
    }

    #[test]
    fn a_veil_comes_off_without_a_trace() {
        let h = window(WS_EX_TOOLWINDOW | WS_EX_TOPMOST);
        let was = style(h);
        lift(&[h]);
        assert_eq!((style(h), alpha(h)), (was, None), "there was none");
        veil(h);
        assert!(veiled(h) && alpha(h) == Some(0));
        veil(h);
        // The one who takes it off need not be the one who has put it on.
        lift(&[h]);
        assert_eq!((style(h), veiled(h), alpha(h)), (was, false, None));
        unsafe { DestroyWindow(h).unwrap() };
    }
    #[test]
    fn what_somebody_else_has_done_to_it_stays() {
        let h = window(WS_EX_LAYERED);
        unsafe { SetLayeredWindowAttributes(h, COLORREF(0), 120, LWA_ALPHA).unwrap() };
        veil(h);
        assert_eq!((veiled(h), alpha(h)), (false, Some(120)));
        lift(&[h]);
        assert_eq!(alpha(h), Some(120));
        unsafe { DestroyWindow(h).unwrap() };
    }
}
