//! What is left of the plans: below the agents in their panel. They are asked for what is used, but what is shown is what is left,
//! as in the panel of Hermes Agent: two numbers for the same thing look like a mistake.
use super::agents::{here, ink, sign};
use super::bar::utc;
use crate::limits::Stage;
use crate::state::*;
use crate::ui::*;
use smooth_core::date::{minutes, Date};
use smooth_core::i18n::{day_month, percent, plural, tr};
use smooth_core::limits::{Account, Level, Row, Who, Window};
use smooth_core::makers::Maker;
use smooth_core::{rect, Rect};

const HEAD: f32 = 40.0;
const ROW: f32 = 40.0;
/// One that only says that there is no answer yet.
const SHORT: f32 = 28.0;
/// For a third limit, such as that of a month below the one of the week.
const MORE: f32 = 32.0;
/// For the names, to the left of the numbers.
const NAMES: f32 = 104.0;
const GAP: f32 = 16.0;
/// The sign of who sells the plan, in front of all that, and the room it takes.
const SIGN: f32 = 16.0;
const SIGNS: f32 = 24.0;

/// A line: the name, what belongs to it, and its limits. `None`: there is no answer, or not yet.
struct Line {
    name: String,
    of: String,
    row: Option<Row>,
    stage: Stage,
    maker: Option<&'static Maker>,
}
impl Line {
    fn height(&self) -> f32 {
        self.row.as_ref().map_or(SHORT, |r| ROW + if r.longest.is_some() { MORE } else { 0.0 })
    }
}
/// By who sells them. An account is there once: as long as its program has not answered, what Hermes Agent knows of it is there.
fn lines(st: &State) -> Vec<Line> {
    if !st.cfg.alerts.limits {
        return vec![];
    }
    let mut rest: Vec<&Account> = st.limits.in_hermes(utc(st)).collect();
    let mut all = vec![];
    for (i, (who, s)) in Who::ALL.into_iter().zip(&st.limits.of).enumerate() {
        let (its, others) = rest.into_iter().partition::<Vec<_>, _>(|a| Some(a.provider.as_str()) == who.provider());
        rest = others;
        if s.here && (its.is_empty() || !s.rows.is_empty()) {
            all.extend(of_one(who, s.stage, st.limits.rows(i, utc(st))));
        }
        all.extend(its.into_iter().map(of_hermes));
    }
    all.extend(rest.into_iter().map(of_hermes));
    all
}
/// An account that only Hermes Agent knows.
fn of_hermes(a: &Account) -> Line {
    let of = if a.row.of.is_empty() { "Hermes".into() } else { format!("Hermes · {}", a.row.of) };
    Line { name: a.name.clone(), of, row: Some(a.row.clone()), stage: Stage::Idle, maker: Maker::of_plan(&a.provider) }
}
fn of_one(who: Who, stage: Stage, rows: Vec<Row>) -> Vec<Line> {
    let maker = Maker::of_plan(who.provider().unwrap_or(who.name()));
    if rows.is_empty() && stage != Stage::Idle {
        return vec![Line { name: who.name().into(), of: String::new(), row: None, stage, maker }];
    }
    // What is counted on its own has the name of that, with the program below it.
    let names = |r: &Row| if r.extra { (r.of.clone(), who.name().into()) } else { (who.name().into(), r.of.clone()) };
    rows.into_iter().map(|r| (names(&r), r)).map(|((name, of), r)| Line { name, of, row: Some(r), stage, maker }).collect()
}
/// With the space above it. 0: there is nothing to say.
pub fn height(st: &State) -> f32 {
    fit(st, f32::INFINITY)
}
/// As much of it as there is room for. 0: not even for one line.
pub fn fit(st: &State, room: f32) -> f32 {
    let ends = lines(st).into_iter().scan(HEAD, |at, l| {
        *at += l.height();
        Some(*at)
    });
    ends.take_while(|end| *end <= room).last().unwrap_or(0.0)
}
/// "5 h", "7 days".
fn length(w: &Window) -> String {
    let h = w.minutes / 60;
    if h < 48 { format!("{h} {}", tr("h")) } else { plural((h / 24) as u64, "day", "days") }
}
/// When it starts over, as short as that can be said: the time within a day from now, and the date after that. A day of the week
/// would do for a week, but a month has four of each.
fn when(st: &State, resets: i64) -> String {
    let then = here(st, resets);
    if resets - utc(st) < 24 * 3600 { st.clock(minutes(then)) } else { day_month(Date::of(then)) }
}
/// For those who cannot see it.
fn said(st: &State, l: &Line) -> String {
    let one = |w: Window| {
        let now = w.at(utc(st));
        let until = if now.resets == 0 { String::new() } else { format!(", {}", tr("starts over {}").replace("{}", &when(st, now.resets))) };
        format!("{} {}{until}", length(&now), tr("{} left").replace("{}", &percent(now.left())))
    };
    let all: Vec<_> = l.row.iter().flat_map(Row::windows).map(one).collect();
    if all.is_empty() { waits(l.stage).into() } else { all.join("; ") }
}
fn waits(s: Stage) -> &'static str {
    if s == Stage::Failed { tr("Did not answer") } else { tr("Asking…") }
}

pub fn draw(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    a.cut_top(12.0);
    let mut head = a.cut_top(HEAD - 12.0);
    head.cut_bottom(8.0);
    // Hermes Agent is closed, and what it knew may have changed since.
    let mut aside = st.limits.old_in_hermes(utc(st)).map(|at| format!("Hermes Agent, {}", st.clock(minutes(here(st, at)))));
    if st.limits.of.iter().any(|s| s.here && s.stage == Stage::Asked && !s.rows.is_empty()) {
        aside = Some(tr("Asking…").into());
    }
    if let Some(t) = aside {
        let w = ui.p.measure(&t, 11.5, 400) + 2.0;
        ui.right(&t, head.cut_right(w), 11.5, 400, c.dim);
    }
    ui.text(tr("What is left"), head, 12.0, 600, c.dim);
    for l in lines(st) {
        if l.height() > a.h + 0.5 {
            break;
        }
        let mut r = a.cut_top(l.height());
        let s = ui.spot(r.inset(0.0, 2.0), &l.name, 12.0, Act::None);
        s.detail = said(st, &l);
        s.glow = None;
        if let Some(m) = l.maker {
            sign(ui, m, rect(r.x, r.y + 4.0, SIGN, SIGN), c.text);
        }
        r.cut_left(SIGNS);
        let mut names = r.cut_left(NAMES);
        names.cut_right(8.0);
        let (top, low) = (rect(names.x, names.y + 3.0, names.w, 18.0), rect(names.x, names.y + 21.0, names.w, 16.0));
        ui.text(&l.name, top, 13.0, 600, c.text);
        ui.text(&l.of, low, 11.5, 400, c.dim);
        let Some(row) = &l.row else {
            ui.text(waits(l.stage), rect(r.x, r.y + 3.0, r.w, 18.0), 12.0, 400, c.dim);
            continue;
        };
        let below = rect(r.x, r.y + MORE, r.w, r.h - MORE);
        let places = r.columns(2, GAP).into_iter().chain(below.columns(2, GAP).into_iter().skip(1));
        for (w, r) in [row.short, row.long, row.longest].into_iter().zip(places) {
            if let Some(w) = w {
                window(ui, w.at(utc(st)), r);
            }
        }
    }
}
fn window(ui: &Ui, w: Window, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let col = match w.level() {
        Level::Fine => c.accent,
        Level::Near => c.warn,
        Level::Full => c.bad,
    };
    let mut top = rect(r.x, r.y + 3.0, r.w, 18.0);
    let (len, left) = (length(&w), percent(w.left()));
    for (t, weight, col) in [(&len, 400, c.dim), (&left, 600, if w.level() == Level::Fine { c.text } else { ink(&c, col) })] {
        let wide = (ui.p.measure(t, 11.5, weight) + 1.0).min(top.w);
        ui.text(t, top.cut_left(wide), 11.5, weight, col);
        top.cut_left(5.0);
    }
    if w.resets != 0 {
        ui.right(&when(st, w.resets), top, 11.5, 400, c.dim);
    }
    let track = rect(r.x, r.y + 26.0, r.w, 4.0);
    ui.p.fill(track, 2.0, c.track);
    if w.left() > 0.0 {
        ui.p.fill(rect(track.x, track.y, (track.w * w.left() / 100.0).max(4.0), 4.0), 2.0, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::Seen;

    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(crate::state::one_bar(), look);
        st.now = utc(&st);
        st
    }
    fn row(of: &str, used: f32, resets: i64, extra: bool) -> Row {
        Row { of: of.into(), short: Some(Window { minutes: 300, used, resets }), long: Some(Window { minutes: 10080, used: 8.0, resets: 0 }), extra, longest: None }
    }
    #[test]
    fn a_time_or_a_day() {
        let mut st = state();
        let now = utc(&st);
        for hour in 0..24 {
            st.now = now + hour * 3600;
            let at = |secs: i64| when(&st, now + secs);
            assert!(at(60).contains(':') && !at(60).contains(' ') && !at(23 * 3600).contains(' '), "{}, {}", at(60), at(23 * 3600));
            let day = |secs: i64| day_month(Date::of(here(&st, now + secs)));
            assert_eq!([at(25 * 3600), at(15 * 24 * 3600)], [day(25 * 3600), day(15 * 24 * 3600)]);
        }
    }
    #[test]
    fn a_line_for_everybody_who_has_something_to_say() {
        let mut st = state();
        assert_eq!(height(&st), 0.0, "nobody is here");
        let now = utc(&st);
        let soon = now + 60;
        st.limits.of[0] = Seen { here: true, stage: Stage::Idle, rows: vec![row("Max", 27.4, soon, false), row("Opus", 91.0, now - 5, true)], at: now };
        st.limits.of[1] = Seen { here: true, stage: Stage::Asked, rows: vec![], at: now };
        st.limits.of[2] = Seen { here: true, stage: Stage::Idle, rows: vec![], at: now };
        let of = |st: &State| lines(st).iter().map(|l| format!("{}|{}|{}", l.name, l.of, said(st, l))).collect::<Vec<_>>();
        let all = of(&st);
        assert_eq!(all[0], format!("Claude Code|Max|5 h 73% left, starts over {}; 7 days 92% left", when(&st, soon)));
        assert_eq!(all[1], "Opus|Claude Code|5 h 100% left; 7 days 92% left", "it has started over since");
        assert_eq!((all[2].as_str(), all.len()), ("Codex||Asking…", 3), "who has no limits has no line");
        assert_eq!(height(&st), HEAD + 2.0 * ROW + SHORT);
        st.limits.of[1].stage = Stage::Failed;
        assert_eq!(of(&st)[2], "Codex||Did not answer");
        // On a small screen those that fit.
        assert_eq!([fit(&st, 1000.0), fit(&st, HEAD + 2.5 * ROW), fit(&st, HEAD + 10.0)], [HEAD + 2.0 * ROW + SHORT, HEAD + 2.0 * ROW, 0.0]);
        // What Hermes Agent knows stands in for those who have not answered, and an account is never there twice.
        let account = |provider: &str, name: &str| format!(r#"{{"provider":"{provider}","name":"{name}","account":"","windows":[{{"minutes":300,"used":17,"resets":{}}}]}}"#, now + 9000);
        st.limits.hermes_wrote(&format!(r#"{{"format":"usage-limits","version":1,"at":{now},"accounts":[{},{},{}]}}"#, account("fireworks", "Fireworks"), account("anthropic", "Claude Code"), account("openai-codex", "Codex")));
        let names = |st: &State| lines(st).iter().map(|l| format!("{}|{}", l.name, l.of)).collect::<Vec<_>>();
        st.limits.of[0] = Seen { here: true, stage: Stage::Asked, rows: vec![], at: now };
        assert_eq!(names(&st), ["Claude Code|Hermes", "Codex|Hermes", "Fireworks|Hermes"]);
        assert_eq!(lines(&st).iter().map(|l| l.maker.map_or("", |m| m.id)).collect::<Vec<_>>(), ["anthropic", "openai", "fireworks"]);
        st.limits.of[0] = Seen { here: true, stage: Stage::Idle, rows: vec![Row { short: Some(Window { minutes: 300, used: 17.0, resets: now + 9000 }), ..row("Max", 0.0, 0, false) }], at: now };
        assert_eq!(names(&st), ["Claude Code|Max", "Codex|Hermes", "Fireworks|Hermes"]);
        st.cfg.alerts.limits = false;
        assert_eq!(height(&st), 0.0);
    }
}
