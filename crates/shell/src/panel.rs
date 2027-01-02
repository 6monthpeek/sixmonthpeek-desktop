//! The Control Panel and its like in permanent mode. Only Explorer can draw them, and only in a process that it starts for that:
//! Windows would ask for `explorer.exe`, which brings it to us. So these processes are started here, past our place, and the page
//! is asked for. Explorer is a guest then: it does not become the shell, and it goes when its last window is closed.
use std::time::{Duration, Instant};
use windows::core::BOOL;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::{GetProcessId, TerminateProcess, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::*;

/// `CLSID_SeparateMultipleProcessExplorerHost`, which every such window goes through, and `CLSID_ControlPanelProcessExplorerHost`.
const HOSTS: [&str; 2] = ["{75dff2b7-6936-4c06-a8bb-676a7b00b24b}", "{5BD95610-9434-43C2-886C-57852CC8A120}"];

/// The place that the file manager was asked for, if it is none of ours and no folder.
pub fn wanted(args: &[String]) -> Option<String> {
    let it = args.get(2)?.trim().trim_matches('"');
    let low = it.to_lowercase();
    let address = low.starts_with("::{") || low.starts_with("shell:::{");
    (address && !low.contains(NETWORK) && crate::intercept::place(it).is_none()).then(|| if low.starts_with("::") { format!("shell:{it}") } else { it.into() })
}
/// The file manager shows that one by itself.
const NETWORK: &str = "f02c1a0d-be21-4350-88b0-7367fc96ef3c";

/// An Explorer of ours. It never stays behind.
struct Guest(HANDLE);
impl Guest {
    fn new(args: &str) -> Option<Guest> {
        let exe = format!(r"{}\explorer.exe", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()));
        rtaskmgr_win32::start_past_ifeo(&exe, &format!("\"{exe}\" {args}")).map(|h| Guest(HANDLE(h as _)))
    }
    fn pid(&self) -> u32 {
        unsafe { GetProcessId(self.0) }
    }
    fn ended(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}
impl Drop for Guest {
    fn drop(&mut self) {
        unsafe {
            if !self.ended() {
                let _ = TerminateProcess(self.0, 0);
            }
            let _ = CloseHandle(self.0);
        }
    }
}

/// The windows with a name that can be seen: folders of Explorer, or all of these processes.
fn windows(of: Option<&[u32]>) -> Vec<isize> {
    struct Look<'a>(Option<&'a [u32]>, Vec<isize>);
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let look = &mut *(l.0 as *mut Look);
            let fits = match look.0 {
                Some(pids) => pids.contains(&smooth_platform::wins::pid(h)) && GetWindowTextLengthW(h) > 0,
                None => smooth_platform::wins::class_of(h.0 as isize) == "CabinetWClass",
            };
            if fits && IsWindowVisible(h).as_bool() {
                look.1.push(h.0 as isize);
            }
        }
        true.into()
    }
    let mut look = Look(of, vec![]);
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut look as *mut _ as isize)) };
    look.1
}

/// Shows it, and stays until its windows are closed. False if it never came.
pub fn show(place: &str) -> bool {
    let before = windows(None);
    let hosts: Vec<Guest> = HOSTS.iter().filter_map(|h| Guest::new(&format!("/factory,{h} -Embedding"))).collect();
    if hosts.len() < HOSTS.len() {
        return false;
    }
    let pids: Vec<u32> = hosts.iter().map(Guest::pid).collect();
    let came = || windows(None).iter().any(|h| !before.contains(h));
    let wait = |time: u64, done: &dyn Fn() -> bool| {
        let until = Instant::now() + Duration::from_millis(time);
        while !done() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(40));
        }
        done()
    };
    // They have to be known to Windows before it looks for them. On a slow computer that takes more than one try.
    let shown = [500, 1200, 3000].into_iter().any(|ms| {
        std::thread::sleep(Duration::from_millis(ms));
        if came() {
            return true;
        }
        let Some(asks) = Guest::new(place) else { return false };
        let there = wait(3500, &came);
        // What asks is through with it by itself.
        wait(1500, &|| asks.ended());
        there
    });
    // Closed for a moment from one page to the next, it is still wanted.
    let mut empty = 0;
    while shown && empty < 3 && !hosts.iter().all(Guest::ended) {
        std::thread::sleep(Duration::from_millis(700));
        empty = if windows(Some(&pids)).is_empty() { empty + 1 } else { 0 };
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_places_without_a_folder_are_for_explorer() {
        let of = |a: &str| wanted(&["x.exe".into(), "--files".into(), a.into()]);
        let panel = "::{26EE0668-A00A-44D7-9371-BEB064C98683}";
        assert_eq!(of(panel), Some(format!("shell:{panel}")));
        assert_eq!(of(&format!("shell:{panel}")), Some(format!("shell:{panel}")));
        assert!(of(r"::{26EE0668-A00A-44D7-9371-BEB064C98683}\8\::{7B81BE6A-CE2B-4676-A29E-EB907A5126C5}").is_some());
        for ours in [r"C:\Windows", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "::{645FF040-5081-101B-9F08-00AA002F954E}", "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", "--desktop", "shell:downloads", ""] {
            assert_eq!(of(ours), None, "{ours}");
        }
        assert_eq!(wanted(&["x.exe".into(), "--files".into()]), None);
    }
}
