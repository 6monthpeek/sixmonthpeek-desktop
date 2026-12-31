//! Everything written outside the data folder: starting with Windows and the installed copy.
//! All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use smooth_core::i18n::tr;
use smooth_core::identity::{self, EXE as FILE};
use smooth_core::{APP, ORIGIN};
use smooth_platform::{apps, task, taskbar, util};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use windows::core::{Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

/// Where the entry was before there was a task, and still is where tasks are not allowed.
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Sixmonthpeek Desktop";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

/// Whoever comes from Smooth Desktop keeps the look and the layout. Its own settings stay where they are, for it may go on
/// being used. Call it before anything reads the settings.
pub fn adopt() {
    if std::env::var_os("SMOOTH_HOME").is_some() {
        return;
    }
    if let Err(e) = copy_settings(&folder("LOCALAPPDATA", ORIGIN), &util::data_dir()) {
        eprintln!("the settings of {ORIGIN} could not be taken over: {e}");
    }
}
/// Once: settings that are there already are never replaced.
fn copy_settings(from: &Path, to: &Path) -> std::io::Result<()> {
    let (theirs, ours) = (from.join("config.toml"), to.join("config.toml"));
    if ours.exists() || !theirs.exists() {
        return Ok(());
    }
    let text = std::fs::read_to_string(theirs)?;
    std::fs::create_dir_all(to)?;
    std::fs::write(ours, identity::adopted(&text))
}
/// Did Smooth Desktop write this line? It has the same ones, with its own file in them. A build of ours may still have the
/// name of its file.
pub fn of_origin(line: &str) -> bool {
    identity::of_origin(line) && !line.to_lowercase().contains(&exe().to_string_lossy().to_lowercase())
}

pub fn autostart() -> bool {
    task::on(APP) || listed()
}
fn listed() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some()
}
pub fn set_autostart(on: bool) -> Done {
    if on {
        start_with_windows(&exe().to_string_lossy())
    } else {
        unlist();
        task::remove(APP)
    }
}
/// The same with the rights of an administrator, after a question of Windows. A task that was made with them, as when
/// Permanent mode ended or the program was once started that way, does not let its own user take it away.
pub fn end_autostart_as_admin() -> bool {
    let Some(name) = task::full_name(APP) else { return false };
    let _ = crate::permanent::elevated(&folder("SystemRoot", r"System32\schtasks.exe"), &format!("/Delete /TN \"{name}\" /F"));
    !autostart()
}
fn unlist() {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
}
pub fn start_with_windows(path: &str) -> Done {
    if task::add(APP, path).is_ok() {
        unlist();
        return Ok(());
    }
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{path}\""))
}
/// An entry from before becomes a task, for the same file.
pub fn hurry_autostart() {
    if !listed() {
        return;
    }
    if let Some(line) = util::reg_text(HKEY_CURRENT_USER, RUN, APP) {
        let _ = start_with_windows(line.trim().trim_matches('"'));
    }
}

// The helper for keys over programs that run as administrator. It has their rights, so its file lies where
// only an administrator can change it.

const KEYS: &str = "Sixmonthpeek Desktop keys";
/// A file that only an administrator can change.
pub fn protected(name: &str) -> PathBuf {
    folder("ProgramFiles", APP).join(name)
}
fn keys_file() -> PathBuf {
    protected(identity::KEYS_EXE)
}
/// Put a program where another one may be running: that one steps aside.
pub fn put(from: &Path, to: &Path) -> Done {
    let same = || Some(std::fs::read(from).ok()? == std::fs::read(to).ok()?);
    if same() == Some(true) {
        return Ok(());
    }
    let old = to.with_extension("old.exe");
    let _ = std::fs::remove_file(&old);
    if to.exists() && std::fs::remove_file(to).is_err() {
        std::fs::rename(to, &old).map_err(wrong)?;
    }
    std::fs::copy(from, to).map(drop).map_err(wrong)
}
/// The helper, where there is one, is of this version from now on.
pub fn keys_renew() {
    if keys_file().exists() {
        let _ = keys_install();
    }
}
/// Start it, where it has been set up.
pub fn keys_run() {
    if keys_file().exists() {
        util::thread("keys above", || {
            let _ = task::run(KEYS);
        });
    }
}
/// Both of these need an administrator.
pub fn keys_install() -> Done {
    let to = keys_file();
    keys_end();
    std::fs::create_dir_all(to.parent().unwrap_or(&to)).map_err(wrong)?;
    std::fs::copy(exe(), &to).map_err(wrong)?;
    task::add_high(KEYS, &to.to_string_lossy(), "--keys")?;
    task::run(KEYS)
}
pub fn keys_remove() -> Done {
    keys_end();
    crate::instead::give();
    task::remove(KEYS)?;
    let to = keys_file();
    if to.exists() {
        std::fs::remove_file(&to).map_err(wrong)?;
    }
    crate::permanent::clean();
    let _ = std::fs::remove_dir(to.parent().unwrap_or(&to));
    Ok(())
}
pub(crate) fn keys_end() {
    let _ = Command::new("taskkill.exe").args(["/F", "/IM", identity::KEYS_EXE]).creation_flags(CREATE_NO_WINDOW.0).status();
    std::thread::sleep(Duration::from_millis(300));
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
/// Where the installed copy is, or will be: what Installed apps says, as long as there is one, so that it never is there twice.
pub fn home() -> PathBuf {
    let known = util::reg_text(HKEY_CURRENT_USER, REMOVE, "InstallLocation").map(PathBuf::from);
    known.filter(|d| d.is_absolute() && d.join(FILE).is_file()).unwrap_or_else(|| folder("LOCALAPPDATA", "Programs").join(APP))
}
/// Windows does not care about capital letters in paths.
fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs").join(format!("{APP}.lnk"))
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    call(Call::Quit);
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("Sixmonthpeek Desktop is still running")))
}

/// Whether this is the installed copy, and not one that runs from where it was downloaded to.
pub fn installed() -> bool {
    same(&exe(), &home().join(FILE)) && util::reg_text(HKEY_CURRENT_USER, REMOVE, "UninstallString").is_some()
}
/// Install from inside the running program, or remove it, which asks first. A second process does it, as this one has to leave.
pub fn begin(install: bool) -> Done {
    Command::new(exe()).arg(if install { "--install" } else { "--uninstall" }).spawn().map(drop).map_err(wrong)
}
/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), home().join(FILE));
    let moves = !same(&from, &to);
    if moves {
        stop(&to)?;
        std::fs::create_dir_all(home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
    }
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", env!("CARGO_PKG_AUTHORS")),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    if moves {
        // From now on Windows starts the installed copy, not the downloaded one.
        if autostart() {
            start_with_windows(&path)?;
        }
        Command::new(&to).spawn().map_err(wrong)?;
    }
    Ok(())
}

/// Another version runs from the same file now: Installed apps should say so.
pub fn updated() {
    if same(&exe(), &home().join(FILE)) && util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_some() {
        let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    }
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove Sixmonthpeek Desktop from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    let place = home();
    let to = place.join(FILE);
    call(Call::Quit);
    std::thread::sleep(Duration::from_millis(1500));
    crate::parts::give_folders();
    crate::connect::leave_all();
    taskbar::restore();
    set_autostart(false)?;
    if crate::permanent::taken() {
        crate::permanent::ask(false);
    }
    if keys_file().exists() {
        util::run(&exe().to_string_lossy(), "--keys-remove", true);
        // Our own file may be about to go.
        std::thread::sleep(Duration::from_secs(2));
    }
    let _ = std::fs::remove_file(shortcut());
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    // A folder chosen by a variable may hold more than our files.
    let ours = std::env::var_os("SMOOTH_HOME").is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    } else if ours {
        smooth_core::store::forget(&util::data_dir());
    }
    ask(tr("Sixmonthpeek Desktop has been removed."), MB_OK | MB_ICONINFORMATION);
    if same(&exe(), &to) {
        // A running program cannot delete itself, so a command does it a moment later:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), place.display());
        Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(place);
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("SMOOTH_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), &HSTRING::from(APP), MB_OK | MB_ICONERROR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_are_copied_once_and_stay_with_smooth_desktop() {
        let d = std::env::temp_dir().join(format!("sixmonthpeek-adopt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (from, to) = (d.join(ORIGIN), d.join(APP));
        let ours = || std::fs::read_to_string(to.join("config.toml")).ok();
        // Nobody had Smooth Desktop: nothing is made up.
        copy_settings(&from, &to).unwrap();
        assert!(!to.exists());

        std::fs::create_dir_all(&from).unwrap();
        let text = "[bar]\nedge = \"top\"\n";
        std::fs::write(from.join("config.toml"), text).unwrap();
        std::fs::write(from.join("todos.json"), "[]").unwrap();
        copy_settings(&from, &to).unwrap();
        assert_eq!(ours().as_deref(), Some(text));
        assert!(from.join("config.toml").exists() && from.join("todos.json").exists() && !to.join("todos.json").exists());

        // Changed here since: the next start leaves it alone.
        std::fs::write(to.join("config.toml"), "[bar]\nedge = \"bottom\"\n").unwrap();
        copy_settings(&from, &to).unwrap();
        assert!(ours().unwrap().contains("bottom"));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn what_windows_knows_us_by() {
        assert!(REMOVE.ends_with(APP) && KEYS.starts_with(APP));
        assert!(!of_origin(&format!("\"{}\" --files \"%1\"", exe().display())));
    }
}
