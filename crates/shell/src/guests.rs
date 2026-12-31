//! File Pilot and RustWTM in the place of our own file manager and task manager. What opens a folder or shows the tasks
//! asks here first (`parts.rs`). Where the other program is not there, or does not open, ours does it.
//! Neither is ever installed without a click, and what their makers publish is all that is installed.
use crate::acts::At;
use crate::app::{file, App};
use crate::intercept::{self, Wish};
use crate::jobs::{Link, Msg};
use crate::parts::{self, FILES};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::{Config, FilesIn, General, TasksIn};
use smooth_core::guests::{self as rules, Ended, Guest, Told};
use smooth_core::i18n::tr;
use smooth_core::release::{Release, Version};
use smooth_core::store;
use smooth_platform::apps::App as Installed;
use smooth_platform::guests::{self as here, Found};
use smooth_platform::{shell, util, web, wins};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
use windows::Win32::System::Threading::{CreateMutexW, CREATE_NO_WINDOW};
use winrust_common::launch;

/// A program that cannot open ends within this time.
const PATIENCE: Duration = Duration::from_secs(3);

/// Where both were when somebody looked last, and which of them are wanted. What opens something asks from a thread of its
/// own.
static NOW: Mutex<[(Option<Found>, bool); 2]> = Mutex::new([(None, false), (None, false)]);
fn now(guest: Guest) -> (Option<Found>, bool) {
    NOW.lock().unwrap()[guest as usize].clone()
}

/// Look where they are. `true`: something is not as it was.
pub fn look(g: &General) -> bool {
    let now = Guest::ALL.map(|x| (here::find(x), x.chosen(g)));
    std::mem::replace(&mut *NOW.lock().unwrap(), now.clone()) != now
}
/// The same for a process that is not the bar.
pub fn load() {
    let mut g = Config::load(&util::data_dir().join("config.toml")).general;
    if shell::there() {
        // There is nobody else then, see `State::general`.
        (g.own_files, g.own_tasks) = (true, true);
    }
    look(&g);
}
/// Is this the one that does it now?
pub fn uses(guest: Guest) -> bool {
    matches!(now(guest), (Some(_), true))
}

/// `false`: it is not wanted, not there, or did not open.
fn start(guest: Guest, args: &str) -> bool {
    let (Some(it), true) = now(guest) else { return false };
    wins::let_forward();
    let Some(p) = here::start(&it.exe, args) else { return false };
    !p.ended(Some(PATIENCE)).is_some_and(|code| guest.failed(code))
}
pub fn open(files: bool) -> bool {
    if files { start(Guest::FilePilot, "") } else { start(Guest::RustWtm, "--task-manager") }
}
pub fn folder(path: &str) -> bool {
    start(Guest::FilePilot, &rules::folder(path))
}
/// File Pilot cannot be told to select a file yet, so the folder it is in has to do.
pub fn reveal(path: &str) -> bool {
    Path::new(path).parent().is_some_and(|d| folder(&d.to_string_lossy()))
}
/// For our own file manager, whose menu on the desktop opens folders too.
pub fn opener(p: &Path) -> bool {
    load();
    folder(&p.to_string_lossy())
}

/// `--open-files [place]`, which Windows starts for folders.
pub fn asked(args: &[String]) {
    load();
    match intercept::read(args.first().map_or("", |a| a)) {
        Wish::Files => parts::open(true, true),
        Wish::Select(p) => parts::reveal(&p),
        Wish::Folder(p) if parts::folder(&p) => {}
        Wish::Folder(p) => elsewhere(&p),
        Wish::Open(what) => match intercept::place(&what) {
            Some(intercept::Place::Folder(p)) if parts::folder(&p) => {}
            _ => elsewhere(&what),
        },
        Wish::Nothing => {}
    }
}
/// This PC, the Recycle Bin, a phone, the computers of a network: File Pilot knows nothing of those, and Explorer does.
fn elsewhere(what: &str) {
    if shell::there() {
        // Without Explorer they are ours.
        parts::start(&format!("{FILES} {}", launch::quoted_arg(what)));
        return;
    }
    // Should Explorer in turn ask whoever opens folders, that ends here, or it would never end.
    let _mark = unsafe { CreateMutexW(None, false, w!(r"Local\SixmonthpeekElsewhere")) };
    if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS && here::explore(what) {
        std::thread::sleep(Duration::from_secs(2));
        return;
    }
    match intercept::place(what) {
        Some(intercept::Place::Bin) => drop(parts::start(&format!("{FILES} --bin"))),
        Some(intercept::Place::Computer) => drop(parts::start(FILES)),
        _ => {}
    }
}

/// The app that a window of theirs goes under on the bar. Whoever has pinned the one of Windows there, and not this one,
/// has clicked on that, and finds the window where the click was.
pub fn under(exe: &str, apps: &[Installed], pinned: impl Fn(&str) -> bool) -> Option<String> {
    let part = NOW.lock().unwrap().iter().position(|(found, on)| *on && found.as_ref().is_some_and(|f| f.exe.as_os_str().eq_ignore_ascii_case(exe)))?;
    stands_in(part, exe, apps, pinned)
}
fn stands_in(part: usize, exe: &str, apps: &[Installed], pinned: impl Fn(&str) -> bool) -> Option<String> {
    let itself = apps.iter().any(|a| a.target.eq_ignore_ascii_case(exe) && pinned(&a.id)) || pinned(exe);
    parts::stands_for(part, apps).filter(|id| !itself && pinned(id)).map(str::to_string)
}

/// How far an installation is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Idle,
    /// So much of it is here, of a hundred.
    Fetching(u8),
    Installing,
    Failed(String),
}
/// What the settings show of one of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub here: bool,
    pub version: Option<Version>,
    /// By now there is this one.
    pub newer: Option<Version>,
    /// Ctrl+Alt+Del leads to it as well.
    pub everywhere: bool,
    pub stage: Stage,
}
pub enum News {
    Stage(Guest, Stage),
    /// What came of it. An error without a text: somebody said no.
    Ended(Guest, Result<(), Option<String>>),
    /// The newest File Pilot there is.
    Newest(Version),
    /// Ask whether to install what is missing, if there is something and nobody has been asked.
    Offer,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    /// Install it, or the new version of it.
    Get(Guest),
    /// Ours will do instead of those that are missing.
    Decline,
}

impl App {
    /// Look where they are, for all that depends on it. `true` when something is not as it was.
    pub(crate) fn find_guests(&mut self) -> bool {
        let changed = look(&self.st.general());
        for (s, guest) in self.st.guests.iter_mut().zip(Guest::ALL) {
            let found = now(guest).0;
            (s.here, s.version) = (found.is_some(), found.and_then(|f| f.version));
            s.newer = s.newer.filter(|n| s.version.is_some_and(|v| v < *n));
        }
        self.st.guests[Guest::RustWtm as usize].everywhere = here::everywhere();
        if changed {
            self.dirty |= topic::VIEW;
        }
        changed
    }
    pub(crate) fn guest_news(&mut self, n: News) {
        self.dirty |= topic::VIEW;
        match n {
            News::Stage(g, s) => self.st.guests[g as usize].stage = s,
            News::Ended(g, done) => {
                if self.find_guests() {
                    self.take_over();
                }
                let s = &mut self.st.guests[g as usize];
                s.stage = match done {
                    // Whoever installed it says that it went well, and it is nowhere.
                    Ok(()) if !s.here => Stage::Failed(tr("That did not work").into()),
                    Ok(()) | Err(None) => Stage::Idle,
                    Err(Some(e)) => Stage::Failed(e),
                };
            }
            News::Newest(v) => {
                let s = &mut self.st.guests[Guest::FilePilot as usize];
                s.newer = s.version.filter(|have| *have < v).map(|_| v);
                let mut told: Told = store::load(&file("guests.json"));
                if s.version.is_some_and(|have| told.news(have, v)) {
                    let _ = store::save(&file("guests.json"), &told);
                    self.say(&format!("{} {v}", Guest::FilePilot.name()), tr("A new version is out. Click to get it."));
                    if let Some(t) = &mut self.st.toast {
                        t.to = To::Guest(Guest::FilePilot);
                    }
                }
            }
            News::Offer => {
                let due = rules::offer(&self.st.general(), |g| self.st.guests[g as usize].here);
                if due && self.shown.panel.is_none() && !self.game {
                    self.open(What::Welcome(crate::views::guests::STEP), None, None);
                }
            }
        }
    }
    /// The question is asked once, and after the welcome.
    pub(crate) fn guests_after(&mut self, closed: &What) {
        match closed {
            What::Welcome(crate::views::guests::STEP) => self.set(|c| c.general.guests_offered = true),
            What::Welcome(_) => self.link.send(Msg::Guests(News::Offer)),
            _ => {}
        }
    }
    pub(crate) fn guest(&mut self, what: Do, at: At) {
        self.dirty |= topic::VIEW;
        match what {
            Do::Decline => {
                let missing = Guest::ALL.map(|g| !self.st.guests[g as usize].here);
                self.set(|c| {
                    if missing[Guest::FilePilot as usize] {
                        c.general.files_in = FilesIn::BuiltIn;
                    }
                    if missing[Guest::RustWtm as usize] {
                        c.general.tasks_in = TasksIn::BuiltIn;
                    }
                });
                self.close(true);
            }
            // A test installs nothing.
            Do::Get(_) if self.run.hands_off => {}
            Do::Get(g) if matches!(self.st.guests[g as usize].stage, Stage::Fetching(_) | Stage::Installing) => {}
            Do::Get(g) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Guest(g)) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                let found = now(g).0;
                let running = found.as_ref().is_some_and(|f| self.st.wins.iter().any(|w| f.exe.as_os_str().eq_ignore_ascii_case(&w.exe)));
                match winget() {
                    _ if g == Guest::RustWtm => {
                        self.st.guests[g as usize].stage = Stage::Fetching(0);
                        run(&self.link, g, |say| rustwtm(say));
                    }
                    // The file of a program that is running cannot be replaced.
                    Some(_) if running && found.as_ref().is_some_and(|f| f.winget) => {
                        self.st.guests[g as usize].stage = Stage::Failed(tr("Close {} and try again").replace("{}", g.name()));
                    }
                    Some(winget) if found.as_ref().is_none_or(|f| f.winget) => {
                        self.st.guests[g as usize].stage = Stage::Installing;
                        run(&self.link, g, move |_| file_pilot(&winget, found.is_some()));
                    }
                    // Not every Windows has winget, and one that came with its own installer winget does not replace.
                    _ => self.act(Act::Url(g.page().into()), at),
                }
            }
        }
    }
}

fn run(link: &Link, guest: Guest, work: impl FnOnce(&dyn Fn(Stage)) -> Result<(), Option<String>> + Send + 'static) {
    let link = link.clone();
    util::thread("guest", move || {
        let done = work(&|s| link.send(Msg::Guests(News::Stage(guest, s))));
        link.send(Msg::Guests(News::Ended(guest, done)));
    });
}

/// File Pilot does not look for new versions itself yet. winget has them, and its list is on GitHub.
pub fn look_for_news(link: &Link) {
    if uses(Guest::FilePilot) {
        let link = link.clone();
        util::thread("guest", move || {
            if let Some(v) = web::get(rules::FILE_PILOT).ok().and_then(|t| rules::newest(&t)) {
                link.send(Msg::Guests(News::Newest(v)));
            }
        });
    }
}

/// Comes with most Windows, as an alias: there is nothing behind it that could be opened as a file.
fn winget() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\WindowsApps\winget.exe");
    std::fs::symlink_metadata(&p).is_ok().then_some(p)
}
/// Whoever clicked was told that this accepts the terms of File Pilot.
fn file_pilot(winget: &Path, update: bool) -> Result<(), Option<String>> {
    let done = Command::new(winget)
        .args([if update { "upgrade" } else { "install" }, "--id", rules::PACKAGE, "--exact", "--source", "winget", "--silent"])
        .args(["--disable-interactivity", "--accept-package-agreements", "--accept-source-agreements"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .status()
        .map_err(|e| Some(e.to_string()))?;
    if done.success() { Ok(()) } else { Err(Some(format!("{} (0x{:08X})", tr("That did not work"), done.code().unwrap_or(0) as u32))) }
}

/// The newest RustWTM: fetched from its makers, checked, and handed to the installer of Windows, which asks for permission.
fn rustwtm(say: &dyn Fn(Stage)) -> Result<(), Option<String>> {
    let json = web::get(rules::RUSTWTM).map_err(|_| Some(tr("GitHub does not answer").to_string()))?;
    let r = rules::installer(&json).ok_or_else(|| Some(tr("That did not work").to_string()))?;
    let path = util::data_dir().join("downloads").join(format!("RustWTM-{}.msi", r.version));
    let done = fetch(&r, &path, &|p| say(Stage::Fetching(p))).map_err(Some).and_then(|held| {
        say(Stage::Installing);
        let done = install(&path);
        drop(held);
        done
    });
    let _ = std::fs::remove_file(&path);
    done
}
/// It stays open until it is installed: nobody can put something else in its place once it was checked.
fn fetch(r: &Release, path: &Path, so_far: &dyn Fn(u8)) -> Result<std::fs::File, String> {
    let mut last = 0;
    let bytes = web::fetch(&r.url, rules::LARGEST as usize, |n| {
        let now = (n as u64 * 100 / r.size).min(100) as u8;
        if std::mem::replace(&mut last, now) != now {
            so_far(now);
        }
    });
    hold(r, path, bytes.map_err(|e| e.message())?)
}
fn hold(r: &Release, path: &Path, bytes: Vec<u8>) -> Result<std::fs::File, String> {
    use std::io::Read;
    let write = || {
        std::fs::create_dir_all(path.parent().unwrap_or(Path::new("")))?;
        std::fs::write(path, bytes)?;
        let mut f = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(path)?;
        let mut now = Vec::with_capacity(r.size as usize);
        f.read_to_end(&mut now)?;
        Ok::<_, std::io::Error>((f, now))
    };
    let (f, now) = write().map_err(|e| e.to_string())?;
    if now.len() as u64 == r.size && util::sha256(&now) == r.sum { Ok(f) } else { Err(tr("What arrived is not what was published").into()) }
}
fn install(msi: &Path) -> Result<(), Option<String>> {
    let msiexec = format!(r"{}\System32\msiexec.exe", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()));
    let failed = |more: String| Err(Some(format!("{}{more}", tr("That did not work"))));
    match here::start(Path::new(&msiexec), &format!("/i \"{}\" /passive /norestart", msi.display())).and_then(|p| p.ended(None)).map(rules::msi) {
        Some(Ended::Well) => Ok(()),
        Some(Ended::Declined) => Err(None),
        Some(Ended::Badly(code)) => failed(format!(" ({code})")),
        None => failed(String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_their_windows_go_on_the_bar() {
        let app = |id: &str, target: &str| Installed { id: id.into(), name: id.into(), target: target.into(), ..Default::default() };
        let apps = [app(smooth_core::tasks::EXPLORER, ""), app("File Pilot", r"C:\F\FPilot.exe"), app("Tasks", r"C:\Windows\System32\taskmgr.exe")];
        let under = |part, exe: &str, pins: &[&str]| stands_in(part, exe, &apps, |id| pins.contains(&id));
        // The folder that everybody has on the bar opens it.
        assert_eq!(under(0, r"c:\f\fpilot.exe", &[smooth_core::tasks::EXPLORER]).as_deref(), Some(smooth_core::tasks::EXPLORER));
        assert_eq!(under(1, r"C:\R\rustwtm.exe", &["Tasks"]).as_deref(), Some("Tasks"));
        // It has a place of its own, or neither has one.
        assert_eq!(under(0, r"C:\F\FPilot.exe", &[smooth_core::tasks::EXPLORER, "File Pilot"]), None);
        assert_eq!(under(0, r"C:\F\FPilot.exe", &[]), None);
        assert_eq!(under(1, r"C:\R\rustwtm.exe", &["Tasks", r"C:\R\rustwtm.exe"]), None);
    }

    #[test]
    fn only_what_was_published_is_held_and_nobody_changes_it() {
        let dir = std::env::temp_dir().join(format!("sixmonthpeek-guest-{}", std::process::id()));
        let path = dir.join("x.msi");
        let r = Release { version: Version(1, 0, 0), url: String::new(), size: 3, sum: util::sha256(b"abc") };
        assert!(hold(&r, &path, b"abd".to_vec()).is_err() && hold(&r, &path, b"abcd".to_vec()).is_err());
        let held = hold(&r, &path, b"abc".to_vec()).unwrap();
        assert!(std::fs::write(&path, b"xyz").is_err() && std::fs::remove_file(&path).is_err() && std::fs::rename(&path, dir.join("y")).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"abc", "the installer can read it meanwhile");
        drop(held);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The list of winget on GitHub, as it is today.
    #[test]
    #[ignore = "asks GitHub"]
    fn the_newest_file_pilot_is_found() {
        let v = rules::newest(&web::get(rules::FILE_PILOT).unwrap()).unwrap();
        println!("File Pilot {v} is the newest that winget has");
        assert!(v >= Version(0, 8, 5));
    }
    /// The real one, from GitHub. Unpacked for a look by the installer of Windows (`/a`), which installs nothing.
    #[test]
    #[ignore = "fetches 42 MB"]
    fn the_installer_of_rustwtm_arrives_whole() {
        let dir = std::env::temp_dir().join(format!("sixmonthpeek-msi-{}", std::process::id()));
        let r = rules::installer(&web::get(rules::RUSTWTM).unwrap()).unwrap();
        let heard = std::cell::RefCell::new(vec![]);
        let path = dir.join("rustwtm.msi");
        let held = fetch(&r, &path, &|p| heard.borrow_mut().push(p)).unwrap();
        assert!(heard.borrow().len() > 20 && heard.borrow().is_sorted() && heard.borrow().last() == Some(&100));
        let args = format!("/a \"{}\" /qn TARGETDIR=\"{}\"", path.display(), dir.join("out").display());
        let code = here::start(Path::new(r"C:\Windows\System32\msiexec.exe"), &args).unwrap().ended(None);
        println!("RustWTM {}, msiexec /a while it is held: {code:?}", r.version);
        assert_eq!(code, Some(0));
        drop(held);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
