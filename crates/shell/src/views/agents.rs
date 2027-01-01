//! What the agents are up to: the panel of their island, and a line about them in the main panel.
use super::bar::utc;
use super::home::ago;
use crate::state::*;
use crate::told::home;
use crate::ui::*;
use smooth_core::color::{Color, Palette};
use smooth_core::agents::{count, listed, Agent, Phase};
use smooth_core::config::Island;
use smooth_core::date::{minutes, Date};
use smooth_core::i18n::{plural, tr, weekday_short};
use smooth_core::makers::{self, Maker};
use smooth_core::{rect, Rect};

const W: f32 = 424.0;
const PAD: f32 = 18.0;
const ROW: f32 = 52.0;
/// More of them are scrolled.
const MOST: usize = 8;
const EMPTY: f32 = 118.0;
const LINE: f32 = 52.0;
/// The sign of who makes a model, beside its name.
const SIGN: f32 = 13.0;

fn rows(st: &State) -> Vec<&Agent> {
    listed(st.agents.as_deref().unwrap_or_default(), utc(st))
}
/// Has anybody been asked to tell?
fn connected(st: &State) -> bool {
    st.t3().is_some() || st.links.iter().any(|l| l.on)
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let list = match rows(st).len() {
        0 => EMPTY + if connected(st) { 0.0 } else { 44.0 },
        n => n.min(MOST) as f32 * ROW,
    };
    (W, (PAD * 2.0 + 32.0 + list + super::limits::height(st)).min(ctx.h - 90.0))
}

/// How many wait and how many work, in words. `None`: neither.
pub fn summary(st: &State) -> Option<String> {
    let (waits, works) = count(st.agents.as_deref().unwrap_or_default());
    let part = |n: usize, one, many| (n > 0).then(|| plural(n as u64, one, many));
    let all: Vec<_> = [part(waits, "agent waits for you", "agents wait for you"), part(works, "agent at work", "agents at work")].into_iter().flatten().collect();
    (!all.is_empty()).then(|| all.join(", "))
}
/// A time that was told in seconds since 1970, in the one of here.
pub fn here(st: &State, utc_then: i64) -> i64 {
    utc_then + (st.now - utc(st) + 450).div_euclid(900) * 900
}
/// The time, with the day before it if it is not today.
pub fn moment(st: &State, utc_then: i64) -> String {
    let then = here(st, utc_then);
    let (clock, day) = (st.clock(minutes(then)), Date::of(then));
    if day == st.today() { clock } else { format!("{} {clock}", weekday_short(day.weekday())) }
}
/// What one of them is up to.
fn state(st: &State, a: &Agent) -> String {
    match a.phase {
        Phase::Idle => tr("Resting").into(),
        Phase::Failed if a.resets > utc(st) => tr("Limit reached until {}").replace("{}", &moment(st, a.resets)),
        Phase::Failed if a.error.contains("limit") => tr("Limit reached").into(),
        p => super::bar::doing(p).into(),
    }
}
/// The part of its name that says which one it is, without who sells it.
fn model(a: &Agent) -> &str {
    a.model.rsplit('/').next().unwrap_or("")
}
/// What tells it from others of its kind. In its own app is where one expects it.
fn whose(a: &Agent) -> String {
    let place = match a.place.as_str() {
        "" | "desktop" => String::new(),
        "cli" | "tui" => "Terminal".into(),
        p => smooth_core::i18n::capital(p),
    };
    listing(&[&a.project, &place], " · ")
}
/// Those of them that say something.
fn listing(all: &[&str], between: &str) -> String {
    all.iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(between)
}
/// All that is said of one: what it does and since when, who helps, whose it is and what it thinks with.
fn all(st: &State, a: &Agent) -> [String; 5] {
    let since = if a.since == 0 { String::new() } else { ago(st, a.since) };
    let helpers = if a.helpers == 0 { String::new() } else { plural(a.helpers.into(), "helper", "helpers") };
    [state(st, a), since, helpers, whose(a), model(a).into()]
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(24.0);
    a.cut_top(8.0);
    let all = rows(st);
    let gear = head.cut_right(21.0);
    let gear = rect(gear.right() - 24.0, gear.cy() - 14.0, 28.0, 28.0);
    ui.sign(g::SETTINGS, gear, 15.0, c.dim);
    ui.spot(gear, tr("Settings"), 14.0, Act::Open(What::Settings(Page::Alerts)));
    if all.iter().any(|a| a.phase.over()) {
        head.cut_right(8.0);
        let w = ui.p.measure(tr("Clear finished"), 13.0, 600) + 28.0;
        let r = head.cut_right(w.min(head.w - 90.0));
        ui.button(r.center(r.w, 28.0), None, tr("Clear finished"), Kind::Quiet, Act::AgentsClear);
    }
    ui.text(tr("Agents"), head, 15.0, 600, c.text);
    // On a small screen the agents go first.
    let limits = super::limits::fit(st, a.h - ROW);
    if limits > 0.0 {
        super::limits::draw(ui, a.cut_bottom(limits));
    }
    if !all.is_empty() {
        ui.out.body = Some((a, all.len() as f32 * ROW));
        return;
    }
    if connected(st) {
        return ui.empty(a, g::ROBOT, tr("Nobody is at work"), tr("They show up here as soon as they begin"));
    }
    ui.button(a.cut_bottom(36.0), None, tr("Connect"), Kind::Primary, Act::Open(What::Settings(Page::Alerts)));
    a.cut_bottom(8.0);
    ui.empty(a, g::ROBOT, tr("No agent is connected"), "Hermes Agent, Claude Code, Codex, T3 Code");
}

/// The colours that call are made for signs. Small words on light glass need more of the ink of the others to be read.
pub fn ink(c: &Palette, col: Color) -> Color {
    if c.dark { col } else { col.mix(c.text, 0.45) }
}
/// A shape for each state, so that nobody has to tell colours apart.
fn mark(ui: &Ui, p: Phase, r: Rect) {
    let c = ui.c;
    match p {
        Phase::Working => ui.p.circle(r.cx(), r.cy() + 0.5, 4.0, c.accent),
        Phase::Idle => ui.p.stroke(r.center(8.0, 8.0).offset(0.0, 0.5), 4.0, 1.5, c.dim),
        Phase::Done => ui.p.icon_mid(g::CHECK, r.inset(-1.0, -1.0), 13.0, ink(&c, c.good)),
        Phase::Question => ui.p.icon_mid(g::QUESTION, r, 13.0, ink(&c, c.warn)),
        Phase::Approval => ui.p.icon_mid(g::SHIELD, r, 13.0, ink(&c, c.warn)),
        Phase::Failed => ui.p.icon_mid(g::WARNING, r, 13.0, ink(&c, c.bad)),
    }
}
/// The sign of those who make a model or sell a plan, in one colour like all others.
pub fn sign(ui: &Ui, m: &Maker, r: Rect, col: Color) {
    use makers::Step::*;
    use smooth_compose::painter::Stroke;
    for outline in m.sign().split('|') {
        let steps = makers::steps(outline).map(|s| match s {
            Move(n) => Stroke::Move(n),
            Line(n) => Stroke::Line(n),
            Curve(n) => Stroke::Curve(n),
            Close => Stroke::Close,
        });
        ui.p.outlined(outline.as_ptr() as usize, steps, makers::BOX, r, col);
    }
}
/// What it looks like: its app, or the app of those who make it, or their sign, or two letters.
fn picture(ui: &mut Ui, a: &Agent, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (name, app) = home(&a.id, &st.apps);
    let words: Vec<_> = name.split(' ').collect();
    match app.or_else(|| st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(words[0]))) {
        Some(app) => ui.picture(&IconRef::App(app.id.clone()), r),
        None => {
            ui.p.fill(r, 10.0, c.track);
            if let Some(m) = a.id.split_once(':').and_then(|(of, _)| Maker::of_plan(of)) {
                return sign(ui, m, r.center(18.0, 18.0), c.text);
            }
            let letters: String = if let [one] = words[..] { one.chars().take(2).collect() } else { words.iter().filter_map(|w| w.chars().next()).take(2).collect() };
            ui.center(&letters, r, 12.5, 600, c.dim);
        }
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for x in rows(st) {
        let mut r = a.cut_top(ROW);
        let hit = rect(r.x, r.y + 2.0, r.w, ROW - 4.0);
        if x.phase.waits() {
            ui.p.fill(hit, 12.0, c.warn.alpha(0.13));
        }
        let [says, since, helpers, whose, model] = all(st, x);
        let leads = st.leads(&x.id);
        let s = ui.spot(hit, &x.title, 12.0, if leads { Act::Agent(x.id.clone()) } else { Act::None });
        let maker = Maker::of_model(&x.model);
        s.detail = listing(&[&says, &since, &helpers, &whose, maker.map_or("", |m| m.name), &model], ", ");
        if !leads {
            s.glow = None;
        }
        r.cut_left(8.0);
        r.cut_right(10.0);
        picture(ui, x, r.cut_left(34.0).center(32.0, 32.0));
        r.cut_left(10.0);
        // Above: who it is, and since when it is so. Below: what it does, and with what.
        let (mut top, mut low) = (rect(r.x, r.y + 9.0, r.w, 19.0), rect(r.x, r.y + 29.0, r.w, 17.0));
        let w = ui.p.measure(&since, 11.5, 400) + 2.0;
        ui.right(&since, top.cut_right(w), 11.5, 400, c.dim);
        top.cut_right(8.0);
        let w = (ui.p.measure(&x.title, 13.0, 600) + 2.0).min(top.w);
        ui.text(&x.title, top.cut_left(w), 13.0, 600, c.text);
        top.cut_left(7.0);
        if top.w > 24.0 {
            ui.text(&whose, top, 12.0, 400, c.dim);
        }
        mark(ui, x.phase, low.cut_left(12.0));
        low.cut_left(6.0);
        let col = match x.phase {
            Phase::Question | Phase::Approval => ink(&c, c.warn),
            Phase::Failed => ink(&c, c.bad),
            _ => c.dim,
        };
        let w = (ui.p.measure(&says, 12.0, 400) + 2.0).min(low.w);
        ui.text(&says, low.cut_left(w), 12.0, 400, col);
        let more = format!(" · {helpers}");
        if !helpers.is_empty() {
            let w = (ui.p.measure(&more, 12.0, 400) + 2.0).min(low.w);
            ui.text(&more, low.cut_left(w), 12.0, 400, c.dim);
        }
        low.cut_left(12.0);
        // A name cut to its first letters helps nobody.
        let (w, own) = (ui.p.measure(&model, 11.5, 400) + 1.0, if maker.is_some() { SIGN + 5.0 } else { 0.0 });
        if w + own <= low.w {
            ui.right(&model, low.cut_right(w), 11.5, 400, c.dim);
            low.cut_right(5.0);
        }
        // The sign says the most of it, and needs the least room.
        if let Some(m) = maker.filter(|_| low.w >= SIGN) {
            sign(ui, m, low.cut_right(SIGN).center(SIGN, SIGN), c.text);
        }
    }
}

/// How high the line in the main panel is, with the space below it. It is only there when there is something to say.
pub fn line_height(st: &State) -> f32 {
    if summary(st).is_some() { LINE + 10.0 } else { 0.0 }
}
pub fn line(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(says) = summary(st) else { return };
    let r = rect(r.x, r.y, r.w, LINE);
    ui.card(r);
    let waits = count(st.agents.as_deref().unwrap_or_default()).0 > 0;
    let s = ui.spot(r, tr("Agents"), 16.0, Act::Open(What::Widget(Island::Agents)));
    s.detail = says.clone();
    let mut a = r.inset(16.0, 0.0);
    ui.p.icon_mid(g::ROBOT, a.cut_left(20.0), 17.0, if waits { ink(&c, c.warn) } else { c.accent });
    a.cut_left(12.0);
    ui.p.icon_mid(g::RIGHT, a.cut_right(12.0), 11.0, c.dim);
    a.cut_right(8.0);
    ui.text(&says, a, 13.0, 600, if waits { ink(&c, c.warn) } else { c.text });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with(agents: Vec<Agent>) -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(crate::state::one_bar(), look);
        st.now = utc(&st) + 2 * 3600;
        st.agents = Some(agents);
        st
    }
    fn agent(id: &str, phase: Phase) -> Agent {
        Agent { id: id.into(), title: "Hermes Agent".into(), phase, since: smooth_platform::util::now() - 130, ..Default::default() }
    }
    #[test]
    fn one_line_says_it_all() {
        let mut st = state_with(vec![agent("hermes:1", Phase::Working), Agent { helpers: 3, model: "nous/hermes-5".into(), place: "telegram".into(), project: "work".into(), ..agent("hermes:2", Phase::Approval) }]);
        let of = |st: &State| rows(st).into_iter().map(|a| (all(st, a).join("|"), st.leads(&a.id))).collect::<Vec<_>>();
        // Who waits comes first. Nobody knows a way to them.
        assert_eq!(of(&st), [("Waiting for your permission|2 min|3 helpers|work · Telegram|hermes-5".into(), false), ("At work|2 min|||".into(), false)]);
        // Their app has one.
        st.apps = vec![smooth_platform::apps::App { id: "h".into(), name: "Hermes Agent".into(), ..Default::default() }];
        assert!(of(&st).iter().all(|s| s.1));
        assert_eq!(summary(&st).unwrap(), "1 agent waits for you, 1 agent at work");
        st.agents = Some(vec![agent("hermes:1", Phase::Done)]);
        assert_eq!((summary(&st), line_height(&st)), (None, 0.0));
    }
    #[test]
    fn a_limit_says_when_it_ends() {
        let mut st = state_with(vec![]);
        let failed = |error: &str, resets: i64| Agent { error: error.into(), resets, ..agent("hermes:1", Phase::Failed) };
        assert_eq!(state(&st, &failed("server_error", 0)), "Stopped by an error");
        assert_eq!(state(&st, &failed("rate_limit", 0)), "Limit reached");
        assert_eq!(state(&st, &failed("rate_limit", utc(&st) - 60)), "Limit reached", "that is over by now");
        // Three in the afternoon here, which is two hours ahead.
        let noon = Date::of(st.now).at(12 * 60);
        st.now = noon + 7;
        let off = st.now - utc(&st);
        let there = |local: i64| local - (off + 450).div_euclid(900) * 900;
        let at = |min: i64| state(&st, &failed("rate_limit", there(Date::of(st.now).at(0) + min * 60)));
        if there(noon + 3 * 3600) > utc(&st) {
            assert_eq!(at(15 * 60), "Limit reached until 15:00");
            assert!(at(24 * 60 + 90).ends_with(" 1:30") || at(24 * 60 + 90).ends_with(" 01:30"), "{}", at(24 * 60 + 90));
            assert_ne!(at(24 * 60 + 90), "Limit reached until 1:30");
        }
    }
    #[test]
    fn the_panel_grows_with_them_and_then_scrolls() {
        let ctx = Ctx { apps: 0, monitor: 0, row: crate::rows::Row::Bar, w: 1920.0, h: 1080.0 };
        let high = |n: usize| size(&state_with((0..n).map(|i| agent(&format!("hermes:{i}"), Phase::Working)).collect()), ctx).1;
        assert_eq!(high(3) - high(2), ROW);
        assert!(high(MOST) > high(MOST - 1) && high(MOST) == high(40));
        assert!(size(&state_with(vec![]), Ctx { h: 200.0, ..ctx }).1 <= 110.0);
        let mut st = state_with(vec![]);
        let alone = size(&st, ctx).1;
        st.links[0].on = true;
        assert_eq!(alone - size(&st, ctx).1, 44.0, "nobody to be connected any more");
    }
}
