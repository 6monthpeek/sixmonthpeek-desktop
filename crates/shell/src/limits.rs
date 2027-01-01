//! Asks Claude Code, Codex and Antigravity how much of their plans is used. Only when somebody opens the panel of the agents, and
//! not again for some minutes: nothing of this runs while nobody looks. What they say is kept in memory and nowhere else.
use crate::app::{App, Tick};
use crate::connect::knows;
use crate::jobs::Msg;
use crate::state::What;
use crate::views::topic;
use smooth_core::config::Island;
use smooth_core::limits::{read, recent, shared, told, Account, Answer, Asking, Row, Who, FRESH, GIVE_UP, SHARED};
use smooth_platform::util;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use winrust_common::proc;

/// Hermes Agent writes its numbers down about as often while its own panel is open.
const LOOK: u64 = 60_000;

/// What is known of one of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub here: bool,
    pub stage: Stage,
    pub rows: Vec<Row>,
    /// When it said that.
    pub at: i64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Idle,
    Asked,
    Failed,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    asking: Asking,
    pub of: [Seen; 3],
    /// What Hermes Agent knows of its accounts, and when it was written down. `None`: nobody there tells.
    hermes: Option<(i64, Vec<Account>)>,
}
pub enum News {
    /// It is on this computer, and has been asked.
    Here,
    Away,
    /// `None` also if it did not answer at all.
    Told(Answer),
}
impl Known {
    fn all_in_hermes(&self, now: i64) -> (i64, &[Account]) {
        self.hermes.as_ref().filter(|(at, _)| recent(*at, now)).map_or((0, &[][..]), |(at, all)| (*at, all))
    }
    /// The accounts in Hermes Agent that no program here has told of itself.
    pub fn in_hermes(&self, now: i64) -> impl Iterator<Item = &Account> {
        let all = self.all_in_hermes(now).1;
        let there: Vec<_> = Who::ALL.iter().zip(&self.of).filter_map(|(who, s)| told(all, *who, &s.rows)).collect();
        all.iter().enumerate().filter(move |(i, _)| !there.contains(i)).map(|(_, a)| a)
    }
    /// What a program has said of itself, with the newer numbers of Hermes Agent where that knows the same account.
    pub fn rows(&self, i: usize, now: i64) -> Vec<Row> {
        let (s, (at, all)) = (&self.of[i], self.all_in_hermes(now));
        let mut rows = s.rows.clone();
        if let (true, Some(a), Some(r)) = (at > s.at, told(all, Who::ALL[i], &rows), rows.iter_mut().find(|r| !r.extra)) {
            *r = Row { of: std::mem::take(&mut r.of), ..all[a].row.clone() };
        }
        rows
    }
    /// When Hermes Agent wrote down its numbers, if that is a while ago.
    pub fn old_in_hermes(&self, now: i64) -> Option<i64> {
        let (at, all) = self.all_in_hermes(now);
        (!all.is_empty() && now - at > 2 * FRESH).then_some(at)
    }
    /// For pictures.
    pub fn hermes_wrote(&mut self, text: &str) {
        self.hermes = shared(text);
    }
    pub fn hermes_tells(&self) -> bool {
        self.hermes.is_some()
    }
    /// `again`: nobody has just opened the panel, it is still open.
    fn begin(&mut self, now: i64, again: bool) -> bool {
        let wanted = if again { self.asking.again(now) } else { self.asking.wanted(now) };
        if wanted {
            self.asking.begin(now);
            self.of.iter_mut().for_each(|s| s.stage = Stage::Asked);
        }
        wanted
    }
    fn hear(&mut self, who: Who, news: News, now: i64) {
        let Some(s) = Who::ALL.iter().position(|w| *w == who).map(|i| &mut self.of[i]) else { return };
        match news {
            News::Here => return s.here = true,
            News::Away => *s = Seen::default(),
            News::Told(Some(rows)) => (s.rows, s.stage, s.at) = (rows, Stage::Idle, now),
            // What it has said before is still better than nothing.
            News::Told(None) => s.stage = Stage::Failed,
        }
        if self.of.iter().all(|s| s.stage != Stage::Asked) {
            self.asking.done(now, self.of.iter().all(|s| s.stage == Stage::Idle));
        }
    }
}

/// The newest of the files that plugins in the app of Hermes Agent keep for others, each in a folder of its own.
fn from_hermes(data: &Path) -> Option<(i64, Vec<Account>)> {
    let small = |p: &Path| p.metadata().is_ok_and(|m| m.len() < 64 * 1024);
    let files = std::fs::read_dir(data).ok()?.flatten().map(|e| e.path().join(SHARED)).filter(|p| small(p));
    files.filter_map(|p| shared(&std::fs::read_to_string(p).ok()?)).max_by_key(|f| f.0)
}
/// Where that app keeps them.
fn hermes_data() -> PathBuf {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("HERMES_DESKTOP_USER_DATA_DIR").unwrap_or_else(|| var("APPDATA").unwrap_or_default().join("Hermes")).join(r"plugin-files\data")
}

/// What it answers to this. It is ended if it has not done so in time, with all it has started.
fn ask(exe: &Path, args: &[&str], question: &str, time: Duration, answer: impl Fn(&str) -> Option<Answer> + Send + 'static) -> Answer {
    let end = Instant::now() + time;
    let mut child = Command::new(exe).args(args).current_dir(std::env::temp_dir()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    let (mut to, from) = (child.stdin.take()?, child.stdout.take()?);
    // One that reads nothing has ended by itself, and then there is no answer either.
    let _ = to.write_all(question.as_bytes()).and_then(|()| to.flush());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut lines = BufReader::new(from).lines().map_while(Result::ok);
        let _ = tx.send(lines.find_map(|l| answer(&l)));
        // Nobody can end who is not read to the end.
        lines.for_each(drop);
    });
    let said = rx.recv_timeout(time).ok().flatten().flatten();
    // With nothing more to read it goes.
    drop(to);
    let end = end.min(Instant::now() + Duration::from_secs(5));
    while matches!(child.try_wait(), Ok(None)) {
        if Instant::now() >= end {
            family(child.id(), &proc::tree()).into_iter().for_each(proc::kill);
            let _ = child.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    said
}
/// A process and all that it has started, the youngest first.
fn family(pid: u32, all: &[(u32, u32, String)]) -> Vec<u32> {
    let mut v = vec![pid];
    let mut i = 0;
    while let Some(parent) = v.get(i).copied() {
        v.extend(all.iter().filter(|p| p.1 == parent && p.0 != parent).map(|p| p.0).filter(|p| !v.contains(p)).collect::<Vec<_>>());
        i += 1;
    }
    v.reverse();
    v
}

impl App {
    /// Somebody is going to look at them, or `again`: still does. Then they are brought up to date, and not once it is closed.
    pub(crate) fn ask_limits(&mut self, again: bool) {
        if again && self.shown.panel.as_ref().is_none_or(|p| p.what != What::Widget(Island::Agents)) {
            return;
        }
        self.look_in_hermes();
        self.later(Tick::Limits, LOOK);
        if !self.may_ask() || !self.st.cfg.alerts.limits || !self.st.limits.begin(util::now(), again) {
            return;
        }
        for who in Who::ALL {
            let link = self.link.clone();
            util::thread("limits", move || {
                let Some(exe) = knows(who) else { return link.send(Msg::Limits(who, News::Away)) };
                link.send(Msg::Limits(who, News::Here));
                let said = ask(&exe, who.args(), &who.question(), Duration::from_secs(GIVE_UP as u64 - 20), move |l| read(who, l));
                link.send(Msg::Limits(who, News::Told(said)));
            });
        }
        self.dirty |= topic::AGENTS;
    }
    /// A test asks nobody, unless that is what it is about.
    fn may_ask(&self) -> bool {
        !self.run.hands_off || std::env::var_os("SMOOTH_LIMITS").is_some()
    }
    /// A small file, so it is read each time somebody is going to look.
    pub(crate) fn look_in_hermes(&self) {
        if self.may_ask() {
            let link = self.link.clone();
            util::thread("limits", move || link.send(Msg::HermesLimits(from_hermes(&hermes_data()))));
        }
    }
    pub(crate) fn hermes_limits(&mut self, now: Option<(i64, Vec<Account>)>) {
        if self.st.limits.hermes != now {
            self.st.limits.hermes = now;
            self.dirty |= topic::AGENTS | topic::VIEW;
        }
    }
    pub(crate) fn limits_news(&mut self, who: Who, news: News) {
        self.st.limits.hear(who, news, util::now());
        self.dirty |= topic::AGENTS;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_said_before_stays_until_there_is_better() {
        let (row, mut k) = (Row { of: "Max".into(), ..Default::default() }, Known::default());
        assert!(k.begin(1000, false) && !k.begin(1001, false));
        k.hear(Who::ClaudeCode, News::Here, 1001);
        k.hear(Who::ClaudeCode, News::Told(Some(vec![row.clone()])), 1002);
        k.hear(Who::Codex, News::Away, 1002);
        assert!(!k.begin(1003, false), "one of them has not answered yet");
        k.hear(Who::Antigravity, News::Here, 1003);
        k.hear(Who::Antigravity, News::Told(None), 1004);
        assert_eq!(k.of.iter().map(|s| (s.here, s.stage, s.rows.len())).collect::<Vec<_>>(), [(true, Stage::Idle, 1), (false, Stage::Idle, 0), (true, Stage::Failed, 0)]);
        // One that failed is asked again the next time, and the others with it.
        assert!(k.begin(1010, false));
        k.hear(Who::ClaudeCode, News::Told(None), 1011);
        assert_eq!((k.of[0].stage, &k.of[0].rows), (Stage::Failed, &vec![row]));
        k.hear(Who::ClaudeCode, News::Away, 1012);
        assert_eq!(k.of[0], Seen::default(), "it was uninstalled");
        k.hear(Who::Codex, News::Away, 1012);
        k.hear(Who::Antigravity, News::Told(Some(vec![])), 1012);
        assert!(!k.begin(1013, false), "all is well");
    }
    #[test]
    fn what_hermes_keeps_for_others() {
        let dir = std::env::temp_dir().join(format!("smooth-shared-{}", std::process::id()));
        assert_eq!(from_hermes(&dir), None);
        let put = |plugin: &str, text: String| {
            std::fs::create_dir_all(dir.join(plugin)).unwrap();
            std::fs::write(dir.join(plugin).join(SHARED), text).unwrap();
        };
        let file = |at: i64, name: &str, resets: i64| format!(r#"{{"format":"usage-limits","version":1,"at":{at},"accounts":[{{"provider":"openai-codex","name":"{name}","windows":[{{"minutes":10080,"used":5,"resets":{resets}}}]}}]}}"#);
        put("a", file(100, "Old", 9000));
        put("b", file(200, "New", 9000));
        put("c", "not for us".into());
        put("d", " ".repeat(70_000) + &file(300, "Huge", 9000));
        std::fs::create_dir_all(dir.join("e")).unwrap();
        let mut k = Known { hermes: from_hermes(&dir), ..Default::default() };
        let names = |k: &Known, now| k.in_hermes(now).map(|a| a.name.clone()).collect::<Vec<_>>();
        assert!(k.hermes_tells() && names(&k, 250) == ["New"] && names(&k, 50_000).is_empty());
        // The one that is signed in at Codex is there already.
        k.of[1].rows = from_hermes(&dir).unwrap().1.into_iter().map(|a| a.row).collect();
        assert!(names(&k, 250).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn the_newer_numbers_count() {
        let file = |at: i64, used: u32, resets: i64| format!(r#"{{"format":"usage-limits","version":1,"at":{at},"accounts":[{{"provider":"anthropic","name":"Claude Code","windows":[{{"minutes":300,"used":{used},"resets":{resets}}}]}}]}}"#);
        let own = Row { of: "Max".into(), short: Some(smooth_core::limits::Window { minutes: 300, used: 40.0, resets: 9000 }), ..Default::default() };
        let mut k = Known::default();
        k.hear(Who::ClaudeCode, News::Here, 1000);
        k.hear(Who::ClaudeCode, News::Told(Some(vec![own])), 1000);
        let mut with = |text: String, now| {
            k.hermes_wrote(&text);
            (k.rows(0, now).iter().map(|r| (r.of.clone(), r.short.unwrap().used)).collect::<Vec<_>>(), k.in_hermes(now).count(), k.old_in_hermes(now))
        };
        let max = |used: f32| vec![("Max".to_string(), used)];
        assert_eq!(with(file(1100, 44, 9010), 1100), (max(44.0), 0, None), "Hermes has asked since");
        assert_eq!(with(file(900, 38, 9010), 1100), (max(40.0), 0, None), "it has not");
        assert_eq!(with(file(1100, 44, 15000), 1100), (max(40.0), 1, None), "another account");
        assert_eq!(with(file(1100, 44, 9010), 1900), (max(44.0), 0, Some(1100)), "nobody has written for a while");
        assert_eq!(with(file(1100, 44, 9010), 9000), (max(40.0), 0, None), "too long ago to be told");
    }
    #[test]
    fn whom_it_has_started() {
        let p = |pid: u32, by: u32| (pid, by, String::new());
        let all = [p(0, 0), p(10, 1), p(11, 10), p(12, 11), p(13, 10), p(20, 1)];
        assert_eq!(family(10, &all), [12, 13, 11, 10]);
        assert_eq!(family(20, &all), [20]);
    }
    #[test]
    fn asked_and_answered_or_ended() {
        let cmd = std::path::PathBuf::from(std::env::var_os("ComSpec").unwrap());
        let yes = |l: &str| (l.trim() == "yes").then(|| Some(vec![]));
        let long = Duration::from_secs(20);
        assert_eq!(ask(&cmd, &["/d", "/c", "echo no& echo yes& echo more"], "", long, yes), Some(vec![]));
        // It hears the question.
        assert_eq!(ask(&cmd, &["/d", "/q", "/k", "prompt $S"], "echo yes\r\n", long, yes), Some(vec![]));
        assert_eq!(ask(&cmd, &["/d", "/c", "echo no"], "", long, yes), None);
        let start = Instant::now();
        assert_eq!(ask(&cmd, &["/d", "/c", "ping -n 30 127.0.0.77 >nul"], "", Duration::from_secs(1), yes), None);
        assert!(start.elapsed() < Duration::from_secs(8));
        let left = proc::pids("ping.exe").into_iter().filter_map(proc::cmdline).filter(|c| c.contains("127.0.0.77")).count();
        assert_eq!(left, 0, "what it had started is ended as well");
        assert_eq!(ask(Path::new(r"C:\nothing\here.exe"), &[], "", long, yes), None);
    }
    /// The real ones, signed in as they are. It uses nothing of the plans.
    #[test]
    #[ignore = "asks Claude Code, Codex and Antigravity"]
    fn what_they_say_here() {
        for who in Who::ALL {
            let Some(exe) = knows(who) else {
                println!("{}: not here", who.name());
                continue;
            };
            let start = Instant::now();
            let said = ask(&exe, who.args(), &who.question(), Duration::from_secs(40), move |l| read(who, l));
            println!("{}, {:.1} s: {said:?}", who.name(), start.elapsed().as_secs_f32());
            assert!(said.is_some(), "{}", who.name());
        }
    }
}
