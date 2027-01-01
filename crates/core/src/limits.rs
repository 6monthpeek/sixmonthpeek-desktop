//! How much of a plan is used, from what the programs of the agents say themselves. No key is read for it and no session: they
//! are asked, answer without a model, and nothing of it is written down. `shell/limits.rs` asks.
use crate::date::Date;
use crate::i18n::capital;
use serde_json::{json, Value};

/// An answer is good for so many seconds.
pub const FRESH: i64 = 5 * 60;
/// Nobody takes longer than that.
pub const GIVE_UP: i64 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    ClaudeCode,
    Codex,
    Antigravity,
}
impl Who {
    pub const ALL: [Who; 3] = [Who::ClaudeCode, Who::Codex, Who::Antigravity];

    pub fn name(self) -> &'static str {
        match self {
            Who::ClaudeCode => "Claude Code",
            Who::Codex => "Codex",
            Who::Antigravity => "Antigravity",
        }
    }
    /// What its program is started with.
    pub fn args(self) -> &'static [&'static str] {
        match self {
            // Without settings, plugins and servers, and without a session that stays.
            Who::ClaudeCode => &["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--strict-mcp-config", "--no-session-persistence", "--setting-sources", ""],
            Who::Codex => &["app-server"],
            Who::Antigravity => &["usage", "--json"],
        }
    }
    /// What is said to it then, a line each.
    pub fn question(self) -> String {
        let lines = match self {
            // The question is the one Hull asks, see `licenses/hull`.
            Who::ClaudeCode => vec![json!({"type": "control_request", "request_id": "limits", "request": {"subtype": "get_usage", "skip_behaviors": true}})],
            Who::Codex => vec![
                json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "sixmonthpeek-desktop", "title": crate::APP, "version": env!("CARGO_PKG_VERSION")}}}),
                json!({"method": "initialized"}),
                json!({"id": ASKED, "method": "account/rateLimits/read"}),
            ],
            Who::Antigravity => vec![],
        };
        lines.iter().map(|l| format!("{l}\n")).collect()
    }
}
const ASKED: i64 = 2;
const WEEK: i64 = 7 * 24 * 60;

/// A limit: for how long it counts, and how much of it is gone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub minutes: i64,
    /// Of a hundred.
    pub used: f32,
    /// When it starts over, in seconds since 1970. 0: nobody knows.
    pub resets: i64,
}
impl Window {
    fn new(minutes: i64, used: f64, resets: i64) -> Window {
        // Codex says 299 for five hours. A time before 1970 stands for none.
        Window { minutes: (minutes + 30) / 60 * 60, used: used.clamp(0.0, 100.0) as f32, resets: resets.max(0) }
    }
    /// What is left of it by now: one that has started over since is unused.
    pub fn at(self, now: i64) -> Window {
        if self.resets != 0 && self.resets <= now { Window { used: 0.0, resets: 0, ..self } } else { self }
    }
    /// What is left of a hundred, as it is shown.
    pub fn left(&self) -> f32 {
        (100.0 - self.used).round()
    }
    /// The same steps as in the panel of Hermes Agent, where many look at the same numbers.
    pub fn level(&self) -> Level {
        match self.left() {
            ..=20.0 => Level::Full,
            ..=45.0 => Level::Near,
            _ => Level::Fine,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Fine,
    Near,
    Full,
}

/// What counts together: the plan, or one of its models that is counted on its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// The name of the plan, or of what is counted.
    pub of: String,
    /// The one for some hours, and the one for some days.
    pub short: Option<Window>,
    pub long: Option<Window>,
    /// A still longer one beside that, such as a month beside a week.
    pub longest: Option<Window>,
    /// Not the plan as a whole.
    pub extra: bool,
}
impl Row {
    fn new(of: &str, extra: bool, windows: impl IntoIterator<Item = Window>) -> Row {
        let mut row = Row { of: of.into(), extra, ..Default::default() };
        let windows: Vec<_> = windows.into_iter().collect();
        let long = windows.iter().map(|w| w.minutes).filter(|m| *m >= 48 * 60).min();
        for w in windows {
            let place = match w.minutes {
                ..2880 => &mut row.short,
                m if Some(m) == long => &mut row.long,
                _ => &mut row.longest,
            };
            // Of two for about as long, the one that ends the work first.
            if place.is_none_or(|p| p.used < w.used) {
                *place = Some(w);
            }
        }
        row
    }
    pub fn windows(&self) -> impl Iterator<Item = Window> {
        [self.short, self.long, self.longest].into_iter().flatten()
    }
    fn says(&self) -> bool {
        self.windows().next().is_some()
    }
    fn is_used(&self) -> bool {
        self.windows().any(|w| w.used > 0.0)
    }
}

/// When to ask again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asking {
    since: i64,
    told: i64,
    /// When the last of them was through, whatever came of it.
    ended: i64,
}
impl Asking {
    pub fn wanted(&self, now: i64) -> bool {
        // Somebody may have set the clock back.
        let within = |at: i64, secs: i64| at != 0 && (at..at + secs).contains(&now);
        !within(self.since, GIVE_UP) && !within(self.told, FRESH)
    }
    /// The same while the panel stays open: one that failed is left alone for as long as the others.
    pub fn again(&self, now: i64) -> bool {
        self.wanted(now) && !(self.ended..self.ended + FRESH).contains(&now)
    }
    pub fn begin(&mut self, now: i64) {
        self.since = now;
    }
    pub fn done(&mut self, now: i64, ok: bool) {
        (self.since, self.told, self.ended) = (0, if ok { now } else { 0 }, now);
    }
}

/// `2027-01-06T10:30:00.5+05:30`, in seconds since 1970. 0: it is no time.
fn moment(v: &Value) -> i64 {
    let read = |s: &str| {
        let (day, rest) = (Date::parse(s.get(..10)?)?, s.get(11..)?);
        let two = |s: &str, i: usize| s.get(i..i + 2)?.parse::<i64>().ok();
        let off = match rest.find(['+', '-']) {
            Some(i) => (two(rest, i + 1)? * 60 + two(rest, i + 4)?) * if rest[i..].starts_with('-') { -60 } else { 60 },
            None => 0,
        };
        Some(day.at(two(rest, 0)? * 60 + two(rest, 3)?) + two(rest, 6)? - off)
    };
    v.as_str().and_then(read).unwrap_or(0)
}

/// The limits of one of them. No rows: there are none, such as for somebody who pays by use or has not signed in. `None`: it could
/// not find out.
pub type Answer = Option<Vec<Row>>;

/// What one of them has said: a line of it, or all of it where it only says one thing. `None`: that is not the answer.
pub fn read(who: Who, said: &str) -> Option<Answer> {
    let v: Value = serde_json::from_str(said.trim()).ok().filter(Value::is_object)?;
    let trouble = match who {
        Who::ClaudeCode => v["response"]["response"]["rate_limits_available"] == true && v["response"]["response"]["rate_limits"].is_null(),
        // This number is for a question that makes no sense, as without an account.
        Who::Codex => v["id"] == ASKED && v["error"]["code"].as_i64().is_some_and(|c| c != -32600),
        Who::Antigravity => v["status"] != "SUCCESS",
    };
    if trouble {
        return Some(None);
    }
    let rows = match who {
        Who::ClaudeCode => claude_code(v.get("response").filter(|_| v["type"] == "control_response")?),
        Who::Codex if v["id"] == ASKED => codex(&v["result"]),
        Who::Codex => return None,
        Who::Antigravity => antigravity(&v),
    };
    Some(Some(rows.into_iter().filter(Row::says).collect()))
}
fn claude_code(v: &Value) -> Vec<Row> {
    let (v, limits) = (&v["response"], &v["response"]["rate_limits"]);
    // The whole number beside it is rounded up: 44.2 is a 45 there.
    let one = |v: &Value, used: &str, minutes: i64| Some(Window::new(minutes, v[format!("{used}_precise")].as_f64().or(v[used].as_f64())?, moment(&v["resets_at"])));
    let plan = capital(v["subscription_type"].as_str().unwrap_or(""));
    let all = [one(&limits["five_hour"], "utilization", 5 * 60), one(&limits["seven_day"], "utilization", WEEK)];
    let scoped = limits["limits"].as_array().into_iter().flatten().filter(|l| l["kind"] == "weekly_scoped");
    let scoped = scoped.filter_map(|l| Some(Row::new(l["scope"]["model"]["display_name"].as_str()?, true, one(l, "percent", WEEK))));
    std::iter::once(Row::new(&plan, false, all.into_iter().flatten())).chain(scoped.filter(Row::is_used)).collect()
}
fn codex(v: &Value) -> Vec<Row> {
    let windows = |v: &Value| {
        let one = |w: &Value| Some(Window::new(w["windowDurationMins"].as_i64().unwrap_or(5 * 60), w["usedPercent"].as_f64()?, w["resetsAt"].as_i64().unwrap_or(0)));
        [one(&v["primary"]), one(&v["secondary"])].into_iter().flatten().collect::<Vec<_>>()
    };
    let main = &v["rateLimits"];
    let others = v["rateLimitsByLimitId"].as_object().into_iter().flatten().filter(|(_, l)| l["limitId"] != main["limitId"]);
    let others = others.map(|(id, l)| Row::new(l["limitName"].as_str().unwrap_or(id), true, windows(l)));
    std::iter::once(Row::new(&capital(main["planType"].as_str().unwrap_or("")), false, windows(main))).chain(others.filter(Row::is_used)).collect()
}
fn antigravity(v: &Value) -> Vec<Row> {
    let minutes = |w: &str| match w {
        "daily" => 24 * 60,
        w => w.strip_suffix('h').and_then(|h| h.parse::<i64>().ok()).map_or(WEEK, |h| h * 60),
    };
    let one = |b: &Value| {
        let left = b["remaining_fraction"].as_f64().filter(|_| b["disabled"] != true)?;
        Some(Window::new(minutes(b["window"].as_str().unwrap_or("")), (1.0 - left) * 100.0, moment(&b["reset_time"])))
    };
    let groups = v["command"]["data"]["groups"].as_array().into_iter().flatten();
    let rows = groups.map(|g| Row::new(g["name"].as_str().unwrap_or(""), false, g["buckets"].as_array().into_iter().flatten().filter_map(one)));
    rows.filter(Row::says).enumerate().map(|(i, r)| Row { extra: i > 0, ..r }).collect()
}

/// The name of the file in which another program keeps what it knows of the limits of its accounts. Quota Board, a plugin for
/// Hermes Agent, writes one.
pub const SHARED: &str = "usage-limits.json";
/// It is brought up to date every few minutes. What has not been for so many seconds is no longer told.
const KEPT: i64 = 60 * 60;
/// Nobody has more of them, and no list may be without an end.
const MOST: usize = 12;

impl Who {
    /// What Hermes Agent calls those whose plans it goes by. `None`: it knows nothing of them.
    pub fn provider(self) -> Option<&'static str> {
        match self {
            Who::ClaudeCode => Some("anthropic"),
            Who::Codex => Some("openai-codex"),
            Who::Antigravity => None,
        }
    }
}
/// An account another program knows.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    /// What that calls who sells it, such as `openai-codex`.
    pub provider: String,
    pub name: String,
    /// `of` has the name of the account, if it needs one.
    pub row: Row,
}
/// What is in such a file, and when it was written. `None`: it is no such file.
pub fn shared(text: &str) -> Option<(i64, Vec<Account>)> {
    let v: Value = serde_json::from_str(text).ok()?;
    if v["format"] != "usage-limits" || v["version"] != 1 {
        return None;
    }
    let text = |v: &Value| v.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(40).collect::<String>();
    let window = |w: &Value| Some(Window::new(w["minutes"].as_i64().filter(|m| (1..=366 * 24 * 60).contains(m))?, w["used"].as_f64()?, w["resets"].as_i64().unwrap_or(0)));
    let one = |a: &Value| {
        let row = Row::new(&text(&a["account"]), false, a["windows"].as_array()?.iter().filter_map(window));
        let name = text(&a["name"]);
        (row.says() && !name.is_empty()).then(|| Account { provider: text(&a["provider"]), name, row })
    };
    Some((v["at"].as_i64()?, v["accounts"].as_array()?.iter().filter_map(one).take(MOST).collect()))
}
/// Is what was written then still worth telling?
pub fn recent(at: i64, now: i64) -> bool {
    // The clock of a minute ago may have been a little ahead.
    (at - 60..at + KEPT).contains(&now)
}
/// Which of the accounts is the one a program has told of itself. Several may start over at the same moment, when they were
/// begun together: then it is the one that is used as much. `None`: it is another one.
pub fn told(all: &[Account], who: Who, rows: &[Row]) -> Option<usize> {
    let its = who.provider()?;
    // How far what is used is apart, if it is over at the same time.
    let apart = |x: Option<Window>, y: Option<Window>| x.zip(y).filter(|(x, y)| x.resets != 0 && (x.resets - y.resets).abs() <= 120).map(|(x, y)| (x.used - y.used).abs());
    let far = |a: &Account| {
        let each = rows.iter().filter(|r| !r.extra).filter_map(|r| {
            let (short, long) = (apart(a.row.short, r.short), apart(a.row.long, r.long));
            (short.is_some() || long.is_some()).then(|| short.unwrap_or(0.0) + long.unwrap_or(0.0))
        });
        each.min_by(f32::total_cmp)
    };
    let its = all.iter().enumerate().filter(|(_, a)| a.provider == its).filter_map(|(i, a)| Some((i, far(a)?)));
    its.min_by(|a, b| a.1.total_cmp(&b.1)).map(|a| a.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_another_program_has_written_down() {
        let file = |accounts: &str| format!(r#"{{"format":"usage-limits","version":1,"at":1000,"accounts":[{accounts}]}}"#);
        let one = r#"{"provider":"openai-codex","name":"Codex","account":"Work","windows":[{"minutes":300,"used":9,"resets":5000},{"minutes":10080,"used":61.4,"resets":90000},{"minutes":0,"used":5,"resets":1}]}"#;
        let codex = Account { provider: "openai-codex".into(), name: "Codex".into(), row: Row { of: "Work".into(), short: w(300, 9.0, 5000), long: w(10080, 61.4, 90000), extra: false, longest: None } };
        // One that says nothing is no line, and neither is one without a name.
        let bad = r#"{"provider":"x","name":"X","windows":[]},{"provider":"y","windows":[{"minutes":300,"used":1}]},7"#;
        assert_eq!(shared(&file(&format!("{one},{bad}"))), Some((1000, vec![codex.clone()])));
        assert_eq!(shared(&file("")), Some((1000, vec![])));
        assert_eq!(shared(&file(&[one; 40].join(","))).unwrap().1.len(), MOST);
        for no in ["", "{}", "[]", r#"{"format":"usage-limits","version":2,"at":1,"accounts":[]}"#, r#"{"format":"other","version":1,"at":1,"accounts":[]}"#] {
            assert_eq!(shared(no), None, "{no}");
        }
        assert!(recent(1000, 1000) && recent(1000, 960) && recent(1000, 1000 + KEPT - 1));
        assert!(!recent(1000, 1000 + KEPT) && !recent(1000, 800));
        // Codex itself tells of the account that is signed in there, a moment later.
        let row = |long: i64, extra| Row { of: "Plus".into(), short: None, long: w(10080, 62.0, long), extra, longest: None };
        let all = [Account { provider: "anthropic".into(), ..codex.clone() }, codex.clone()];
        assert_eq!(told(&all, Who::Codex, &[row(90030, false)]), Some(1));
        assert_eq!([row(99000, false), row(90030, true)].map(|r| told(&all, Who::Codex, &[r])), [None, None]);
        assert_eq!((told(&all, Who::Codex, &[]), told(&all, Who::Antigravity, &[row(90030, false)])), (None, None));
        let fresh = Account { row: Row { long: w(10080, 0.0, 0), ..Default::default() }, ..codex.clone() };
        assert_eq!(told(&[fresh], Who::Codex, &[row(0, false)]), None, "nobody knows");
        // Three that were begun together: only the one in use there is the same.
        let used = |used: f32| Account { row: Row { long: w(10080, used, 90000), ..Default::default() }, ..codex.clone() };
        assert_eq!(told(&[used(0.0), used(61.0), used(3.0)], Who::Codex, &[row(90000, false)]), Some(1));
    }
    fn read(who: Who, said: &str) -> Option<Vec<Row>> {
        super::read(who, said).map(|a| a.expect("it knows"))
    }
    #[test]
    fn it_cannot_say_at_the_moment() {
        // It has a plan, but could not reach who counts.
        let claude = |more: &str| format!(r#"{{"type":"control_response","response":{{"subtype":"success","response":{{"subscription_type":"max",{more}"rate_limits":null}}}}}}"#);
        assert_eq!(super::read(Who::ClaudeCode, &claude(r#""rate_limits_available":true,"#)), Some(None));
        assert_eq!(super::read(Who::ClaudeCode, &claude(r#""rate_limits_available":false,"#)), Some(Some(vec![])));
        assert_eq!(super::read(Who::Codex, r#"{"id":2,"error":{"code":-32603,"message":"failed to fetch codex rate limits"}}"#), Some(None));
        assert_eq!(super::read(Who::Antigravity, r#"{"status":"ERROR","error":"no network"}"#), Some(None));
    }
    fn w(minutes: i64, used: f32, resets: i64) -> Option<Window> {
        Some(Window { minutes, used, resets })
    }
    #[test]
    fn what_claude_code_answers() {
        let line = |limits: &str| format!(r#"{{"type":"control_response","response":{{"subtype":"success","request_id":"x","response":{{"subscription_type":"max","rate_limits":{limits}}}}}}}"#);
        let usual = r#""five_hour":{"utilization":27,"utilization_precise":26.9,"resets_at":"2027-01-01T14:40:00+00:00"},"seven_day":{"utilization":93,"resets_at":"2027-01-06T10:30:00.5+05:30"},"seven_day_opus":null"#;
        let (short, long) = (w(300, 26.9, 1_798_814_400), w(10080, 93.0, 1_799_211_600));
        assert_eq!(read(Who::ClaudeCode, &line(&format!("{{{usual}}}"))), Some(vec![Row { of: "Max".into(), short, long, extra: false, longest: None }]));
        // One model may have a week of its own. It is only worth a line once it is used.
        let scoped = |used: i32| format!(r#"{{{usual},"limits":[{{"kind":"session","percent":27}},{{"kind":"weekly_scoped","percent":{used},"resets_at":"2027-01-06T05:00:00+00:00","scope":{{"model":{{"id":null,"display_name":"Opus"}}}}}}]}}"#);
        assert_eq!(read(Who::ClaudeCode, &line(&scoped(0))).unwrap().len(), 1);
        assert_eq!(read(Who::ClaudeCode, &line(&scoped(8))).unwrap()[1], Row { of: "Opus".into(), short: None, long: w(10080, 8.0, 1_799_211_600), extra: true, longest: None });
        // Somebody who pays by use has none, and one too old for the question does not know it.
        assert_eq!(read(Who::ClaudeCode, &line("null")), Some(vec![]));
        assert_eq!(read(Who::ClaudeCode, r#"{"type":"control_response","response":{"subtype":"error","error":"x"}}"#), Some(vec![]));
        // Anything else it says is not the answer.
        assert_eq!([read(Who::ClaudeCode, r#"{"type":"system"}"#), read(Who::ClaudeCode, "hello"), read(Who::ClaudeCode, "")], [None, None, None]);
    }
    #[test]
    fn what_codex_answers() {
        let one = r#"{"limitId":"codex","limitName":null,"primary":{"usedPercent":3,"windowDurationMins":299,"resetsAt":1798821363},"secondary":{"usedPercent":1,"windowDurationMins":10080,"resetsAt":1799371245},"planType":"plus"}"#;
        let other = |used: i32| format!(r#"{{"limitId":"y","limitName":"Spark","primary":{{"usedPercent":{used},"windowDurationMins":300,"resetsAt":5}},"secondary":null}}"#);
        let line = |used: i32| format!(r#"{{"id":2,"result":{{"rateLimits":{one},"rateLimitsByLimitId":{{"codex":{one},"y":{}}}}}}}"#, other(used));
        let usual = Row { of: "Plus".into(), short: w(300, 3.0, 1_798_821_363), long: w(10080, 1.0, 1_799_371_245), extra: false, longest: None };
        assert_eq!(read(Who::Codex, &line(0)), Some(vec![usual.clone()]));
        assert_eq!(read(Who::Codex, &line(40)), Some(vec![usual, Row { of: "Spark".into(), short: w(300, 40.0, 5), long: None, extra: true, longest: None }]));
        // A plan with nothing but a week.
        let week = r#"{"id":2,"result":{"rateLimits":{"primary":{"usedPercent":130,"windowDurationMins":10080,"resetsAt":null},"planType":"free"}}}"#;
        assert_eq!(read(Who::Codex, week), Some(vec![Row { of: "Free".into(), short: None, long: w(10080, 100.0, 0), extra: false, longest: None }]));
        assert_eq!(read(Who::Codex, r#"{"id":2,"error":{"code":-32600,"message":"not signed in"}}"#), Some(vec![]));
        assert_eq!([read(Who::Codex, r#"{"id":1,"result":{}}"#), read(Who::Codex, r#"{"method":"configWarning"}"#)], [None, None]);
    }
    #[test]
    fn what_antigravity_answers() {
        let all = |groups: &str| format!(r#"{{"status":"SUCCESS","command":{{"name":"usage","data":{{"groups":[{groups}]}}}}}}"#);
        let gemini = r#"{"name":"Gemini Models","buckets":[{"id":"gemini-weekly","window":"weekly","remaining_fraction":0.9378,"reset_time":"2027-01-08T12:59:49Z"},{"id":"gemini-5h","window":"5h","remaining_fraction":0.25,"reset_time":"0001-01-01T00:00:00Z"}]}"#;
        let row = Row { of: "Gemini Models".into(), short: w(300, 75.0, 0), long: w(10080, 6.22, 1_799_413_189), extra: false, longest: None };
        let near = |a: &[Row], b: &[Row]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.of == b.of && a.extra == b.extra && [(a.short, b.short), (a.long, b.long)].iter().all(|(x, y)| x.is_some() == y.is_some() && x.zip(*y).is_none_or(|(x, y)| (x.used - y.used).abs() < 0.01 && (x.minutes, x.resets) == (y.minutes, y.resets))));
        let got = read(Who::Antigravity, &all(gemini)).unwrap();
        assert!(near(&got, std::slice::from_ref(&row)), "what is left, told as what is used: {got:?}");
        let more = format!(r#"{gemini},{{"name":"Claude and GPT","buckets":[{{"id":"other-weekly","window":"weekly","remaining_fraction":1,"reset_time":"2027-01-08T12:59:49Z"}},{{"id":"z","window":"5h","remaining_fraction":1,"disabled":true}}]}},{{"name":"Credits","buckets":[{{"id":"credits","remaining_amount":40}}]}}"#);
        let got = read(Who::Antigravity, &all(&more)).unwrap();
        assert!(near(&got, &[row, Row { of: "Claude and GPT".into(), short: None, long: w(10080, 0.0, 1_799_413_189), extra: true, longest: None }]), "{got:?}");
        assert_eq!(read(Who::Antigravity, "Gemini Models\tWeekly"), None);
    }
    #[test]
    fn a_limit_that_has_started_over_is_unused() {
        let x = Window { minutes: 300, used: 80.0, resets: 1000 };
        assert_eq!((x.at(999), x.at(1000)), (x, Window { used: 0.0, resets: 0, ..x }));
        assert_eq!(Window { resets: 0, ..x }.at(5000).used, 80.0, "nobody knows when");
    }
    #[test]
    fn a_week_and_a_month() {
        let all = |minutes: &[i64]| Row::new("", false, minutes.iter().map(|m| Window { minutes: *m, used: *m as f32 / 1000.0, resets: 0 }));
        let of = |r: Row| [r.short, r.long, r.longest].map(|w| w.map_or(0, |w| w.minutes));
        assert_eq!(of(all(&[43200, 300, 10080])), [300, 10080, 43200], "CommandCode has three");
        assert_eq!(of(all(&[300, 43200])), [300, 43200, 0]);
        assert_eq!(of(all(&[10080])), [0, 10080, 0]);
    }
    #[test]
    fn when_it_gets_tight() {
        let level = |used: f32| Window { minutes: 300, used, resets: 0 }.level();
        assert_eq!([0.0, 54.4, 54.6, 79.4, 79.6, 100.0].map(level), [Level::Fine, Level::Fine, Level::Near, Level::Near, Level::Full, Level::Full], "as the number beside it says");
    }
    #[test]
    fn asked_now_and_then() {
        assert!(Asking::default().wanted(0));
        let mut a = Asking::default();
        a.begin(100);
        assert!(!a.wanted(100) && !a.wanted(130), "it is on its way");
        assert!(a.wanted(100 + GIVE_UP), "whoever was asked has never come back");
        a.done(103, true);
        assert!(!a.wanted(103 + FRESH - 1) && a.wanted(103 + FRESH));
        // After a failure the next look is a new try.
        a.begin(1000);
        a.done(1010, false);
        assert!(a.wanted(1011));
        assert!(!a.again(1011) && !a.again(1010 + FRESH - 1) && a.again(1010 + FRESH), "but not by itself while somebody looks");
        assert!(a.wanted(5), "somebody has set the clock back");
    }
}
