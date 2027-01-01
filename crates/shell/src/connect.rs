//! Connects the bar with the agents that can tell how they stand, and takes that back again, when somebody clicks there. Their
//! own programs do it with the files from `core/connect.rs`, so nobody else writes into their settings.
use crate::app::App;
use crate::jobs::{Link, Msg};
use crate::views::topic;
use smooth_core::config::Agents;
use smooth_core::connect::{self as rules, LIST, NAME, OLDEST, OLDEST_CODEX};
use smooth_core::i18n::tr;
use smooth_core::limits::Who;
use smooth_core::release::Version;
use smooth_core::told::Source;
use smooth_platform::util;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// Those with a system of plugins.
pub const ALL: [Source; 3] = [Source::Hermes, Source::ClaudeCode, Source::Codex];

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Idle,
    Joining,
    Leaving,
    Failed(String),
}
/// What the settings show of one of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub here: bool,
    pub on: bool,
    /// It is on, but Codex runs nothing before it has asked for that.
    pub asks: bool,
    pub stage: Stage,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Join(Source),
    Leave(Source),
}
pub enum News {
    /// Which of them are here, which are connected, and which of those still ask.
    Seen([(bool, bool, bool); 3]),
    Done(Source, Result<(), String>),
}

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}
fn own() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// Its own program. It may have been installed after this one was started, so not only where Windows would look.
fn program(s: Source) -> Option<PathBuf> {
    let (names, places) = match s {
        Source::Hermes => (["hermes.exe", "hermes.cmd"], [var("LOCALAPPDATA").map(|p| p.join(r"Microsoft\WindowsApps")), None]),
        Source::ClaudeCode => (["claude.exe", "claude.cmd"], [var("USERPROFILE").map(|p| p.join(r".local\bin")), var("APPDATA").map(|p| p.join("npm"))]),
        Source::Codex => (["codex.exe", "codex.cmd"], [var("LOCALAPPDATA").map(|p| p.join(r"Programs\OpenAI\Codex\bin")), var("APPDATA").map(|p| p.join("npm"))]),
    };
    search(names, places)
}
fn search(names: [&str; 2], places: [Option<PathBuf>; 2]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    // An alias of Windows cannot be opened as a file, but it is there.
    std::env::split_paths(&path).chain(places.into_iter().flatten()).flat_map(|d| names.map(|n| d.join(n))).find(|p| p.symlink_metadata().is_ok())
}
/// The program that knows these limits.
pub fn knows(who: Who) -> Option<PathBuf> {
    match who {
        Who::ClaudeCode => program(Source::ClaudeCode),
        Who::Codex => program(Source::Codex),
        Who::Antigravity => search(["agy.exe", "agy.cmd"], [var("LOCALAPPDATA").map(|p| p.join(r"agy\bin")), None]),
    }
}
/// Where it keeps its settings.
fn home(s: Source) -> PathBuf {
    match s {
        Source::Hermes => var("HERMES_HOME").or_else(|| var("LOCALAPPDATA").map(|p| p.join("hermes"))),
        Source::ClaudeCode => var("CLAUDE_CONFIG_DIR").or_else(|| var("USERPROFILE").map(|p| p.join(".claude"))),
        Source::Codex => var("CODEX_HOME").or_else(|| var("USERPROFILE").map(|p| p.join(".codex"))),
    }
    .unwrap_or_default()
}
/// Hermes Agent has a home for every profile, each with settings and plugins of its own.
struct Profile {
    name: String,
    home: PathBuf,
}
impl Profile {
    fn all() -> Vec<Profile> {
        let root = home(Source::Hermes);
        let named = std::fs::read_dir(root.join("profiles")).into_iter().flatten().flatten().filter(|e| e.path().join("config.yaml").is_file());
        let named: Vec<_> = named.filter_map(|e| Some(Profile { name: e.file_name().into_string().ok()?, home: e.path() })).collect();
        std::iter::once(Profile { name: "default".into(), home: root }).chain(named).collect()
    }
    /// Where our files for it are.
    fn place(&self) -> PathBuf {
        self.home.join("plugins").join(NAME)
    }
    fn is_on(&self) -> bool {
        self.place().join(rules::HERMES[0].0).exists() && rules::on_in_hermes(&std::fs::read_to_string(self.home.join("config.yaml")).unwrap_or_default())
    }
    fn is_of_today(&self) -> bool {
        self.is_on() && rules::HERMES.iter().all(|f| same(self.place().join(f.0), f.1))
    }
    /// Is it to be joined when this program starts? `joined` has the names of those that were, a line for each.
    fn behind(&self, joined: &str) -> bool {
        if joined.lines().any(|l| l.strip_prefix(HALF) == Some(&self.name)) {
            return true;
        }
        if self.is_on() {
            return !self.is_of_today();
        }
        // Where somebody has switched it off or thrown it out it stays like that.
        !self.place().exists() && !joined.lines().any(|name| name == self.name)
    }
    fn join(&self, exe: &Path) -> Result<(), String> {
        let was = std::fs::read_to_string(joined()).unwrap_or_default();
        if !self.behind(&was) && self.is_of_today() {
            return Ok(());
        }
        let again = self.is_on();
        if again {
            std::fs::create_dir_all(joined().with_file_name("")).and_then(|()| std::fs::write(joined(), half(&was, &self.name))).map_err(|e| e.to_string())?;
        }
        write(&self.place(), rules::HERMES).map_err(|e| e.to_string())?;
        if again {
            // A Hermes that runs has the old files in memory. It takes the new ones when this is switched on, which it has to be off for.
            ask(exe, &["-p", &self.name, "plugins", "disable", NAME], 180)?;
        }
        ask(exe, &["-p", &self.name, "plugins", "enable", NAME, "--no-allow-tool-override"], 180)?;
        if self.is_on() { Ok(()) } else { Err(tr("That did not work").into()) }
    }
    fn leave(&self, exe: Option<&Path>) {
        if let Some(exe) = exe.filter(|_| self.place().exists() || self.is_on()) {
            let _ = ask(exe, &["-p", &self.name, "plugins", "remove", NAME], 60);
        }
        let _ = std::fs::remove_dir_all(self.place());
    }
}

/// The list we make for Claude Code, or for Codex.
fn list(s: Source) -> PathBuf {
    util::data_dir().join("agents").join(s.id())
}
/// What is in it, for this version of theirs.
fn files(s: Source, theirs: Version) -> Vec<(&'static str, String)> {
    let exe = own();
    let exe = exe.to_string_lossy();
    if s == Source::Codex { rules::codex(&exe) } else { rules::claude_code(&exe, theirs) }
}
/// Before the name of a profile that is being given new files. Should that end half way, it is gone on with the next time.
const HALF: &str = "? ";
fn half(joined: &str, name: &str) -> String {
    let (mut out, mut there) = (String::new(), false);
    for l in joined.lines() {
        let this = l.strip_prefix(HALF).unwrap_or(l) == name;
        there |= this;
        out += &if this { format!("{HALF}{name}\n") } else { format!("{l}\n") };
    }
    if there { out } else { out + HALF + name + "\n" }
}
/// The names of the profiles that were joined.
fn joined() -> PathBuf {
    util::data_dir().join("agents").join("hermes.txt")
}
/// Those that are to be joined now, or again.
fn behind() -> Vec<Profile> {
    let names = std::fs::read_to_string(joined()).unwrap_or_default();
    Profile::all().into_iter().filter(|p| p.behind(&names)).collect()
}
fn join_all(profiles: &[Profile], exe: &Path) -> Result<(), String> {
    profiles.iter().try_for_each(|p| p.join(exe))?;
    let names: String = Profile::all().iter().map(|p| format!("{}\n", p.name)).collect();
    std::fs::create_dir_all(joined().with_file_name("")).and_then(|()| std::fs::write(joined(), names)).map_err(|e| e.to_string())
}
fn is_on(s: Source) -> bool {
    let read = |name: &str| std::fs::read_to_string(home(s).join(name)).unwrap_or_default();
    match s {
        Source::Hermes => Profile::all().iter().any(Profile::is_on),
        Source::ClaudeCode => rules::on_in_claude_code(&read("settings.json")),
        Source::Codex => rules::on_in_codex(&read("config.toml")).is_some(),
    }
}
fn look() -> [(bool, bool, bool); 3] {
    let asks = |s| s == Source::Codex && rules::on_in_codex(&std::fs::read_to_string(home(s).join("config.toml")).unwrap_or_default()) == Some(false);
    ALL.map(|s| (program(s).is_some(), is_on(s), asks(s)))
}

/// What it says to this, or why it did not do it. It may have to ask the network first, but not for ever.
fn ask(exe: &Path, args: &[&str], seconds: u64) -> Result<String, String> {
    let wrong = || tr("That did not work").to_string();
    let child = Command::new(exe).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(|e| e.to_string())?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(child.wait_with_output()));
    let out = rx.recv_timeout(Duration::from_secs(seconds)).map_err(|_| wrong())?.map_err(|e| e.to_string())?;
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        return Ok(said);
    }
    // The last thing it says is most likely the reason.
    let all = said + "\n" + &String::from_utf8_lossy(&out.stderr);
    Err(all.lines().map(str::trim).rfind(|l| !l.is_empty()).map_or_else(wrong, |l| l.chars().take(90).collect()))
}
fn write<'a>(to: &Path, files: impl IntoIterator<Item = (&'static str, &'a str)>) -> std::io::Result<()> {
    for (name, text) in files {
        let path = to.join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(to))?;
        std::fs::write(path, text)?;
    }
    Ok(())
}

fn join(s: Source) -> Result<(), String> {
    let wrong = || tr("That did not work").to_string();
    let exe = program(s).ok_or_else(wrong)?;
    let done = if s == Source::Hermes {
        join_all(&Profile::all(), &exe)
    } else {
        let (oldest, add) = if s == Source::Codex { (OLDEST_CODEX, "add") } else { (OLDEST, "install") };
        let theirs = ask(&exe, &["--version"], 30).ok().and_then(|t| rules::version(&t)).filter(|v| *v >= oldest).ok_or_else(|| tr("Update {} and try again").replace("{}", s.name()))?;
        // What an older one of us has left there is not replaced otherwise.
        let _ = leave(s);
        let (at, files) = (list(s), files(s, theirs));
        write(&at, files.iter().map(|f| (f.0, f.1.as_str())))
            .map_err(|e| e.to_string())
            .and_then(|()| ask(&exe, &["plugin", "marketplace", "add", &at.to_string_lossy()], 60))
            .and_then(|_| ask(&exe, &["plugin", add, &format!("{NAME}@{LIST}")], 60))
            .and_then(|_| if is_on(s) { Ok(()) } else { Err(wrong()) })
    };
    if done.is_err() {
        // Nothing half done stays behind.
        let _ = leave(s);
    }
    done
}
fn leave(s: Source) -> Result<(), String> {
    let exe = program(s);
    if s == Source::Hermes {
        Profile::all().iter().for_each(|p| p.leave(exe.as_deref()));
        let _ = std::fs::remove_file(joined());
    } else {
        if let Some(exe) = exe.filter(|_| list(s).exists() || is_on(s)) {
            let _ = ask(&exe, &["plugin", if s == Source::Codex { "remove" } else { "uninstall" }, &format!("{NAME}@{LIST}")], 60);
            let _ = ask(&exe, &["plugin", "marketplace", "remove", LIST], 60);
        }
        let _ = std::fs::remove_dir_all(list(s));
    }
    if is_on(s) { Err(tr("That did not work").into()) } else { Ok(()) }
}

fn same(path: PathBuf, text: &str) -> bool {
    std::fs::read_to_string(path).is_ok_and(|t| t == text)
}
/// Our files that are there came with another version of this program, or it was somewhere else then.
fn stale(s: Source) -> bool {
    match s {
        Source::Hermes => !behind().is_empty(),
        // Made for the Claude Code that was there then, which is not worth starting it for.
        _ => ![OLDEST, Version(u32::MAX, 0, 0)].iter().any(|v| files(s, *v).iter().all(|f| same(list(s).join(f.0), &f.1))),
    }
}
/// Whoever is connected gets the files of this version, and a new profile gets them as well.
pub fn refresh() {
    util::thread("connect", catch_up);
}
fn catch_up() {
    if is_on(Source::Hermes) && stale(Source::Hermes) {
        if let Some(exe) = program(Source::Hermes) {
            let _ = join_all(&behind(), &exe);
        }
    }
    for s in [Source::ClaudeCode, Source::Codex].into_iter().filter(|s| is_on(*s) && stale(*s)) {
        let _ = join(s);
    }
}
/// This program goes, and what it has put somewhere else goes with it.
pub fn leave_all() {
    for s in ALL.into_iter().filter(|s| is_on(*s)) {
        let _ = leave(s);
    }
}

pub fn look_again(link: &Link) {
    let link = link.clone();
    util::thread("connect", move || link.send(Msg::Connect(News::Seen(look()))));
}

impl App {
    pub(crate) fn connect_news(&mut self, n: News) {
        self.dirty |= topic::VIEW;
        match n {
            News::Seen(now) => {
                for (seen, (here, on, asks)) in self.st.links.iter_mut().zip(now) {
                    (seen.here, seen.on, seen.asks) = (here, on, asks);
                }
            }
            News::Done(s, done) => {
                if let Some(i) = ALL.iter().position(|a| *a == s) {
                    let was = std::mem::replace(&mut self.st.links[i].stage, done.map_or_else(Stage::Failed, |()| Stage::Idle));
                    if was == Stage::Joining && self.st.links[i].stage == Stage::Idle && self.st.cfg.alerts.agents == Agents::Off {
                        // Nobody connects one to hear nothing of it.
                        self.set(|c| c.alerts.agents = Agents::Needed);
                    }
                    if was == Stage::Leaving && self.st.links[i].stage == Stage::Idle {
                        self.agents_muted(s, true);
                    }
                }
                look_again(&self.link);
            }
        }
    }
    pub(crate) fn connect(&mut self, what: Do) {
        let (s, stage) = match what {
            Do::Join(s) => (s, Stage::Joining),
            Do::Leave(s) => (s, Stage::Leaving),
        };
        let Some(seen) = ALL.iter().position(|a| *a == s).map(|i| &mut self.st.links[i]) else { return };
        // A test changes nothing of anybody.
        if self.run.hands_off || matches!(seen.stage, Stage::Joining | Stage::Leaving) {
            return;
        }
        seen.stage = stage;
        self.dirty |= topic::VIEW;
        if what == Do::Join(s) {
            self.agents_muted(s, false);
        }
        let link = self.link.clone();
        util::thread("connect", move || {
            let done = match what {
                Do::Join(s) => join(s),
                Do::Leave(s) => leave(s),
            };
            link.send(Msg::Connect(News::Done(s, done)));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asked_and_answered() {
        let cmd = PathBuf::from(std::env::var_os("ComSpec").unwrap());
        assert_eq!(ask(&cmd, &["/d", "/c", "echo fine"], 20).unwrap().trim(), "fine");
        assert_eq!(ask(&cmd, &["/d", "/c", "echo first& echo the reason 1>&2& exit 3"], 20), Err("the reason".into()));
        assert_eq!(ask(&cmd, &["/d", "/c", "exit 3"], 20), Err(tr("That did not work").into()));
        let start = std::time::Instant::now();
        assert!(ask(&cmd, &["/d", "/c", "ping -n 6 127.0.0.1 >nul"], 1).is_err() && start.elapsed() < Duration::from_secs(4));
        assert!(ask(Path::new(r"C:\nothing\here.exe"), &[], 1).is_err());
    }
    #[test]
    fn files_where_they_belong() {
        let dir = std::env::temp_dir().join(format!("smooth-connect-{}", std::process::id()));
        write(&dir, [("a/b/c.txt", "one"), ("d.txt", "two")]).unwrap();
        assert_eq!((std::fs::read_to_string(dir.join("a/b/c.txt")).unwrap(), std::fs::read_to_string(dir.join("d.txt")).unwrap()), ("one".into(), "two".into()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn which_profiles_are_behind() {
        let dir = std::env::temp_dir().join(format!("smooth-profile-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = Profile { name: "work".into(), home: dir.clone() };
        let set = |on: bool| std::fs::write(dir.join("config.yaml"), format!("plugins:\n  enabled:\n    - {}\n", if on { NAME } else { "other" })).unwrap();
        set(false);
        assert!(p.behind("default\nworker\n"), "it is new: the others were joined before it was there");
        assert!(!p.behind("default\r\nwork\r\n"), "somebody has thrown us out there, and means it");
        write(&p.place(), rules::HERMES).unwrap();
        assert!(!p.behind(""), "switched off");
        set(true);
        assert!(!p.behind("work"), "all is well");
        std::fs::write(p.place().join("board.py"), "of another version").unwrap();
        assert!(p.behind("work"));
        // To give it new files it is switched off for a moment. Whoever is stopped there has not meant it.
        write(&p.place(), rules::HERMES).unwrap();
        let half = half("default\nwork\nworker\n", "work");
        assert_eq!(half, "default\n? work\nworker\n");
        set(false);
        assert!(p.behind(&half), "off, with the new files");
        set(true);
        assert!(p.behind(&half), "on, but nobody knows whether Hermes has taken them");
        assert!(!Profile { name: "worker".into(), home: dir.clone() }.behind(&half));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Whole folders, to see that all is as it was.
    fn everything(dir: &Path, skip: &[&str]) -> std::collections::BTreeMap<PathBuf, String> {
        let mut all = std::collections::BTreeMap::new();
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if skip.iter().any(|s| e.file_name().eq_ignore_ascii_case(s)) {
                continue;
            }
            if e.path().is_dir() { all.extend(everything(&e.path(), skip)) } else { drop(all.insert(e.path(), std::fs::read_to_string(e.path()).unwrap_or_default())) }
        }
        all
    }
    /// Started while a Hermes Agent runs that has an older one of us in memory. It has to be one of its own.
    #[test]
    #[ignore = "changes the Hermes Agent it finds"]
    fn a_new_version_of_us() {
        assert!(std::env::var_os("SMOOTH_CONNECT_TEST").is_some() && home(Source::Hermes).to_string_lossy().contains("scratch"), "not in the home of the user");
        assert!(is_on(Source::Hermes) && stale(Source::Hermes));
        catch_up();
        assert!(Profile::all().iter().all(Profile::is_of_today) && !stale(Source::Hermes));
        let names = std::fs::read_to_string(joined()).unwrap();
        assert!(!names.contains(HALF) && Profile::all().iter().all(|p| names.lines().any(|l| l == p.name)), "{names}");
    }
    /// With the real programs, but a home of its own for each of them, which has to be named. `lab_connect.py` does that.
    #[test]
    #[ignore = "starts Hermes Agent, Claude Code and Codex"]
    fn there_and_back() {
        assert!(std::env::var_os("SMOOTH_CONNECT_TEST").is_some() && ALL.iter().all(|s| home(*s).to_string_lossy().contains("scratch")), "not in the home of the user");
        for (s, settings) in [(Source::Hermes, "config.yaml"), (Source::ClaudeCode, "settings.json"), (Source::Codex, "config.toml")] {
            let Some(exe) = program(s) else {
                println!("{}: not here", s.name());
                continue;
            };
            let homes = || if s == Source::Hermes { Profile::all().into_iter().map(|p| p.home).collect() } else { vec![home(s)] };
            let read = || homes().iter().map(|h| std::fs::read_to_string(h.join(settings)).unwrap_or_default().replace("\r\n", "\n")).collect::<Vec<_>>();
            println!("{}: {}, on {}", s.name(), exe.display(), is_on(s));
            // The first command also gets their own house in order.
            let _ = ask(&exe, if s == Source::Hermes { &["plugins", "list"] } else { &["plugin", "list"] }, 180);
            if s == Source::Hermes {
                ask(&exe, &["profile", "create", "second"], 240).unwrap();
            }
            assert!(!is_on(s));
            let _ = (join(s), leave(s));
            let before = read();
            let start = std::time::Instant::now();
            assert_eq!(join(s), Ok(()));
            assert!(is_on(s) && !stale(s) && read().iter().zip(&before).all(|(now, was)| now != was), "{:?}", read());
            println!("joined in {:.1} s", start.elapsed().as_secs_f32());
            assert_eq!(look()[ALL.iter().position(|a| *a == s).unwrap()], (true, true, s == Source::Codex), "Codex has not asked yet");
            // Once more changes nothing, and an old file is replaced.
            let ours: Vec<_> = if s == Source::Hermes { Profile::all().iter().map(Profile::place).collect() } else { vec![list(s)] };
            assert!(s != Source::Hermes || ours.len() == 2 && Profile::all().iter().all(Profile::is_on), "in every profile");
            std::fs::write(ours.last().unwrap().join(if s == Source::Hermes { "board.py" } else { "plugin/hooks/hooks.json" }), "{}").unwrap();
            assert!(stale(s));
            assert_eq!(join(s), Ok(()));
            assert!(is_on(s) && !stale(s));
            if s == Source::Hermes {
                let on = || Profile::all().iter().map(|p| (p.name.clone(), p.is_on())).collect::<Vec<_>>();
                ask(&exe, &["-p", "second", "plugins", "remove", NAME], 60).unwrap();
                assert!(!stale(s), "thrown out of one profile: {:?}", on());
                ask(&exe, &["profile", "create", "third"], 240).unwrap();
                assert!(stale(s), "there is a new one: {:?}", on());
                catch_up();
                assert_eq!(on().iter().map(|p| (p.0.as_str(), p.1)).collect::<Vec<_>>(), [("default", true), ("second", false), ("third", true)]);
                ask(&exe, &["profile", "delete", "third", "--yes"], 120).unwrap();
            }
            assert_eq!(leave(s), Ok(()));
            assert!(!is_on(s) && !joined().exists() && !ours.iter().any(|p| p.exists()));
            assert_eq!(read(), before, "the settings are as they were");
            assert_eq!(leave(s), Ok(()), "nothing to leave");
            println!("left: {:?}", everything(&home(s).join("plugins"), &["cache", "google", "weixin", "qqbot", "hermes-mobile-app-connector"]).keys().collect::<Vec<_>>());
        }
    }
}
