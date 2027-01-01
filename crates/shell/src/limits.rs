//! Asks Claude Code, Codex and Antigravity how much of their plans is used. Only when somebody opens the panel of the agents, and
//! not again for some minutes: nothing of this runs while nobody looks. What they say is kept in memory and nowhere else.
use crate::app::App;
use crate::connect::knows;
use crate::jobs::Msg;
use crate::views::topic;
use smooth_core::limits::{read, Answer, Asking, Row, Who, GIVE_UP};
use smooth_platform::util;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use winrust_common::proc;

/// What is known of one of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub here: bool,
    pub stage: Stage,
    pub rows: Vec<Row>,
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
}
pub enum News {
    /// It is on this computer, and has been asked.
    Here,
    Away,
    /// `None` also if it did not answer at all.
    Told(Answer),
}
impl Known {
    fn begin(&mut self, now: i64) -> bool {
        let wanted = self.asking.wanted(now);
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
            News::Told(Some(rows)) => (s.rows, s.stage) = (rows, Stage::Idle),
            // What it has said before is still better than nothing.
            News::Told(None) => s.stage = Stage::Failed,
        }
        if self.of.iter().all(|s| s.stage != Stage::Asked) {
            self.asking.done(now, self.of.iter().all(|s| s.stage == Stage::Idle));
        }
    }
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
    /// Somebody is going to look at them.
    pub(crate) fn ask_limits(&mut self) {
        // A test asks nobody, unless that is what it is about.
        let may = !self.run.hands_off || std::env::var_os("SMOOTH_LIMITS").is_some();
        if !may || !self.st.cfg.alerts.limits || !self.st.limits.begin(util::now()) {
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
        assert!(k.begin(1000) && !k.begin(1001));
        k.hear(Who::ClaudeCode, News::Here, 1001);
        k.hear(Who::ClaudeCode, News::Told(Some(vec![row.clone()])), 1002);
        k.hear(Who::Codex, News::Away, 1002);
        assert!(!k.begin(1003), "one of them has not answered yet");
        k.hear(Who::Antigravity, News::Here, 1003);
        k.hear(Who::Antigravity, News::Told(None), 1004);
        assert_eq!(k.of.iter().map(|s| (s.here, s.stage, s.rows.len())).collect::<Vec<_>>(), [(true, Stage::Idle, 1), (false, Stage::Idle, 0), (true, Stage::Failed, 0)]);
        // One that failed is asked again the next time, and the others with it.
        assert!(k.begin(1010));
        k.hear(Who::ClaudeCode, News::Told(None), 1011);
        assert_eq!((k.of[0].stage, &k.of[0].rows), (Stage::Failed, &vec![row]));
        k.hear(Who::ClaudeCode, News::Away, 1012);
        assert_eq!(k.of[0], Seen::default(), "it was uninstalled");
        k.hear(Who::Codex, News::Away, 1012);
        k.hear(Who::Antigravity, News::Told(Some(vec![])), 1012);
        assert!(!k.begin(1013), "all is well");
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
