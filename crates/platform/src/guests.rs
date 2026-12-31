//! File Pilot and RustWTM on this computer: where they are, which version that is, and starting them.
use crate::util;
use smooth_core::guests::{Guest, PACKAGE};
use smooth_core::release::Version;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO};
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const CLASSES: &str = r"Software\Classes";
const SERVICE: &str = r"SYSTEM\CurrentControlSet\Services\RustWTM";
const TASKMGR: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe";

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub exe: PathBuf,
    pub version: Option<Version>,
    /// winget has put it there, and can put a newer one in its place. One that came another way it leaves as it is.
    pub winget: bool,
}

pub fn find(guest: Guest) -> Option<Found> {
    let places = match std::env::var_os("SMOOTH_GUESTS") {
        // A test neither finds nor starts what somebody works with.
        Some(dir) => vec![(PathBuf::from(dir).join(guest.exe()), false)],
        None if guest == Guest::FilePilot => file_pilot(&[HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE], UNINSTALL, CLASSES),
        None => rustwtm(SERVICE),
    };
    let (exe, winget) = places.into_iter().find(|(exe, _)| exe.is_absolute() && exe.is_file())?;
    Some(Found { version: version(&exe), exe, winget })
}

/// Its own installer, winget, the usual place, and a copy that lies anywhere but has entered itself for folders.
fn file_pilot(roots: &[HKEY], uninstall: &str, classes: &str) -> Vec<(PathBuf, bool)> {
    let exe = Guest::FilePilot.exe();
    let mut all = vec![];
    for &root in roots {
        let folder = |key: &str| util::reg_text(root, &format!(r"{uninstall}\{key}"), "InstallLocation").filter(|d| !d.trim().is_empty()).map(|d| PathBuf::from(d.trim()).join(exe));
        all.extend(folder("FilePilot").map(|p| (p, false)));
        for key in util::reg_keys(root, uninstall).iter().filter(|k| k.starts_with(&format!("{PACKAGE}_"))) {
            let file = util::reg_text(root, &format!(r"{uninstall}\{key}"), "TargetFullPath").map(PathBuf::from);
            all.extend(file.into_iter().chain(folder(key)).map(|p| (p, true)));
        }
    }
    all.extend(std::env::var_os("LOCALAPPDATA").map(|d| (PathBuf::from(d).join(r"Voidstar\FilePilot").join(exe), false)));
    for verb in ["OpenInFilePilot", "open"] {
        let line = util::reg_text(HKEY_CURRENT_USER, &format!(r"{classes}\Directory\shell\{verb}\command"), "");
        // Any program may be the one for folders.
        all.extend(line.and_then(|l| program(&l)).filter(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(exe))).map(|p| (p, false)));
    }
    all
}
/// The folder of its service, or the usual one. What Windows knows for removing it has no folder.
fn rustwtm(service: &str) -> Vec<(PathBuf, bool)> {
    let line = util::reg_text(HKEY_LOCAL_MACHINE, service, "ImagePath").map(|l| util::expand(&l));
    let folder = line.and_then(|l| program(&l)).and_then(|p| p.parent().map(Path::to_path_buf));
    let usual = std::env::var_os("ProgramFiles").map(|d| PathBuf::from(d).join("RustWTM"));
    folder.into_iter().chain(usual).map(|d| (d.join(Guest::RustWtm.exe()), false)).collect()
}
/// The file at the beginning of a command line. Not everybody puts quotes around it, even with a space in it.
fn program(line: &str) -> Option<PathBuf> {
    let line = line.trim();
    let file = match line.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => &line[..line.to_ascii_lowercase().find(".exe")? + 4],
    };
    (!file.is_empty()).then(|| file.into())
}

/// Has RustWTM been told to take the place of the Task Manager of Windows? Then Ctrl+Alt+Del leads to it as well.
pub fn everywhere() -> bool {
    util::reg_text(HKEY_LOCAL_MACHINE, TASKMGR, "Debugger").and_then(|l| program(&l)).is_some_and(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(Guest::RustWtm.exe())))
}

/// As it stands in the file.
pub fn version(exe: &Path) -> Option<Version> {
    unsafe {
        let p = HSTRING::from(exe.as_os_str());
        let n = GetFileVersionInfoSizeW(&p, None);
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).ok()?;
        let (mut at, mut len) = (std::ptr::null_mut(), 0);
        if !VerQueryValueW(b.as_ptr() as _, w!(r"\"), &mut at, &mut len).as_bool() || (len as usize) < size_of::<VS_FIXEDFILEINFO>() {
            return None;
        }
        let i = (at as *const VS_FIXEDFILEINFO).read_unaligned();
        Some(Version(i.dwFileVersionMS >> 16, i.dwFileVersionMS & 0xffff, i.dwFileVersionLS >> 16))
    }
}

/// A program that was just started.
pub struct Started(HANDLE);
impl Started {
    /// What it ended with, if it has within that time. `None` for the time: however long it takes.
    pub fn ended(&self, time: Option<Duration>) -> Option<u32> {
        let ms = time.map_or(INFINITE, |t| t.as_millis() as u32);
        let mut code = 0;
        unsafe { !self.0.is_invalid() && WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0 && GetExitCodeProcess(self.0, &mut code).is_ok() }.then_some(code)
    }
}
impl Drop for Started {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}
/// `None`: it is not there, or Windows does not let it start.
pub fn start(exe: &Path, args: &str) -> Option<Started> {
    execute(w!("open"), &HSTRING::from(exe.as_os_str()), args, exe.parent().unwrap_or(Path::new("")))
}
/// Show a place in a window of Explorer. To open one would be asked of whoever opens folders.
pub fn explore(place: &str) -> bool {
    let place = if place.starts_with("::") { format!("shell:{place}") } else { place.into() };
    execute(w!("explore"), &HSTRING::from(place), "", Path::new("")).is_some()
}
fn execute(verb: PCWSTR, file: &HSTRING, args: &str, dir: &Path) -> Option<Started> {
    let (args, dir) = (HSTRING::from(args), HSTRING::from(dir.as_os_str()));
    let mut i = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: verb,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        lpDirectory: PCWSTR(dir.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut i) }.ok()?;
    Some(Started(i.hProcess))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_in_command_lines() {
        let of = |l| program(l).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(of(r#""C:\Program Files\RustWTM\wtm-service.exe" service"#).as_deref(), Some(r"C:\Program Files\RustWTM\wtm-service.exe"));
        // File Pilot enters itself without quotes, in the folder of a user whose name may have a space.
        assert_eq!(of(r#"C:\Users\Ada N\AppData\Local\Voidstar\FilePilot\FPilot.exe "%1""#).as_deref(), Some(r"C:\Users\Ada N\AppData\Local\Voidstar\FilePilot\FPilot.exe"));
        assert_eq!((of(""), of("\"\""), of("%SystemRoot%\\x.dll,1")), (None, None, None));
    }

    /// In a key of its own under the current user.
    #[test]
    fn every_way_file_pilot_comes() {
        let key = format!(r"Software\SixmonthpeekTest{}", std::process::id());
        let (uninstall, classes) = (format!(r"{key}\Uninstall"), format!(r"{key}\Classes"));
        let set = |sub: &str, name: &str, value: &str| util::reg_set_text(HKEY_CURRENT_USER, &format!(r"{key}\{sub}"), name, value).unwrap();
        let all = || file_pilot(&[HKEY_CURRENT_USER], &uninstall, &classes).into_iter().map(|(p, w)| (p.to_string_lossy().into_owned(), w)).collect::<Vec<_>>();
        let usual = (format!(r"{}\Voidstar\FilePilot\FPilot.exe", std::env::var("LOCALAPPDATA").unwrap()), false);
        assert_eq!(all(), std::slice::from_ref(&usual), "nobody has said anything");

        set(r"Uninstall\Voidstar.FilePilot_Microsoft.Winget.Source_8wekyb3d8bbwe", "TargetFullPath", r"C:\W\FPilot.exe");
        set(r"Uninstall\Voidstar.FilePilotTools_x", "TargetFullPath", r"C:\Other\FPilot.exe");
        set(r"Uninstall\FilePilot", "InstallLocation", r"C:\Own");
        set(r"Classes\Directory\shell\OpenInFilePilot\command", "", r#"D:\Tools\FPilot.exe "%1""#);
        set(r"Classes\Directory\shell\open\command", "", r#""C:\Files\files.exe" "%1""#);
        let wanted = [(r"C:\Own\FPilot.exe".into(), false), (r"C:\W\FPilot.exe".into(), true), usual.clone(), (r"D:\Tools\FPilot.exe".into(), false)];
        assert_eq!(all(), wanted, "the one with an installer first, somebody else's program never");
        util::reg_delete_tree(HKEY_CURRENT_USER, &key);
    }

    #[test]
    fn the_version_in_a_file() {
        let system = std::env::var("SystemRoot").unwrap();
        // 10, or the 6 that Windows tells programs without a manifest, such as this test.
        assert!(version(Path::new(&format!(r"{system}\explorer.exe"))).is_some_and(|v| v.0 == 10 || v.0 == 6));
        assert_eq!((version(Path::new(r"C:\nothing\here.exe")), version(Path::new(&format!(r"{system}\win.ini")))), (None, None));
    }

    /// Only looks. What it finds depends on the computer: `--ignored --nocapture`.
    #[test]
    #[ignore = "depends on what is installed"]
    fn what_is_here() {
        for g in Guest::ALL {
            println!("{}: {:?}", g.name(), find(g));
        }
        println!("everywhere: {}", everywhere());
    }
    #[test]
    fn started_and_ended() {
        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap());
        let long = Some(Duration::from_secs(20));
        assert_eq!(start(&cmd, "/d /c exit 7").unwrap().ended(long), Some(7));
        assert_eq!(start(&cmd, "/d /c exit 0").unwrap().ended(None), Some(0));
        let slow = start(&cmd, "/d /c ping -n 3 127.0.0.1 >nul").unwrap();
        assert_eq!(slow.ended(Some(Duration::from_millis(50))), None, "it is still running");
        assert!(start(Path::new(r"C:\nothing\here.exe"), "").is_none());
    }
}
