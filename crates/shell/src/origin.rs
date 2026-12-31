//! Smooth Desktop, which this program grew out of, may be running when this one starts. Two shells cannot share the taskbar,
//! the keys and the notification area. So the second one asks, and waits until the first has given everything back.
use crate::guard;
use crate::win::Call;
use smooth_core::i18n::tr;
use smooth_core::identity::{ORIGIN_CALL, ORIGIN_EXES, ORIGIN_HOST};
use smooth_core::{APP, ORIGIN};
use smooth_platform::wins;
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use winrust_common::proc;

/// It saves what it has to, and gives the taskbar back.
const LEAVES: Duration = Duration::from_secs(10);
/// Its guard stays for some seconds more, and for as long as the taskbar of Windows is hidden: to it, ours is one that was
/// left hidden. It would bring that taskbar back every second for ten minutes.
const GUARDS: Duration = Duration::from_secs(10);

/// Before anything is taken from Windows. `false` when Smooth Desktop stays, and this program has nothing to do.
pub fn make_way() -> bool {
    if let Some(h) = window() {
        if !agreed() {
            return false;
        }
        if !leave(h) {
            tell(&tr("Sixmonthpeek Desktop is still running").replace(APP, ORIGIN), MB_OK | MB_ICONERROR);
            return false;
        }
    }
    let since = Instant::now();
    for pid in guards(&programs()) {
        guard::ended(pid, GUARDS.saturating_sub(since.elapsed()));
    }
    true
}

fn window() -> Option<HWND> {
    unsafe { FindWindowW(&HSTRING::from(ORIGIN_HOST), None) }.ok()
}
fn agreed() -> bool {
    tell(&tr("{} is running and holds the taskbar and the keys. Close it and go on?").replace("{}", ORIGIN), MB_YESNO | MB_ICONQUESTION) == IDYES
}
/// Nobody is there to answer in a test.
fn tell(text: &str, kind: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    if std::env::var_os("SMOOTH_TEST").is_some() {
        eprintln!("{text}");
        return MESSAGEBOX_RESULT(0);
    }
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) }
}
/// Ends it the way its own `--quit` does. `true` once it is gone.
fn leave(h: HWND) -> bool {
    let pid = wins::pid(h);
    let asked = unsafe { PostMessageW(Some(h), RegisterWindowMessageW(&HSTRING::from(ORIGIN_CALL)), WPARAM(Call::Quit as usize), LPARAM(0)) };
    asked.is_ok() && guard::ended(pid, LEAVES)
}

/// Number, file name and command line.
type Program = (u32, String, String);
fn programs() -> Vec<Program> {
    let theirs = |n: &str| n.to_lowercase().starts_with(ORIGIN_EXES[0]);
    proc::list().into_iter().filter(|(_, n)| theirs(n)).map(|(p, n)| (p, n, proc::cmdline(p).unwrap_or_default())).collect()
}
fn guards(all: &[Program]) -> Vec<u32> {
    all.iter().filter(|(_, n, line)| n.to_lowercase().starts_with(ORIGIN_EXES[0]) && line.contains(" --watch ")).map(|p| p.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_its_guard_is_waited_for() {
        let all = [
            (1, "smooth-desktop.exe", r#""C:\x\smooth-desktop.exe""#),
            (2, "smooth-desktop.exe", r#""C:\x\smooth-desktop.exe" --watch 1"#),
            (3, "Smooth-Desktop.old.exe", r"C:\x\Smooth-Desktop.old.exe --watch 1"),
            (4, "smooth-desktop.exe", r#""C:\x\smooth-desktop.exe" --files D:\--watch"#),
            (5, "sixmonthpeek-desktop.exe", r#""C:\x\sixmonthpeek-desktop.exe" --watch 7"#),
        ]
        .map(|(p, n, l)| (p, n.to_string(), l.to_string()));
        assert_eq!(guards(&all), [2, 3]);
    }
    /// Ends the Smooth Desktop it finds. That must not be the one somebody works with, so it wants to be told that it runs on
    /// a desktop of its own.
    #[test]
    #[ignore = "ends a running Smooth Desktop"]
    fn it_leaves_when_asked() {
        if std::env::var_os("SMOOTH_LAB").is_none() {
            return;
        }
        let h = window().expect("no Smooth Desktop here");
        let pid = wins::pid(h);
        assert!(leave(h) && guard::ended(pid, Duration::ZERO));
        assert!(window().is_none());
    }
}
