//! Short messages between the programs of one user, for agents that tell the bar how they stand. A window message, because it
//! costs nothing while nobody speaks, and because without a window there is nobody to wait for.
use std::time::Duration;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, LPARAM, WPARAM};
use windows::Win32::System::Console::{AttachConsole, FreeConsole, GetConsoleWindow};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcess, GetProcessTimes, OpenProcess, ResetEvent, SetEvent, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, FindWindowExW, GetAncestor, SendMessageTimeoutW, GA_ROOTOWNER, SMTO_ABORTIFHUNG, WM_COPYDATA};

/// `SXP1`. Other programs send such messages too, about other things.
const MARK: usize = 0x5358_5031;

/// What came with `WM_COPYDATA`, if it is one of these and not longer than that.
///
/// # Safety
/// `l` has to be the one of a `WM_COPYDATA` that is being answered.
pub unsafe fn read(l: LPARAM, most: usize) -> Option<String> {
    let c = unsafe { (l.0 as *const COPYDATASTRUCT).as_ref() }?;
    if c.dwData != MARK || c.lpData.is_null() || c.cbData as usize > most {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) };
    String::from_utf8(bytes.to_vec()).ok()
}

/// To every window of this class. Says how many took it. One that does not answer holds this up for that long at most.
pub fn send(class: PCWSTR, text: &str, time: Duration) -> usize {
    let c = COPYDATASTRUCT { dwData: MARK, cbData: text.len() as u32, lpData: text.as_ptr() as *mut _ };
    let (mut at, mut took) = (None, 0);
    // More than a few are not there, and two that change places must not keep this going.
    for _ in 0..8 {
        let Ok(h) = (unsafe { FindWindowExW(None, at, class, None) }) else { break };
        let mut answer = 0usize;
        unsafe { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, time.as_millis() as u32, Some(&mut answer)) };
        took += (answer == 1) as usize;
        at = Some(h);
    }
    took
}

/// What the plugins of the agents wait for (`BELL` in `integrations/hermes/board.py`).
const BELL: PCWSTR = windows::core::w!("Local\\SixmonthpeekDesktopHere");
/// It rings for a moment: who waits may be held up just then, and would miss one that is over at once. Nobody hears it twice, as
/// those who have heard it do something else for a second.
const RINGS: Duration = Duration::from_millis(200);
/// This program has just come, and knows nothing of what was said before. Who works or waits says so again.
pub fn here() {
    crate::util::thread("bell", || ring(BELL, RINGS));
}
/// Nothing is kept for those who come later: they have not said anything yet.
fn ring(bell: PCWSTR, time: Duration) {
    unsafe {
        if let Ok(e) = CreateEventW(None, true, false, bell) {
            let _ = SetEvent(e);
            std::thread::sleep(time);
            let _ = ResetEvent(e);
            let _ = CloseHandle(e);
        }
    }
}

/// When this process was started, in steps of 100 ns. Of two that somebody starts one after the other it tells which was first.
pub fn born() -> i64 {
    let mut t = [FILETIME::default(); 4];
    let [born, end, kernel, user] = &mut t;
    let known = unsafe { GetProcessTimes(GetCurrentProcess(), born, end, kernel, user) }.is_ok();
    if known { (born.dwHighDateTime as i64) << 32 | born.dwLowDateTime as i64 } else { 0 }
}

/// The window a program at a console is seen in: the console, or the terminal that has it in a tab. Else that of whoever has
/// started it, such as an editor. `all` are the processes there are: `(pid, who has started it, name)`. 0: it is in none.
///
/// Only for a process without a console of its own.
pub fn window(pid: u32, all: &[(u32, u32, String)]) -> isize {
    let own = console(pid);
    if own != 0 {
        return own;
    }
    let mut at = pid;
    // Numbers are given again, so this could go round in circles.
    for _ in 0..16 {
        let Some(p) = all.iter().find(|p| p.0 == at && at != 0) else { break };
        // Everything else hangs from the shell of Windows, and its windows are no terminals.
        if p.2.eq_ignore_ascii_case("explorer.exe") {
            break;
        }
        if let Some(h) = first_of(p.0) {
            return h;
        }
        at = p.1;
    }
    0
}
/// The first part of that: only its console, or the terminal around it.
pub fn console(pid: u32) -> isize {
    unsafe {
        if AttachConsole(pid).is_err() {
            return 0;
        }
        // In a tab this is a window nobody sees, which belongs to that of the terminal.
        let h = GetAncestor(GetConsoleWindow(), GA_ROOTOWNER);
        let _ = FreeConsole();
        if !h.is_invalid() && crate::wins::on_taskbar(h) { h.0 as isize } else { 0 }
    }
}
/// The window of this process that is most in front.
fn first_of(pid: u32) -> Option<isize> {
    unsafe extern "system" fn look(h: HWND, l: LPARAM) -> BOOL {
        let (pid, found) = unsafe { &mut *(l.0 as *mut (u32, Option<isize>)) };
        if crate::wins::pid(h) == *pid && crate::wins::on_taskbar(h) {
            *found = Some(h.0 as isize);
        }
        found.is_none().into()
    }
    let mut asked = (pid, None);
    // It also calls it a failure when it was told to stop.
    let _ = unsafe { EnumWindows(Some(look), LPARAM(&mut asked as *mut _ as isize)) };
    asked.1
}

/// Comes back when this process has ended, or cannot be watched.
pub fn ended(pid: u32) {
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(p, INFINITE);
            let _ = CloseHandle(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LRESULT};
    use windows::Win32::UI::WindowsAndMessaging::*;

    static HEARD: Mutex<Vec<Option<String>>> = Mutex::new(vec![]);
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_COPYDATA {
            let said = unsafe { read(l, 20) };
            HEARD.lock().unwrap().push(said.clone());
            return LRESULT(said.is_some() as isize);
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }

    #[test]
    fn said_and_heard() {
        const CLASS: PCWSTR = w!("SixmonthpeekToldTest");
        let soon = Duration::from_millis(500);
        assert_eq!(send(CLASS, "nobody is there", soon), 0);
        let (ready, wait) = std::sync::mpsc::channel();
        let listener = std::thread::spawn(move || unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: CLASS, ..Default::default() });
            let two = [0; 2].map(|_| CreateWindowExW(Default::default(), CLASS, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap());
            ready.send(windows::Win32::System::Threading::GetCurrentThreadId()).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
            for h in two {
                DestroyWindow(h).unwrap();
            }
        });
        let thread = wait.recv().unwrap();
        assert_eq!(send(CLASS, "Çalışıyor", soon), 2);
        assert_eq!(send(CLASS, "this one is much too long", soon), 0);
        // Somebody else's, about something else.
        let other = COPYDATASTRUCT { dwData: 7, cbData: 2, lpData: b"hi".as_ptr() as *mut _ };
        unsafe { SendMessageW(FindWindowW(CLASS, None).unwrap(), WM_COPYDATA, None, Some(LPARAM(&other as *const _ as isize))) };
        unsafe { PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)).unwrap() };
        listener.join().unwrap();
        let some = Some("Çalışıyor".to_string());
        assert_eq!(*HEARD.lock().unwrap(), [some.clone(), some, None, None, None]);
    }
    #[test]
    fn everybody_who_waits_hears_the_bell_and_nobody_later() {
        const TEST: PCWSTR = w!("Local\\SixmonthpeekDesktopBellTest");
        let moment = Duration::from_millis(30);
        ring(TEST, moment);
        let waits = || {
            std::thread::spawn(|| unsafe {
                let e = CreateEventW(None, true, false, TEST).unwrap();
                let heard = WaitForSingleObject(e, 400).0 == 0;
                CloseHandle(e).unwrap();
                heard
            })
        };
        let early = [waits(), waits()];
        std::thread::sleep(Duration::from_millis(100));
        ring(TEST, moment);
        assert_eq!(early.map(|t| t.join().unwrap()), [true; 2]);
        assert!(!waits().join().unwrap());
    }
    #[test]
    fn born_before_now() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as i64 / 100 + 116_444_736_000_000_000;
        assert!(born() > 0 && born() <= now && now - born() < 3600 * 10_000_000 && born() == born());
    }
    #[test]
    #[ignore = "gives up the console of the tests"]
    fn the_window_of_a_console() {
        use std::{os::windows::process::CommandExt, process::Stdio};
        use windows::Win32::System::Threading::{CREATE_NEW_CONSOLE, CREATE_NO_WINDOW};
        unsafe { _ = FreeConsole() };
        let start = |how: u32| std::process::Command::new("cmd").args(["/d", "/c", "ping -n 9 127.0.0.1 >nul"]).creation_flags(how).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        let (mut seen, mut hidden) = (start(CREATE_NEW_CONSOLE.0), start(CREATE_NO_WINDOW.0));
        std::thread::sleep(Duration::from_millis(1500));
        let (a, b) = (seen.id(), hidden.id());
        let h = window(a, &[]);
        assert_ne!(h, 0);
        assert_eq!((window(b, &[]), window(0, &[])), (0, 0));
        // An editor that runs a shell nobody sees.
        assert_eq!(window(b, &[(b, a, "cmd.exe".into()), (a, 0, "code.exe".into())]), h);
        assert_eq!(window(b, &[(b, a, "cmd.exe".into()), (a, 0, "Explorer.EXE".into())]), 0);
        for p in [&mut seen, &mut hidden] {
            _ = std::process::Command::new("taskkill").args(["/F", "/T", "/PID", &p.id().to_string()]).output();
            _ = p.wait();
        }
    }
    #[test]
    fn a_process_is_watched_to_its_end() {
        let mut p = std::process::Command::new("cmd").args(["/d", "/c", "ping -n 2 127.0.0.1 >nul"]).spawn().unwrap();
        let start = std::time::Instant::now();
        ended(p.id());
        assert!(start.elapsed() > Duration::from_millis(300) && p.try_wait().unwrap().is_some());
        ended(0);
    }
}
