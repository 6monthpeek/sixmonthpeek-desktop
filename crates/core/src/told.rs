//! What agents say about themselves: which session, and whether it works, waits for somebody or is done. What it is about is
//! not asked, and not kept should one say so all the same. `shell/told.rs` hears it.
use crate::agents::{Agent, Phase};
use crate::search::encode;
use serde_json::{json, Value};

/// No message has a reason to be longer.
pub const LARGEST: usize = 4096;
/// One that nobody can watch and that says nothing for so many seconds has been ended without a word.
const SILENCE: i64 = 3 * 3600;
/// One that is done is of interest for the day.
const KEPT: i64 = crate::agents::KEPT;
const MOST: usize = 64;
/// How often to look whether one that is at work and says nothing still writes. No command may take longer in Claude Code than
/// 10 minutes, and that is less than two looks.
const LOOK: i64 = 6 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Hermes,
    ClaudeCode,
    Codex,
}
impl Source {
    pub const ALL: [Source; 3] = [Source::Hermes, Source::ClaudeCode, Source::Codex];

    pub fn id(self) -> &'static str {
        match self {
            Source::Hermes => "hermes",
            Source::ClaudeCode => "claude-code",
            Source::Codex => "codex",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Source::Hermes => "Hermes Agent",
            Source::ClaudeCode => "Claude Code",
            Source::Codex => "Codex",
        }
    }
    pub fn find(id: &str) -> Option<Source> {
        Source::ALL.into_iter().find(|s| s.id() == id)
    }
    /// Does it say when it has what it was waiting for? The others go on in silence, for as long as a command takes.
    fn tells_answers(self) -> bool {
        self == Source::Hermes
    }
}

/// One message about one session. What was not said is empty.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub source: Source,
    pub session: String,
    /// `None`: the session is over, and to be forgotten.
    pub phase: Option<Phase>,
    pub turn: String,
    pub model: String,
    /// Where it runs: a terminal, the desktop app, a messenger.
    pub platform: String,
    /// Hermes Agent has homes for several purposes, each with sessions of its own.
    pub profile: String,
    /// So many others do a part of its work.
    pub helpers: u32,
    /// Why it failed, in one word such as `rate_limit`, and when that is over (seconds since 1970).
    pub error: String,
    pub resets: i64,
    /// Since when it is like that (seconds since 1970). 0: nobody has said.
    pub since: i64,
    /// The process it runs in, to notice when that ends.
    pub pid: u32,
    /// The window it is seen in, if that is known.
    pub window: i64,
    /// When it was said, on any clock that goes on. 0: they come one after the other.
    pub at: i64,
    /// The file it writes down in what happens. Never opened: that it grows says that somebody is at work.
    pub file: String,
    /// Nothing but a sign of life, from a helper.
    pub sign: bool,
}
const STATES: [(&str, Phase); 6] =
    [("idle", Phase::Idle), ("working", Phase::Working), ("question", Phase::Question), ("approval", Phase::Approval), ("done", Phase::Done), ("failed", Phase::Failed)];
const OVER: &str = "over";

/// A name or a number of theirs, to be shown or compared.
fn text(v: &Value, most: usize) -> String {
    v.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(most).collect::<String>().trim().into()
}
/// A file on this computer. A share that does not answer would hold up the bar.
fn path(v: &Value) -> String {
    let s = v.as_str().unwrap_or("");
    let here = matches!(s.as_bytes(), [drive, b':', b'\\' | b'/', _, ..] if drive.is_ascii_alphabetic());
    if here && s.len() <= 1000 && !s.chars().any(char::is_control) { s.into() } else { String::new() }
}
/// One word. A sentence may have something in it that is nobody's business.
fn reason(v: &Value) -> String {
    let s = v.as_str().unwrap_or("");
    let word = s.len() <= 40 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if word { s.into() } else { String::new() }
}

impl Word {
    pub fn new(source: Source) -> Word {
        Word { source, session: String::new(), phase: None, turn: String::new(), model: String::new(), platform: String::new(), profile: String::new(), helpers: 0, error: String::new(), resets: 0, since: 0, pid: 0, window: 0, at: 0, file: String::new(), sign: false }
    }
    pub fn read(json: &str) -> Option<Word> {
        let v: Value = Some(json).filter(|j| j.len() <= LARGEST).and_then(|j| serde_json::from_str(j).ok()).filter(|v: &Value| v["v"] == 1)?;
        let number = |k: &str| v[k].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
        let phase = match v["state"].as_str()? {
            OVER => None,
            s => Some(STATES.iter().find(|n| n.0 == s)?.1),
        };
        let w = Word {
            source: Source::find(v["source"].as_str()?)?,
            session: text(&v["session"], 200),
            phase,
            turn: text(&v["turn"], 200),
            model: text(&v["model"], 80),
            platform: text(&v["platform"], 40),
            profile: text(&v["profile"], 64),
            helpers: number("helpers"),
            error: reason(&v["error"]),
            resets: v["resets"].as_i64().unwrap_or(0),
            since: v["since"].as_i64().unwrap_or(0),
            pid: number("pid"),
            window: v["window"].as_i64().unwrap_or(0),
            at: v["at"].as_i64().unwrap_or(0),
            file: path(&v["file"]),
            sign: v["sign"] == true,
        };
        (!w.session.is_empty()).then_some(w)
    }
    pub fn write(&self) -> String {
        let state = self.phase.map_or(OVER, |p| STATES.iter().find(|n| n.1 == p).map_or(OVER, |n| n.0));
        json!({
            "v": 1, "source": self.source.id(), "session": self.session, "state": state, "turn": self.turn, "model": self.model,
            "platform": self.platform, "profile": self.profile, "helpers": self.helpers, "error": self.error, "resets": self.resets, "since": self.since, "pid": self.pid, "window": self.window, "at": self.at, "file": self.file, "sign": self.sign,
        })
        .to_string()
    }
}

/// What an agent hands to a program it starts, in its own words. Most of that is about the work, and is left where it is.
pub fn translate(source: Source, said: &str) -> Option<Word> {
    if source == Source::Hermes {
        // It has a plugin of ours, which speaks as we do.
        return Word::read(said).filter(|w| w.source == source);
    }
    let v: Value = serde_json::from_str(said).ok()?;
    let mut w = Word { session: text(&v["session_id"], 200), turn: text(&v["turn_id"], 200), model: text(&v["model"], 80), file: path(&v["transcript_path"]), ..Word::new(source) };
    w.phase = match v["hook_event_name"].as_str()? {
        // A helper may go on when the turn is over, and nobody says when that ends.
        "PostToolUse" | "PostToolUseFailure" if !v["agent_id"].is_null() => {
            w.sign = true;
            Some(Phase::Working)
        }
        // After a tool it goes on, also when it had to ask before.
        "UserPromptSubmit" | "PostToolUse" | "PostToolUseFailure" => Some(Phase::Working),
        "PermissionRequest" => Some(if v["tool_name"] == "AskUserQuestion" { Phase::Question } else { Phase::Approval }),
        "Notification" => Some(match v["notification_type"].as_str()? {
            "permission_prompt" => Phase::Approval,
            "elicitation_dialog" | "elicitation_url_dialog" | "agent_needs_input" => Phase::Question,
            _ => return None,
        }),
        "Stop" => Some(Phase::Done),
        "StopFailure" => {
            w.error = reason(&v["error"]);
            Some(Phase::Failed)
        }
        "Interrupt" => Some(Phase::Idle),
        "SessionEnd" => None,
        _ => return None,
    };
    (!w.session.is_empty()).then_some(w)
}

/// The process of the agent that has started this one, from all there are: `(pid, who has started it, name)`. Or 0. There may be
/// a shell in between, and that ends when this one does.
pub fn speaker(me: u32, all: &[(u32, u32, String)]) -> u32 {
    let mut at = me;
    // Numbers are given again, so this could go round in circles.
    for _ in 0..16 {
        let parent = all.iter().find(|p| p.0 == at).map_or(0, |p| p.1);
        let Some((pid, _, name)) = all.iter().find(|p| p.0 == parent && p.0 != at) else { return 0 };
        if !["cmd.exe", "bash.exe", "sh.exe", "powershell.exe", "pwsh.exe"].iter().any(|s| name.eq_ignore_ascii_case(s)) {
            return *pid;
        }
        at = *pid;
    }
    0
}

/// Which of the windows it can be in it is. `typed`: the one in front, if somebody has just typed into it.
pub fn which(windows: &[i64], typed: Option<i64>) -> i64 {
    let mut all: Vec<_> = windows.iter().copied().filter(|w| *w != 0).collect();
    all.sort_unstable();
    all.dedup();
    match all[..] {
        [one] => one,
        _ => typed.filter(|t| all.contains(t)).unwrap_or(0),
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    word: Word,
    /// Since when it is in that state.
    since: i64,
    heard: i64,
    /// When its file was looked at last, and how large it was. `None`: something was said since.
    looked: Option<(i64, u64)>,
}
impl Entry {
    fn over(&self) -> bool {
        self.word.phase.is_some_and(Phase::over)
    }
    /// As with T3 Code: it is not done while a helper goes on.
    fn phase(&self) -> Phase {
        match self.word.phase {
            Some(Phase::Done) if self.word.helpers > 0 => Phase::Working,
            p => p.unwrap_or_default(),
        }
    }
    /// When to look at its file. `None`: it has none, or is not at work.
    fn look(&self) -> Option<i64> {
        let watched = self.word.phase == Some(Phase::Working) && !self.word.file.is_empty();
        watched.then(|| self.looked.map_or(self.heard, |l| l.0) + LOOK)
    }
    /// When it is to be forgotten or looked at, if nothing more is heard. Not while its process is there and it waits.
    fn until(&self) -> Option<i64> {
        if self.over() { Some(self.heard + KEPT) } else { self.look().or((self.word.pid == 0).then_some(self.heard + SILENCE)) }
    }
}

/// All sessions, with the last that was heard of each. Times are seconds, from any beginning.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roster(Vec<Entry>, Muted);
/// Whom somebody has disconnected. What of it runs already has not noticed, and goes on telling.
type Muted = Vec<Source>;
impl Roster {
    /// `true`: something is not as it was.
    pub fn hear(&mut self, mut w: Word, now: i64) -> bool {
        if self.1.contains(&w.source) {
            return false;
        }
        let at = self.0.iter().position(|e| (e.word.source, &e.word.session) == (w.source, &w.session));
        if w.sign {
            if let Some(i) = at {
                (self.0[i].heard, self.0[i].looked) = (now, None);
            }
            return false;
        }
        let Some(e) = at.map(|i| &mut self.0[i]) else {
            if w.phase.is_none() {
                return false;
            }
            if self.0.len() == MOST {
                let oldest = (0..MOST).min_by_key(|i| self.0[*i].heard).unwrap_or(0);
                self.0.remove(oldest);
            }
            // It may have been like that before this program was started.
            let since = if (1..=now).contains(&w.since) { w.since } else { now };
            self.0.push(Entry { word: w, since, heard: now, looked: None });
            return true;
        };
        // Messages can overtake each other. Without a time, a turn that is over does not begin again.
        let late = if w.at != 0 { w.at < e.word.at } else { w.phase == Some(Phase::Working) && !w.turn.is_empty() && w.turn == e.word.turn && e.over() };
        if late {
            return false;
        }
        if w.phase.is_none() {
            self.0.retain(|e| (e.word.source, &e.word.session) != (w.source, &w.session));
            return true;
        }
        (e.heard, e.looked) = (now, None);
        if w.window == 0 {
            w.window = e.word.window;
        }
        if w.file.is_empty() {
            w.file.clone_from(&e.word.file);
        }
        let changed = Word { at: w.at, ..e.word.clone() } != w;
        let was = (e.phase(), std::mem::replace(&mut e.word, w).turn);
        if was != (e.phase(), e.word.turn.clone()) {
            e.since = now;
        }
        changed
    }
    /// A process has ended, and whatever ran in it.
    pub fn ended(&mut self, pid: u32) -> bool {
        let before = self.0.len();
        self.0.retain(|e| pid == 0 || e.word.pid != pid);
        self.0.len() != before
    }
    /// Forget what is old, and see whether who says nothing is still at work: `size` is that of a file. Whether something is not
    /// as it was, and when to come back.
    pub fn tidy(&mut self, now: i64, size: impl Fn(&str) -> Option<u64>) -> (bool, Option<i64>) {
        let mut any = false;
        for e in self.0.iter_mut().filter(|e| e.look().is_some_and(|t| t <= now)) {
            match size(&e.word.file) {
                // Not every one of them tells that somebody has stopped it, or that it has come to a limit.
                Some(s) if e.looked.is_some_and(|l| l.1 == s) => (e.word.phase, e.since, any) = (Some(Phase::Idle), now, true),
                Some(s) => e.looked = Some((now, s)),
                None => e.word.file.clear(),
            }
        }
        let before = self.0.len();
        self.0.retain(|e| e.until().is_none_or(|t| t > now));
        (any || self.0.len() != before, self.0.iter().filter_map(Entry::until).min())
    }
    /// Somebody is looking at this window, and so at what the agents in it ask. It is not to be said any longer that they wait.
    pub fn seen(&mut self, window: i64, now: i64) -> bool {
        let mut any = false;
        for e in self.0.iter_mut().filter(|e| window != 0 && e.word.window == window && !e.word.source.tells_answers()) {
            if e.word.phase.is_some_and(Phase::waits) {
                (e.word.phase, e.since, any) = (Some(Phase::Working), now, true);
            }
        }
        any
    }
    /// Somebody wants to see no more of those that are over. Whether there were any.
    pub fn clear(&mut self) -> bool {
        let before = self.0.len();
        self.0.retain(|e| !e.phase().over());
        self.0.len() != before
    }
    /// Somebody has disconnected this one, or connected it again. Whether some of it was there.
    pub fn mute(&mut self, source: Source, mute: bool) -> bool {
        self.1.retain(|s| *s != source);
        if !mute {
            return false;
        }
        self.1.push(source);
        let before = self.0.len();
        self.0.retain(|e| e.word.source != source);
        self.0.len() != before
    }
    /// Windows that are gone take their agents with them.
    pub fn closed(&mut self, there: impl Fn(i64) -> bool) -> bool {
        let before = self.0.len();
        self.0.retain(|e| e.word.window == 0 || there(e.word.window));
        self.0.len() != before
    }
    /// The window of this one, or 0.
    pub fn window(&self, id: &str) -> i64 {
        let of = |w: &Word| id.strip_prefix(w.source.id()).and_then(|r| r.strip_prefix(':')) == Some(w.session.as_str());
        self.0.iter().find(|e| of(&e.word)).map_or(0, |e| e.word.window)
    }
    /// Where a click on this one leads, if its app can be told.
    pub fn link(&self, id: &str) -> Option<String> {
        let session = id.strip_prefix(Source::Hermes.id())?.strip_prefix(':')?;
        let profile = self.0.iter().map(|e| &e.word).find(|w| w.source == Source::Hermes && w.session == session).map(|w| encode(&w.profile)).filter(|p| !p.is_empty());
        Some(format!("hermes://open/{}{}", encode(session), profile.map_or(String::new(), |p| format!("?profile={p}"))))
    }
    pub fn agents(&self) -> Vec<Agent> {
        let agent = |e: &Entry| {
            let w = &e.word;
            Agent {
                id: format!("{}:{}", w.source.id(), w.session),
                title: w.source.name().into(),
                project: if w.profile == "default" { String::new() } else { w.profile.clone() },
                run: w.turn.clone(),
                phase: e.phase(),
                since: e.since,
                helpers: w.helpers,
                model: w.model.clone(),
                place: w.platform.clone(),
                error: w.error.clone(),
                resets: w.resets,
            }
        };
        self.0.iter().map(agent).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(session: &str, phase: Phase) -> Word {
        Word { session: session.into(), phase: Some(phase), ..Word::new(Source::Hermes) }
    }
    fn phases(r: &Roster) -> Vec<(String, Phase)> {
        r.agents().into_iter().map(|a| (a.id, a.phase)).collect()
    }
    fn of(id: &str, phase: Phase) -> (String, Phase) {
        (format!("hermes:{id}"), phase)
    }

    #[test]
    fn what_is_written_is_read() {
        let w = Word { turn: "t1".into(), model: "gpt".into(), platform: "cli".into(), profile: "work".into(), window: 0x1_0002_0003, at: 134_000_000_000_000_001, helpers: 2, error: "rate_limit".into(), resets: 1_798_800_000, pid: 42, ..word("s", Phase::Failed) };
        assert_eq!(Word::read(&w.write()), Some(w));
        let over = Word { phase: None, ..word("s", Phase::Idle) };
        assert_eq!(Word::read(&over.write()), Some(over));
        for p in [Phase::Idle, Phase::Working, Phase::Question, Phase::Approval, Phase::Done, Phase::Failed] {
            assert_eq!(Word::read(&word("s", p).write()).unwrap().phase, Some(p));
        }
    }
    #[test]
    fn a_bar_that_comes_later_knows_since_when() {
        let told = |since: i64, phase| Word { since, turn: "t".into(), ..word("s", phase) };
        assert_eq!(Word::read(&told(700, Phase::Working).write()), Some(told(700, Phase::Working)));
        let since = |r: &Roster| r.agents()[0].since;
        let mut r = Roster::default();
        r.hear(told(700, Phase::Working), 1000);
        assert_eq!(since(&r), 700);
        // From then on it has been there, and its own clock counts.
        r.hear(told(1004, Phase::Approval), 1005);
        assert_eq!(since(&r), 1005);
        r.hear(told(1004, Phase::Approval), 1300);
        assert_eq!(since(&r), 1005, "said again, and nothing has changed");
        // Who does not say it, or has a clock that goes wrong, is counted from now on.
        for wrong in [0, -5, 1001] {
            let mut r = Roster::default();
            r.hear(told(wrong, Phase::Working), 1000);
            assert_eq!(since(&r), 1000, "{wrong}");
        }
    }
    #[test]
    fn nothing_else_is_kept_and_nothing_is_too_long() {
        let w = Word::read(r#"{"v":1,"source":"hermes","session":"s","state":"working","prompt":"SECRET","model":"a\nb\u0007c","error":"Your key sk-SECRET is wrong","helpers":-3,"pid":"x","resets":"soon"}"#).unwrap();
        assert!(!w.write().contains("SECRET"), "{}", w.write());
        assert_eq!((w.model.as_str(), w.helpers, w.pid, w.resets), ("abc", 0, 0, 0));
        // One word is a reason, a sentence is not.
        assert_eq!(w.error, "");
        let long = format!(r#"{{"v":1,"source":"hermes","session":"s","state":"done","model":"{}"}}"#, "ü".repeat(500));
        assert_eq!(Word::read(&long).unwrap().model.chars().count(), 80);
        assert_eq!(Word::read(&format!(r#"{{"v":1,"source":"hermes","session":"s","state":"done","x":"{}"}}"#, "x".repeat(LARGEST))), None);
        for bad in ["", "[]", "{}", r#"{"v":2,"source":"hermes","session":"s","state":"done"}"#, r#"{"v":1,"source":"someone","session":"s","state":"done"}"#, r#"{"v":1,"source":"hermes","session":" ","state":"done"}"#, r#"{"v":1,"source":"hermes","session":"s","state":"dancing"}"#, r#"{"v":1,"source":"hermes","session":"s"}"#] {
            assert_eq!(Word::read(bad), None, "{bad}");
        }
    }
    #[test]
    fn claude_code_as_its_hooks_say_it() {
        let of = |name: &str, more: &str| translate(Source::ClaudeCode, &format!(r#"{{"session_id":"abc","transcript_path":"C:\\x.jsonl","cwd":"C:\\secret","hook_event_name":"{name}"{more}}}"#));
        let phase = |name: &str, more: &str| of(name, more).map(|w| w.phase);
        assert_eq!(phase("UserPromptSubmit", r#","prompt":"SECRET""#), Some(Some(Phase::Working)));
        assert_eq!(phase("PostToolUse", r#","tool_name":"Bash","tool_input":{"command":"SECRET"}"#), Some(Some(Phase::Working)));
        assert_eq!(phase("PermissionRequest", ""), Some(Some(Phase::Approval)));
        for (kind, p) in [("permission_prompt", Some(Phase::Approval)), ("elicitation_dialog", Some(Phase::Question)), ("elicitation_url_dialog", Some(Phase::Question)), ("agent_needs_input", Some(Phase::Question))] {
            assert_eq!(phase("Notification", &format!(r#","notification_type":"{kind}","message":"SECRET""#)), Some(p), "{kind}");
        }
        // A question goes the same way as a permission.
        assert_eq!(phase("PermissionRequest", r#","tool_name":"AskUserQuestion","tool_input":{"questions":["SECRET"]}"#), Some(Some(Phase::Question)));
        // What a helper does may go on when the turn is over, and nobody would say when that ends. What it asks for counts.
        for (name, sign) in [("PostToolUse", true), ("PostToolUseFailure", true), ("PermissionRequest", false)] {
            let w = of(name, r#","agent_id":"h1""#).unwrap();
            assert_eq!((w.sign, w.phase), (sign, Some(if sign { Phase::Working } else { Phase::Approval })), "{name}");
        }
        // Said a minute after it was done, which is known.
        for kind in ["idle_prompt", "auth_success", "something_new"] {
            assert_eq!(phase("Notification", &format!(r#","notification_type":"{kind}""#)), None, "{kind}");
        }
        assert_eq!((phase("Stop", ""), phase("Interrupt", ""), phase("SessionEnd", "")), (Some(Some(Phase::Done)), Some(Some(Phase::Idle)), Some(None)));
        let w = of("StopFailure", r#","error":"rate_limit","error_details":"SECRET","last_assistant_message":"SECRET""#).unwrap();
        assert_eq!((w.source, w.session.as_str(), w.phase, w.error.as_str()), (Source::ClaudeCode, "abc", Some(Phase::Failed), "rate_limit"));
        for name in ["UserPromptSubmit", "PostToolUse", "StopFailure"] {
            assert!(!of(name, r#","prompt":"SECRET","message":"SECRET""#).unwrap().write().to_lowercase().contains("secret"));
        }
        assert_eq!((phase("PreCompact", ""), translate(Source::ClaudeCode, "x"), translate(Source::ClaudeCode, r#"{"hook_event_name":"Stop"}"#)), (None, None, None));
    }
    #[test]
    fn codex_as_its_hooks_say_it() {
        let of = |name: &str| translate(Source::Codex, &format!(r#"{{"session_id":"th","turn_id":"12","cwd":"C:\\secret","model":"gpt","hook_event_name":"{name}","prompt":"SECRET","tool_input":{{"command":"SECRET"}},"last_assistant_message":"SECRET"}}"#));
        for (name, p) in [("UserPromptSubmit", Some(Phase::Working)), ("PermissionRequest", Some(Phase::Approval)), ("PostToolUse", Some(Phase::Working)), ("Stop", Some(Phase::Done)), ("Interrupt", Some(Phase::Idle)), ("SessionEnd", None)] {
            let w = of(name).unwrap();
            assert_eq!((w.source, w.session.as_str(), w.turn.as_str(), w.model.as_str(), w.phase), (Source::Codex, "th", "12", "gpt", p), "{name}");
            assert!(!w.write().to_lowercase().contains("secret"));
        }
        assert_eq!(of("PreCompact"), None);
        // Hermes speaks our own language.
        assert_eq!(translate(Source::Hermes, &word("s", Phase::Done).write()), Some(word("s", Phase::Done)));
        assert_eq!(translate(Source::Codex, &word("s", Phase::Done).write()), None, "nobody speaks for somebody else");
    }
    #[test]
    fn who_is_speaking() {
        let all = [(1, 0, "explorer.exe"), (2, 1, "WindowsTerminal.exe"), (3, 2, "bash.exe"), (4, 3, "claude.exe"), (5, 4, "BASH.EXE"), (6, 5, "sh.exe"), (7, 6, "ours.exe"), (8, 4, "ours.exe"), (9, 77, "ours.exe"), (10, 10, "ours.exe"), (11, 12, "cmd.exe"), (12, 11, "cmd.exe")].map(|(a, b, c)| (a, b, c.to_string()));
        assert_eq!((speaker(8, &all), speaker(7, &all)), (4, 4), "with a shell in between, or without");
        assert_eq!((speaker(3, &all), speaker(9, &all), speaker(10, &all), speaker(11, &all), speaker(99, &all)), (2, 0, 0, 0, 0));
    }
    #[test]
    fn several_sessions_at_once() {
        let mut r = Roster::default();
        assert!(r.hear(word("a", Phase::Working), 0) && r.hear(word("b", Phase::Working), 1) && r.hear(word("c", Phase::Working), 2));
        assert!(!r.hear(word("a", Phase::Working), 3), "nothing new");
        assert!(r.hear(word("b", Phase::Approval), 4) && r.hear(word("c", Phase::Done), 5));
        assert_eq!(phases(&r), [of("a", Phase::Working), of("b", Phase::Approval), of("c", Phase::Done)]);
        // The same id elsewhere is another session.
        assert!(r.hear(Word { session: "a".into(), phase: Some(Phase::Done), ..Word::new(Source::Codex) }, 6));
        assert_eq!(phases(&r).len(), 4);
        let over = |s: &str| Word { phase: None, ..word(s, Phase::Idle) };
        assert!(r.hear(over("a"), 7) && !r.hear(over("a"), 8) && !r.hear(over("never"), 8));
        assert_eq!(r.agents()[0].id, "hermes:b");
    }
    #[test]
    fn a_click_leads_to_the_session() {
        let mut r = Roster::default();
        r.hear(Word { profile: "my work".into(), ..word("20261231_1 a/b?c", Phase::Working) }, 0);
        r.hear(word("plain", Phase::Working), 0);
        assert_eq!(r.link("hermes:20261231_1 a/b?c").unwrap(), "hermes://open/20261231_1%20a%2Fb%3Fc?profile=my%20work");
        assert_eq!(r.link("hermes:plain").unwrap(), "hermes://open/plain");
        // Its message can still be there when it is over, and what was said can still be read.
        assert_eq!(r.link("hermes:gone").unwrap(), "hermes://open/gone");
        assert_eq!((r.link("claude-code:x"), r.link("0b1c")), (None, None));
        // Of several profiles it is good to know which. Most people have one.
        r.hear(Word { profile: "default".into(), ..word("plain", Phase::Done) }, 1);
        assert_eq!(r.agents().iter().map(|a| a.project.as_str()).collect::<Vec<_>>(), ["my work", ""]);
    }
    #[test]
    fn a_word_that_comes_late_changes_nothing() {
        let turn = |t: &str, p| Word { turn: t.into(), ..word("a", p) };
        for end in [Phase::Done, Phase::Failed, Phase::Idle] {
            let mut r = Roster::default();
            r.hear(turn("1", Phase::Working), 0);
            r.hear(turn("1", end), 1);
            assert!(!r.hear(turn("1", Phase::Working), 1));
            assert_eq!(phases(&r), [of("a", end)]);
            assert!(r.hear(turn("2", Phase::Working), 2), "the next turn is another matter");
        }
        // An answer lets the same turn go on.
        let mut r = Roster::default();
        r.hear(turn("1", Phase::Question), 0);
        assert!(r.hear(turn("1", Phase::Working), 1));
    }
    #[test]
    fn messages_that_overtake_each_other() {
        // Each hook is a process of its own, and of two that are started at once the second may be here first.
        let at = |at, p| Word { at, turn: "1".into(), source: Source::Codex, ..word("a", p) };
        let mut r = Roster::default();
        assert!(r.hear(at(10, Phase::Working), 0) && r.hear(at(30, Phase::Done), 1));
        assert!(!r.hear(at(20, Phase::Working), 1) && !r.hear(Word { phase: None, ..at(5, Phase::Idle) }, 1));
        assert_eq!(r.agents()[0].phase, Phase::Done);
        // Somebody has sent it back to work in the same turn, and that is no message that comes late.
        assert!(r.hear(at(40, Phase::Working), 2) && !r.hear(at(50, Phase::Working), 3));
        assert!(!r.hear(at(45, Phase::Done), 3), "older than one that changed nothing");
    }
    #[test]
    fn stopped_without_a_word() {
        // The file grows as long as somebody works. Nobody has to open it to see that.
        let claude = |p| Word { source: Source::ClaudeCode, pid: 7, file: r"C:\x.jsonl".into(), ..word("a", p) };
        let mut r = Roster::default();
        r.hear(claude(Phase::Working), 0);
        assert_eq!(r.tidy(LOOK - 1, |_| panic!("too early")), (false, Some(LOOK)));
        assert_eq!(r.tidy(LOOK, |f| (f == r"C:\x.jsonl").then_some(100)), (false, Some(2 * LOOK)));
        assert_eq!(r.tidy(2 * LOOK, |_| Some(150)), (false, Some(3 * LOOK)), "it goes on");
        assert_eq!(r.agents()[0].phase, Phase::Working);
        assert_eq!(r.tidy(3 * LOOK, |_| Some(150)), (true, Some(KEPT)));
        assert_eq!(r.agents()[0].phase, Phase::Idle);
        assert!(r.hear(claude(Phase::Working), 3 * LOOK + 5), "it was only a very long command");
        // A helper of it has a file of its own.
        r.tidy(4 * LOOK + 5, |_| Some(150));
        assert!(!r.hear(Word { sign: true, ..claude(Phase::Working) }, 5 * LOOK));
        assert_eq!(r.tidy(5 * LOOK + 5, |_| Some(150)), (false, Some(6 * LOOK)));
        assert_eq!(r.agents()[0].phase, Phase::Working);
        // Who waits may wait for days, and in another system there is no such file.
        r.hear(claude(Phase::Approval), 6 * LOOK);
        assert_eq!(r.tidy(90 * LOOK, |_| panic!("nobody writes anything")), (false, None));
        r.hear(claude(Phase::Working), 91 * LOOK);
        assert_eq!(r.tidy(92 * LOOK, |_| None), (false, None));
        // A helper alone is no work of somebody we do not know, or who is done.
        let mut r = Roster::default();
        assert!(!r.hear(Word { sign: true, ..claude(Phase::Working) }, 0) && r.agents().is_empty());
        r.hear(claude(Phase::Done), 0);
        assert!(!r.hear(Word { sign: true, ..claude(Phase::Working) }, 1) && r.agents()[0].phase == Phase::Done);
    }
    #[test]
    fn only_a_file_on_this_computer() {
        let of = |path: &str| translate(Source::Codex, &serde_json::json!({ "session_id": "a", "hook_event_name": "Stop", "transcript_path": path }).to_string()).unwrap().file;
        assert_eq!((of(r"C:\a b\x.jsonl"), of("d:/x.jsonl")), (r"C:\a b\x.jsonl".to_string(), "d:/x.jsonl".to_string()));
        // A share that does not answer would hold up the bar.
        for no in ["", "/home/me/x.jsonl", r"\\wsl$\x\y.jsonl", r"C:x.jsonl", "C:\\x\n.jsonl", &format!(r"C:\{}", "x".repeat(1200))] {
            assert_eq!(of(no), "", "{no}");
        }
    }
    #[test]
    fn who_looks_at_it_knows() {
        let mut r = Roster::default();
        let claude = |s: &str, window, p| Word { window, source: Source::ClaudeCode, ..word(s, p) };
        r.hear(claude("a", 5, Phase::Approval), 0);
        r.hear(claude("b", 6, Phase::Question), 0);
        r.hear(claude("c", 5, Phase::Done), 0);
        r.hear(Word { window: 5, ..word("d", Phase::Approval) }, 0);
        assert!(!r.seen(0, 9) && !r.seen(7, 9) && r.seen(5, 9) && !r.seen(5, 9));
        // Nobody says that a permission was given, and the command may take an hour. Hermes does say so.
        assert_eq!(r.agents().iter().map(|a| a.phase).collect::<Vec<_>>(), [Phase::Working, Phase::Question, Phase::Done, Phase::Approval]);
        assert!(r.hear(claude("a", 5, Phase::Approval), 1), "it asks again");
        assert_eq!((r.window("claude-code:a"), r.window("claude-code:b"), r.window("claude-code:x"), r.window("0b1c")), (5, 6, 0, 0));
    }
    #[test]
    fn which_window_it_is() {
        assert_eq!((which(&[], None), which(&[0, 0], Some(0)), which(&[5, 0, 5], None)), (0, 0, 5));
        // Somebody has just typed into one of several.
        assert_eq!((which(&[5, 6], None), which(&[5, 6], Some(6)), which(&[5, 6], Some(9)), which(&[5], Some(9))), (0, 6, 0, 5));
        let mut r = Roster::default();
        let codex = |window, p| Word { window, source: Source::Codex, ..word("a", p) };
        r.hear(codex(6, Phase::Working), 0);
        r.hear(codex(0, Phase::Approval), 1);
        assert_eq!(r.window("codex:a"), 6, "known from before");
        r.hear(codex(7, Phase::Working), 2);
        assert_eq!(r.window("codex:a"), 7, "it goes on somewhere else");
    }
    #[test]
    fn who_is_disconnected_is_not_heard() {
        let mut r = Roster::default();
        let claude = |s: &str| Word { source: Source::ClaudeCode, ..word(s, Phase::Working) };
        r.hear(word("a", Phase::Working), 0);
        r.hear(claude("b"), 0);
        // What runs already does not know that it is thrown out, and goes on telling.
        assert!(r.mute(Source::Hermes, true) && !r.mute(Source::Hermes, true));
        assert!(!r.hear(word("a", Phase::Done), 1) && !r.hear(word("c", Phase::Working), 1) && r.hear(claude("d"), 1));
        assert_eq!(r.agents().iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["claude-code:b", "claude-code:d"]);
        assert!(!r.mute(Source::Hermes, false) && r.hear(word("a", Phase::Working), 2), "connected again");
    }
    #[test]
    fn a_window_that_is_closed() {
        let mut r = Roster::default();
        for (s, window) in [("a", 5), ("b", 6), ("c", 0)] {
            r.hear(Word { window, source: Source::Codex, ..word(s, Phase::Approval) }, 0);
        }
        assert!(!r.closed(|_| true) && r.closed(|w| w == 6));
        assert_eq!(r.agents().iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["codex:b", "codex:c"]);
    }
    #[test]
    fn not_done_while_a_helper_works() {
        let mut r = Roster::default();
        r.hear(Word { helpers: 1, ..word("a", Phase::Done) }, 0);
        assert_eq!(phases(&r), [of("a", Phase::Working)]);
        r.hear(word("a", Phase::Done), 1);
        assert_eq!(phases(&r), [of("a", Phase::Done)]);
        r.hear(Word { helpers: 1, ..word("a", Phase::Failed) }, 2);
        assert_eq!(phases(&r), [of("a", Phase::Failed)]);
    }
    #[test]
    fn who_is_gone_is_forgotten() {
        let mut r = Roster::default();
        for (s, pid) in [("a", 7), ("b", 7), ("c", 8)] {
            r.hear(Word { pid, ..word(s, Phase::Working) }, 0);
        }
        assert!(r.ended(7) && !r.ended(7) && !r.ended(0));
        assert_eq!(phases(&r), [of("c", Phase::Working)]);
    }
    #[test]
    fn since_when_and_what_else_is_known() {
        let mut r = Roster::default();
        let say = |phase: Phase, turn: &str, helpers: u32| Word { session: "s".into(), phase: Some(phase), turn: turn.into(), helpers, ..Word::new(Source::Hermes) };
        let since = |r: &Roster| r.agents()[0].since;
        r.hear(Word { model: "m".into(), platform: "telegram".into(), profile: "work".into(), ..say(Phase::Working, "1", 0) }, 100);
        let a = &r.agents()[0];
        assert_eq!((a.model.as_str(), a.place.as_str(), a.project.as_str(), a.helpers, a.since), ("m", "telegram", "work", 0, 100));
        r.hear(say(Phase::Working, "1", 2), 150);
        assert_eq!((since(&r), r.agents()[0].helpers), (100, 2), "a helper more, and still the same work");
        r.hear(say(Phase::Approval, "1", 2), 200);
        assert_eq!(since(&r), 200);
        r.hear(say(Phase::Working, "1", 2), 250);
        r.hear(say(Phase::Done, "1", 1), 300);
        assert_eq!((since(&r), r.agents()[0].phase), (250, Phase::Working), "one of its helpers goes on");
        assert!(!r.clear(), "and so it is not over");
        r.hear(say(Phase::Done, "1", 0), 350);
        assert_eq!((since(&r), r.agents()[0].phase), (350, Phase::Done));
        r.hear(say(Phase::Working, "2", 0), 400);
        r.hear(say(Phase::Working, "3", 0), 450);
        assert_eq!(since(&r), 450, "another turn");
        r.hear(Word { error: "rate_limit".into(), resets: 9000, ..say(Phase::Failed, "3", 0) }, 500);
        let a = &r.agents()[0];
        assert_eq!((a.error.as_str(), a.resets, a.since), ("rate_limit", 9000, 500));
        // Somebody has seen what one asks, and another one is silent for too long.
        let mut c = Roster::default();
        c.hear(Word { source: Source::Codex, window: 5, file: "f".into(), ..say(Phase::Question, "1", 0) }, 600);
        assert!(c.seen(5, 640) && since(&c) == 640);
        assert!(!c.tidy(640 + LOOK, |_| Some(9)).0 && c.tidy(640 + 2 * LOOK, |_| Some(9)).0);
        assert_eq!((since(&c), c.agents()[0].phase), (640 + 2 * LOOK, Phase::Idle));
        // Whoever is at work stays.
        r.hear(Word { session: "other".into(), ..say(Phase::Working, "1", 0) }, 500);
        assert!(r.clear() && !r.clear());
        assert_eq!(r.agents().iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["hermes:other"]);
    }
    #[test]
    fn silence_is_not_kept_for_ever() {
        let mut r = Roster::default();
        assert_eq!(r.tidy(0, |_| None), (false, None), "nobody is there, so there is nothing to wait for");
        r.hear(word("silent", Phase::Working), 0);
        r.hear(Word { pid: 7, ..word("watched", Phase::Working) }, 0);
        r.hear(word("done", Phase::Done), 0);
        assert_eq!(r.tidy(SILENCE - 1, |_| None), (false, Some(SILENCE)));
        // One whose process is watched may work for days.
        assert_eq!(r.tidy(SILENCE, |_| None), (true, Some(KEPT)));
        assert_eq!(phases(&r), [of("watched", Phase::Working), of("done", Phase::Done)]);
        assert_eq!(r.tidy(KEPT, |_| None), (true, None));
        assert_eq!(phases(&r), [of("watched", Phase::Working)]);
        // Never more than a list can show, and the one that was silent longest goes first.
        for i in 0..200 {
            r.hear(word(&i.to_string(), Phase::Working), 10 + i);
        }
        assert_eq!(r.agents().len(), MOST);
        assert!(phases(&r).contains(&of("199", Phase::Working)) && !phases(&r).contains(&of("0", Phase::Working)));
    }
}
