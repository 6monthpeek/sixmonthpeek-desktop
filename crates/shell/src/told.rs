//! What agents say about themselves: Hermes Agent through a plugin, others through a program they start (`--agent`). It joins
//! what T3 Code has written down, so that the pill, the messages and the icon treat all of them alike.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use smooth_core::agents::{Agent, Phase};
use smooth_core::told::{self as words, Roster, Source, Word};
use smooth_platform::apps::App as Installed;
use smooth_platform::{told as wire, util, wins};
use std::io::Read;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use winrust_common::proc;

/// Hermes Agent needs a moment for its own message.
const AGAIN: Duration = Duration::from_secs(5);

/// `--agent <who> [what it says]`; without the last, it is read from the input.
pub const FLAG: &str = "--agent";

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Started by an agent. It never waits long for this, and nothing that goes wrong here is a matter of the agent.
pub fn say(args: &[String]) {
    let Some(source) = args.first().and_then(|a| Source::find(a)) else { return };
    let said = args[1..].iter().find(|a| a.trim_start().starts_with('{')).cloned().or_else(input);
    if let Some(mut w) = said.and_then(|s| words::translate(source, &s)) {
        if w.pid == 0 {
            // It may be ended without a word: somebody closes the terminal.
            let all = proc::tree();
            w.pid = words::speaker(std::process::id(), &all);
            (w.window, w.at) = (window(&w, &all), wire::born());
        }
        wire::send(crate::win::HOST, &w.write(), Duration::from_millis(300));
    }
}
/// The window it is seen in. Codex has one process that works for all of its windows, and was started by the first of them.
fn window(w: &Word, all: &[(u32, u32, String)]) -> i64 {
    if w.source != Source::Codex || wire::console(w.pid) != 0 {
        return wire::window(w.pid, all) as i64;
    }
    let any: Vec<_> = all.iter().filter(|p| p.2.eq_ignore_ascii_case("codex.exe")).map(|p| wire::window(p.0, all) as i64).collect();
    // Only what somebody has typed sets it to work.
    words::which(&any, (w.phase == Some(Phase::Working)).then(|| wins::foreground() as i64))
}
/// What is written to this process. Somebody may have forgotten to end it, or to begin.
fn input() -> Option<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut all = vec![];
        let _ = std::io::stdin().take(8 << 20).read_to_end(&mut all);
        let _ = tx.send(all);
    });
    String::from_utf8(rx.recv_timeout(Duration::from_secs(2)).ok()?).ok()
}

/// All that is known of agents.
#[derive(Default)]
pub struct Known {
    roster: Roster,
    /// The threads of T3 Code. `None`: it is not here, or nobody asked.
    pub t3: Option<Vec<Agent>>,
    watched: Vec<u32>,
    /// The app whose agent the pill has told about last.
    pub said: Option<(String, Instant)>,
}
impl Known {
    /// The window this one runs in, as long as there is one.
    pub fn window(&self, id: &str) -> Option<isize> {
        Some(self.roster.window(id) as isize).filter(|h| *h != 0)
    }
    /// Where a click on this one leads, if its app can be told.
    pub fn link(&self, id: &str) -> Option<String> {
        self.roster.link(id)
    }
    /// This app sends messages of its own about its agents, and what they say has been said.
    pub fn just_told(&self, app: &str) -> bool {
        !app.is_empty() && self.said.as_ref().is_some_and(|(a, at)| a == app && at.elapsed() < AGAIN)
    }
    /// T3 Code has been asked again. It does not say since when a thread is as it is.
    pub fn threads(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.t3, now);
        if let Some(now) = &mut self.t3 {
            smooth_core::agents::since(was.as_deref(), now, self::now());
        }
    }
    /// Those that are over are of no interest any more.
    fn clear(&mut self) {
        self.roster.clear();
        self.t3.iter_mut().flatten().filter(|a| a.phase.over()).for_each(|a| a.since = 0);
    }
    fn all(&self) -> Option<Vec<Agent>> {
        let told = self.roster.agents();
        if self.t3.is_none() && told.is_empty() {
            return None;
        }
        Some(self.t3.iter().flatten().cloned().chain(told).collect())
    }
}

/// Who an agent belongs to: the name, and its app if there is one with a window of its own.
pub fn home<'a>(id: &str, apps: &'a [Installed]) -> (&'static str, Option<&'a Installed>) {
    let app = |name: &str| apps.iter().find(|a| a.name.starts_with(name));
    match source(id) {
        None => ("T3 Code", app("T3 Code")),
        Some(Source::Hermes) => (Source::Hermes.name(), app(Source::Hermes.name()).or_else(|| app("Hermes"))),
        Some(s) => (s.name(), None),
    }
}
/// `None`: T3 Code, whose threads go by a number.
pub fn source(id: &str) -> Option<Source> {
    id.split_once(':').and_then(|(s, _)| Source::find(s))
}

impl App {
    /// Something has been said, by anybody who knows how.
    pub(crate) fn heard(&mut self, said: &str) {
        let Some(w) = Word::read(said) else { return };
        let (pid, window) = (w.pid, w.window as isize);
        if !self.st.known.roster.hear(w, now()) {
            return;
        }
        if window == self.st.active {
            self.st.known.roster.seen(window as i64, now());
        }
        if pid != 0 && !self.st.known.watched.contains(&pid) {
            self.st.known.watched.push(pid);
            let link = self.link.clone();
            util::thread("agent", move || {
                wire::ended(pid);
                link.send(Msg::AgentsLeft(pid));
            });
        }
        self.tell_agents();
    }
    /// This window has come to the front.
    pub(crate) fn agents_seen(&mut self, window: isize) {
        if self.st.known.roster.seen(window as i64, now()) {
            self.tell_agents();
        }
    }
    pub(crate) fn agents_clear(&mut self) {
        self.st.known.clear();
        self.tell_agents();
    }
    /// Somebody has disconnected this one, or connected it again.
    pub(crate) fn agents_muted(&mut self, source: Source, mute: bool) {
        if self.st.known.roster.mute(source, mute) {
            self.tell_agents();
        }
    }
    /// Windows have come or gone.
    pub(crate) fn agents_closed(&mut self) {
        if self.st.known.roster.closed(|w| wins::exists(w as isize)) {
            self.tell_agents();
        }
    }
    pub(crate) fn agents_left(&mut self, pid: u32) {
        self.st.known.watched.retain(|p| *p != pid);
        if self.st.known.roster.ended(pid) {
            self.tell_agents();
        }
    }
    /// Show what is known by now, and come back when some of it is too old.
    pub(crate) fn tell_agents(&mut self) {
        let t = now();
        // How large it is, and nothing of what is in it.
        let size = |file: &str| std::fs::metadata(file).ok().map(|m| m.len());
        if let (_, Some(next)) = self.st.known.roster.tidy(t, size) {
            self.later(Tick::Told, (next - t).max(1) as u64 * 1000);
        }
        if self.st.cfg.alerts.agents == smooth_core::config::Agents::Off {
            return;
        }
        let all = self.st.known.all();
        if all != self.st.agents {
            if self.st.known.t3.is_none() {
                // Nobody was there a moment ago. The first of them may ask for something at once.
                self.st.agents.get_or_insert_default();
            }
            self.agents(all);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::agents::Phase;

    #[test]
    fn whose_agent_it_is() {
        let app = |name: &str| Installed { id: name.to_lowercase(), name: name.into(), ..Default::default() };
        let apps = [app("Notes"), app("T3 Code (Alpha)"), app("Hermes Mail"), app("Hermes Agent")];
        let of = |id: &str| home(id, &apps);
        assert_eq!((of("0b1c-22").0, of("0b1c-22").1.map(|a| a.id.as_str())), ("T3 Code", Some("t3 code (alpha)")));
        assert_eq!((of("hermes:20261231_1").0, of("hermes:20261231_1").1.map(|a| a.id.as_str())), ("Hermes Agent", Some("hermes agent")));
        assert_eq!((of("claude-code:x").0, of("claude-code:x").1.is_none()), ("Claude Code", true));
        assert!(home("hermes:x", &[]).1.is_none());
    }
    #[test]
    fn the_same_is_not_said_twice() {
        let mut k = Known::default();
        assert!(!k.just_told("hermes agent") && !k.just_told(""));
        k.said = Some(("hermes agent".into(), Instant::now()));
        assert!(k.just_told("hermes agent") && !k.just_told("mail"));
        // Later it is something else: a task in the background has ended, or there is a letter.
        k.said = Some(("hermes agent".into(), Instant::now() - AGAIN));
        assert!(!k.just_told("hermes agent"));
        // One in a terminal has no app, and neither has many a message.
        k.said = Some((String::new(), Instant::now()));
        assert!(!k.just_told(""));
    }
    #[test]
    fn both_kinds_in_one_list() {
        let mut k = Known::default();
        assert_eq!(k.all(), None);
        k.roster.hear(Word { session: "s".into(), phase: Some(Phase::Working), ..Word::new(Source::Hermes) }, 0);
        assert_eq!(k.all().unwrap().len(), 1);
        k.t3 = Some(vec![Agent { id: "t".into(), title: "A thread".into(), phase: Phase::Done, ..Default::default() }]);
        assert_eq!(k.all().unwrap().iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["t", "hermes:s"]);
    }
}
