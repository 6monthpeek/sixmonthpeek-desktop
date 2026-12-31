//! All apps in Start: as a grid like the pins above them or as a list, in the order somebody wants.
use super::super::{bar::utc, home::ago};
use super::*;
use smooth_core::config::{AppsBy, AppsView};
use smooth_core::date::Date;
use smooth_core::i18n::{month_year, span};
use smooth_core::listing::letters;
use smooth_platform::apps::App;
use std::collections::HashMap;

const HEAD: f32 = 34.0;
/// A line of the list.
const LISTED: f32 = 36.0;

pub fn order_name(by: AppsBy) -> &'static str {
    match by {
        AppsBy::Name => tr("Name"),
        AppsBy::Used => tr("Most used"),
        AppsBy::New => tr("Newest"),
    }
}
pub fn height(st: &State) -> f32 {
    let list = st.cfg.search.apps_view == AppsView::List;
    match listed(st).len() {
        // They take a moment after the start.
        0 => 0.0,
        n if list => HEAD + n as f32 * LISTED,
        n => HEAD + n.div_ceil(COLS) as f32 * TILE,
    }
}
/// What put an app where it is in the list: how long it was used, or when it came.
fn reason(st: &State, used: &HashMap<&str, i64>, a: &App) -> String {
    match st.cfg.search.apps_by {
        AppsBy::Used => used.get(a.id.as_str()).map_or(String::new(), |s| span(*s)),
        AppsBy::New if a.since > 0 => {
            // Nobody counts more days than that.
            if utc(st) - a.since < 30 * 86400 { ago(st, a.since) } else { month_year(Date::of(a.since)) }
        }
        _ => String::new(),
    }
}

pub fn draw(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    if listed(st).is_empty() {
        return;
    }
    let mut head = a.cut_top(HEAD).inset(6.0, 0.0);
    let by = order_name(st.cfg.search.apps_by);
    let w = ui.p.measure(by, 12.5, 600).ceil() + 1.0;
    let mut r = head.cut_right(w + 36.0).center(w + 36.0, 28.0);
    let s = ui.spot(r, tr("View and order"), 10.0, Act::Open(What::Menu(Menu::AllApps)));
    (s.detail, s.tip) = (by.into(), Some(tr("View and order").into()));
    r.cut_left(10.0);
    ui.text(by, r.cut_left(w), 12.5, 600, c.dim);
    ui.p.icon_mid(g::DOWN, r.cut_left(22.0), 10.0, c.dim);
    ui.text(tr("All apps"), head, 13.0, 600, c.dim);
    if st.cfg.search.apps_view == AppsView::Grid {
        for row in listed(st).chunks(COLS) {
            for (app, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
                tile(ui, r, &app.id);
            }
        }
        return;
    }
    let by_name = st.cfg.search.apps_by == AppsBy::Name;
    let (heads, used) = (letters(listed(st).iter().map(|a| a.name.as_str())), st.used_lately());
    for (app, head) in listed(st).iter().zip(heads) {
        let line = a.cut_top(LISTED);
        if let Some(l) = head.filter(|_| by_name) {
            ui.text(&l.to_string(), rect(line.x + 6.0, line.y, 16.0, line.h), 13.0, 600, c.dim);
        }
        // The pictures begin where those of the pins do.
        let x = line.x + line.w * 0.5 / COLS as f32 - 20.0;
        let mut r = rect(x - 8.0, line.y + 2.0, line.right() - 6.0 - x + 8.0, line.h - 4.0);
        let why = reason(st, &used, app);
        let s = ui.spot(r, &app.name, 12.0, Act::Launch(app.id.clone()));
        (s.alt, s.detail) = (Act::Open(What::Menu(Menu::StartApp(app.id.clone()))), why.clone());
        r.cut_left(8.0);
        app_icon(ui, r.cut_left(24.0).center(24.0, 24.0), &app.id);
        r.cut_left(12.0);
        r.cut_right(12.0);
        let w = ui.p.measure(&why, 12.0, 400).ceil() + 1.0;
        ui.right(&why, r.cut_right(w), 12.0, 400, c.dim);
        r.cut_right(8.0);
        ui.text(&app.name, r, 13.0, 400, c.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let app = |name: &str, since| App { id: name.to_lowercase(), name: name.into(), since, ..Default::default() };
        st.apps = [("Zoom", 5), ("Çizim", 9), ("Cihazlar", 0), ("7-Zip", 7), ("Audacity", 5)].map(|(n, s)| app(n, s)).into();
        st
    }
    fn names(st: &State) -> Vec<&str> {
        st.apps.iter().map(|a| a.name.as_str()).collect()
    }
    #[test]
    fn they_come_in_the_order_that_was_chosen() {
        let mut st = state();
        st.order_apps();
        assert_eq!(names(&st), ["7-Zip", "Audacity", "Cihazlar", "Çizim", "Zoom"]);
        st.cfg.search.apps_by = AppsBy::New;
        st.order_apps();
        assert_eq!(names(&st), ["Çizim", "7-Zip", "Audacity", "Zoom", "Cihazlar"]);
        let day = st.today();
        for (back, app, secs) in [(0, "zoom", 60), (29, "cihazlar", 600), (30, "7-zip", 9000)] {
            st.screen.add(day.add(-back), app, secs);
        }
        st.cfg.search.apps_by = AppsBy::Used;
        st.order_apps();
        assert_eq!(names(&st), ["Cihazlar", "Zoom", "7-Zip", "Audacity", "Çizim"], "what is longer ago than thirty days does not count");
    }
    #[test]
    fn a_list_says_why() {
        let mut st = state();
        assert_eq!(height(&st), HEAD + TILE);
        st.cfg.search.apps_view = AppsView::List;
        assert_eq!(height(&st), HEAD + 5.0 * LISTED);
        let (now, day) = (utc(&st), st.today());
        st.screen.add(day, "zoom", 3 * 3600 + 120);
        (st.apps[0].since, st.apps[1].since, st.apps[2].since, st.apps[3].since) = (now - 3 * 86400 - 60, now - 7200, 0, Date::new(2025, 11, 5).at(600));
        let mut why = |by| {
            st.cfg.search.apps_by = by;
            let used = st.used_lately();
            st.apps[..4].iter().map(|a| reason(&st, &used, a)).collect::<Vec<_>>()
        };
        assert_eq!(why(AppsBy::Name), ["", "", "", ""]);
        assert_eq!(why(AppsBy::Used), ["3h 2m", "", "", ""]);
        assert_eq!(why(AppsBy::New), ["3 days", "2 h", "", "November 2025"]);
        st.cfg.search.all_apps = false;
        assert_eq!(height(&st), 0.0);
    }
}
