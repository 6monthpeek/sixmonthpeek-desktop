//! What the agents of T3 Code are doing, worked out from its own records.
use crate::config::Agents;
use serde_json::Value;

/// One thread the way T3 Code keeps it. What does not apply is empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub project: String,
    /// The thread that started this one to do a part of its work.
    pub parent: String,
    /// The last run that has begun, and how it is going.
    pub run: String,
    pub status: String,
    /// Another message is waiting for its turn.
    pub queued: bool,
    /// What kind of answer it asks for.
    pub request: String,
    /// Work that goes on after the run, as JSON.
    pub background: String,
}

/// So long one that is over is still worth a line, in seconds.
pub const KEPT: i64 = 12 * 3600;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// Stopped by the user, or never started.
    #[default]
    Idle,
    Working,
    /// It has asked something.
    Question,
    /// It wants to do something it may not do by itself.
    Approval,
    Done,
    Failed,
}
impl Phase {
    /// Nothing happens until the user does something.
    pub fn waits(self) -> bool {
        matches!(self, Phase::Question | Phase::Approval)
    }
    /// Nothing more comes of it until it is asked again.
    pub fn over(self) -> bool {
        matches!(self, Phase::Done | Phase::Failed | Phase::Idle)
    }
    pub fn wanted(self, by: Agents) -> bool {
        match by {
            Agents::Off => false,
            Agents::Needed => self.waits() || self == Phase::Failed,
            Agents::All => self.waits() || matches!(self, Phase::Failed | Phase::Done),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Agent {
    pub id: String,
    pub title: String,
    pub project: String,
    pub run: String,
    pub phase: Phase,
    /// When that began, in seconds since 1970. 0: nobody has seen it begin.
    pub since: i64,
    /// So many others do a part of its work.
    pub helpers: u32,
    pub model: String,
    /// Where it runs, in its own words: a terminal, a messenger.
    pub place: String,
    /// Why it failed, in one word, and when that is over.
    pub error: String,
    pub resets: i64,
}

/// The same rules T3 Code itself goes by.
fn phase(r: &Row) -> Phase {
    match r.request.as_str() {
        "user_input" => return Phase::Question,
        "" | "auth_refresh" => {}
        _ => return Phase::Approval,
    }
    let tasks = serde_json::from_str::<Value>(&r.background).ok();
    let tasks = tasks.as_ref().and_then(Value::as_array).map_or(&[][..], |a| a);
    let is = |t: &Value, k: &str| t[k].as_bool() == Some(true);
    if tasks.iter().any(|t| is(t, "needsUserAction")) {
        return Phase::Question;
    }
    // A command left running does not keep a thread from being done, a helper does.
    let more = r.queued || tasks.iter().any(|t| is(t, "awaited") || matches!(t["kind"].as_str(), Some("subagent" | "background_task")));
    match r.status.as_str() {
        "preparing" | "starting" | "running" | "waiting" => Phase::Working,
        "completed" if more => Phase::Working,
        "completed" => Phase::Done,
        "failed" => Phase::Failed,
        _ => Phase::Idle,
    }
}

/// The threads the user has started. When a helper of one of them waits, the thread does.
pub fn agents(rows: &[Row]) -> Vec<Agent> {
    let mut out: Vec<Agent> =
        rows.iter().filter(|r| r.parent.is_empty()).map(|r| Agent { id: r.id.clone(), title: r.title.trim().into(), project: r.project.clone(), run: r.run.clone(), phase: phase(r), ..Default::default() }).collect();
    for r in rows.iter().filter(|r| !r.parent.is_empty()) {
        let asks = phase(r);
        if !asks.waits() {
            continue;
        }
        let mut top = r;
        // Helpers can have helpers. Not more often than there are rows, whatever is written there.
        for _ in 0..rows.len() {
            match rows.iter().find(|p| p.id == top.parent) {
                Some(p) => top = p,
                None => break,
            }
        }
        if let Some(a) = out.iter_mut().find(|a| a.id == top.id && a.phase == Phase::Working) {
            a.phase = asks;
        }
    }
    out
}

/// Since when each of them is as it is: whoever was so at the last look still is. Nobody knows it of any at the first look, nor
/// of those that are new here and over already.
pub fn since(was: Option<&[Agent]>, now: &mut [Agent], t: i64) {
    for a in now {
        a.since = match was.map(|w| w.iter().find(|b| b.id == a.id)) {
            Some(Some(b)) if (b.phase, &b.run) == (a.phase, &a.run) => b.since,
            Some(Some(_)) => t,
            Some(None) if !a.phase.over() => t,
            _ => 0,
        };
    }
}
/// Those worth a line, by how much they matter: who has waited longest comes first, and of those that are over the last one.
pub fn listed(all: &[Agent], now: i64) -> Vec<&Agent> {
    let rank = |p: Phase| match p {
        Phase::Question | Phase::Approval => 0,
        Phase::Failed => 1,
        Phase::Working => 2,
        Phase::Done => 3,
        Phase::Idle => 4,
    };
    // Some keep all they have ever done, and nobody knows since when.
    let mut v: Vec<_> = all.iter().filter(|a| !a.phase.over() || now - a.since < KEPT).collect();
    v.sort_by_key(|a| (rank(a.phase), if a.phase.over() { -a.since } else { a.since }));
    v
}
/// How many wait, and how many are at work.
pub fn count(all: &[Agent]) -> (usize, usize) {
    let of = |f: fn(Phase) -> bool| all.iter().filter(|a| f(a.phase)).count();
    (of(Phase::waits), of(|p| p == Phase::Working))
}

/// What the user may want to hear about since the last look. A thread seen for the first time is no news:
/// it has only been renamed or opened again.
pub fn news<'a>(was: &[Agent], now: &'a [Agent]) -> Vec<&'a Agent> {
    now.iter()
        .filter(|a| {
            let before = was.iter().find(|b| b.id == a.id);
            match a.phase {
                Phase::Idle | Phase::Working => false,
                Phase::Question | Phase::Approval => before.is_none_or(|b| b.phase != a.phase),
                Phase::Done | Phase::Failed => before.is_some_and(|b| b.run != a.run || b.phase == Phase::Working || b.phase.waits()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: &str, status: &str) -> Row {
        Row { id: id.into(), title: format!("{id} "), run: "1".into(), status: status.into(), ..Default::default() }
    }
    fn one(r: Row) -> Phase {
        agents(&[r])[0].phase
    }
    fn at(id: &str, phase: Phase, since: i64) -> Agent {
        Agent { id: id.into(), run: "1".into(), phase, since, ..Default::default() }
    }
    #[test]
    fn since_when_it_is_so() {
        use Phase::*;
        let mut now = [at("a", Working, 0), at("b", Done, 0)];
        since(None, &mut now, 100);
        assert_eq!(now.each_ref().map(|a| a.since), [0, 0], "the first look tells nothing");
        since(Some(&[]), &mut now, 100);
        assert_eq!(now.each_ref().map(|a| a.since), [100, 0], "new and at work: it has just begun; new and over: opened again");
        let was = now.clone();
        since(Some(&was), &mut now, 160);
        assert_eq!(now.each_ref().map(|a| a.since), [100, 0], "as before");
        now[0].phase = Approval;
        now[1].run = "2".into();
        since(Some(&was), &mut now, 200);
        assert_eq!(now.each_ref().map(|a| a.since), [200, 200], "another state, and another run that is over already");
    }
    #[test]
    fn who_matters_most_comes_first() {
        use Phase::*;
        let t = 1_800_000_000;
        let all = [
            at("resting", Idle, t - 5),
            at("done-first", Done, t - 900),
            at("works-short", Working, t - 10),
            at("waits-short", Question, t - 20),
            at("done-last", Done, t - 30),
            at("works-long", Working, t - 500),
            at("failed", Failed, t - 40),
            at("waits-long", Approval, t - 300),
            at("long-ago", Done, t - KEPT),
            at("old-thread", Done, 0),
            at("never-begun", Idle, 0),
            at("who-knows-since-when", Working, 0),
        ];
        let ids: Vec<_> = listed(&all, t).iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["waits-long", "waits-short", "failed", "who-knows-since-when", "works-long", "works-short", "done-last", "done-first", "resting"]);
        assert_eq!((count(&all), count(&[])), ((2, 3), (0, 0)));
    }
    #[test]
    fn each_state_has_its_meaning() {
        for (s, p) in [("running", Phase::Working), ("waiting", Phase::Working), ("completed", Phase::Done), ("failed", Phase::Failed), ("interrupted", Phase::Idle), ("", Phase::Idle)] {
            assert_eq!(one(row("a", s)), p, "{s}");
        }
        assert_eq!(one(Row { request: "user_input".into(), ..row("a", "running") }), Phase::Question);
        assert_eq!(one(Row { request: "command".into(), ..row("a", "running") }), Phase::Approval);
        assert_eq!(one(Row { request: "auth_refresh".into(), ..row("a", "running") }), Phase::Working);
    }
    #[test]
    fn it_is_not_done_while_something_goes_on() {
        let with = |b: &str| one(Row { background: b.into(), ..row("a", "completed") });
        assert_eq!(one(Row { queued: true, ..row("a", "completed") }), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"subagent"}]"#), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"command","awaited":true}]"#), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"command","needsUserAction":true}]"#), Phase::Question);
        for quiet in [r#"[{"taskId":"x","kind":"command"}]"#, "[]", "null", "", "{", r#"{"kind":"subagent"}"#] {
            assert_eq!(with(quiet), Phase::Done, "{quiet}");
        }
    }
    #[test]
    fn a_helper_speaks_through_its_thread() {
        let asks = Row { parent: "b".into(), request: "command".into(), ..row("c", "running") };
        let v = agents(&[row("a", "running"), Row { parent: "a".into(), ..row("b", "running") }, asks.clone()]);
        assert_eq!((v.len(), v[0].phase, v[0].title.as_str()), (1, Phase::Approval, "a"));
        // One that goes in circles.
        assert!(agents(&[Row { parent: "c".into(), ..row("b", "running") }, asks]).is_empty());
    }
    #[test]
    fn only_changes_are_news() {
        let v = |s: &str, run: &str| agents(&[Row { run: run.into(), ..row("a", s) }]);
        let phases = |was: &[Agent], now: &[Agent]| news(was, now).iter().map(|a| a.phase).collect::<Vec<_>>();
        assert_eq!(phases(&v("running", "1"), &v("completed", "1")), [Phase::Done]);
        assert_eq!(phases(&v("completed", "1"), &v("completed", "2")), [Phase::Done], "it was over before the next look");
        assert_eq!(phases(&v("completed", "1"), &v("completed", "1")), []);
        assert_eq!(phases(&[], &v("completed", "1")), []);
        assert_eq!(phases(&v("running", "1"), &v("interrupted", "1")), []);
        let asks = agents(&[Row { request: "user_input".into(), ..row("a", "running") }]);
        assert_eq!(phases(&v("running", "1"), &asks), [Phase::Question]);
        assert_eq!(phases(&asks, &asks), []);
        assert!(!Phase::Done.wanted(Agents::Needed) && Phase::Done.wanted(Agents::All) && !Phase::Question.wanted(Agents::Off));
    }
}
