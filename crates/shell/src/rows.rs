//! The two rows of islands on a screen: the bar, and the dock at another edge. Each is an `Overlay` of its own that knows
//! nothing of the other. Here is what has to be known of both.
use crate::layout::bar_depth;
use crate::overlay::{apart, panel_owner};
use crate::state::{State, What};
use crate::ui::Ctx;
pub use smooth_core::dock::Row;
use smooth_core::config::{Edge, Island};
use smooth_core::{rect, Rect};

/// Whether a row has any island on that screen.
fn filled(st: &State, monitor: isize, row: Row) -> bool {
    st.cfg.line(row).into_iter().any(|i| st.shows_on(monitor, i))
}
/// Whether a row is there on that screen. The bar always is, also with nothing on it.
pub fn there(st: &State, monitor: isize, row: Row) -> bool {
    row == Row::Bar || filled(st, monitor, row)
}
/// The island that something belongs to, if it belongs to one.
pub fn owner(st: &State, w: &What) -> Option<Island> {
    match w {
        What::Widget(i) => Some(*i),
        What::Weather => Some(Island::Status),
        What::Windows(_) => Some(Island::Apps),
        What::Start if apart(st, w) => Some(Island::Apps),
        w => panel_owner(w),
    }
}
/// The row a panel opens at. What stands in the middle of the screen is with the bar.
pub fn of(st: &State, monitor: isize, w: &What) -> Row {
    let place = |i: Island| st.cfg.row_of(i).filter(|_| st.shows_on(monitor, i));
    // Their panel is also for those without their island. It is with the pill then.
    let agents = *w == What::Widget(Island::Agents) && place(Island::Agents).is_none();
    let owner = if agents { Some(Island::Pill) } else { owner(st, w) };
    let row = owner.and_then(|i| st.cfg.row_of(i)).unwrap_or(Row::Bar);
    if there(st, monitor, row) { row } else { Row::Bar }
}
/// The row that shows what is dragged across the screen: only one of them, and the one most of it comes from.
pub fn carrier(st: &State, monitor: isize) -> Row {
    of(st, monitor, &What::Windows(String::new()))
}

/// The edge that belongs to the other row, if there is one on this screen.
pub fn other(st: &State, ctx: Ctx) -> Option<Edge> {
    let row = if ctx.row == Row::Bar { Row::Dock } else { Row::Bar };
    filled(st, ctx.monitor, row).then(|| st.cfg.edge(row)).filter(|e| *e != st.cfg.edge(ctx.row))
}
/// What the other row leaves of the screen.
pub fn free(st: &State, ctx: Ctx) -> Rect {
    let of = |row| st.cfg.row_size(row).factor();
    let d = bar_depth(st) * of(if ctx.row == Row::Bar { Row::Dock } else { Row::Bar }) / of(ctx.row);
    let (w, h) = (ctx.w, ctx.h);
    match other(st, ctx) {
        None => rect(0.0, 0.0, w, h),
        Some(Edge::Bottom) => rect(0.0, 0.0, w, h - d),
        Some(Edge::Top) => rect(0.0, d, w, h - d),
        Some(Edge::Left) => rect(d, 0.0, w - d, h),
        Some(Edge::Right) => rect(0.0, 0.0, w - d, h),
    }
}
/// A screen only as large as what the other row leaves, for how large a panel may get.
pub fn inner(st: &State, ctx: Ctx) -> Ctx {
    let r = free(st, ctx);
    Ctx { w: r.w, h: r.h, ..ctx }
}
/// From where to where along its edge a row may reach. The corners are for the bar, so the dock ends at it.
pub fn reach(st: &State, ctx: Ctx) -> (f32, f32) {
    let (edge, r) = (st.cfg.edge(ctx.row), if ctx.row == Row::Dock { free(st, ctx) } else { rect(0.0, 0.0, ctx.w, ctx.h) });
    let (from, len) = (edge.turn((r.x, r.y)).0, edge.turn((r.w, r.h)).0);
    (from, from + len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{above, at, islands, popover, GAP, MARGIN};
    use crate::overlay::grows_from;
    use crate::state::Quick;
    use crate::views::size;
    use smooth_compose::Gfx;
    use smooth_core::config::{Size, Stand};
    use Island::*;

    const SCREENS: [(f32, f32); 6] = [(1920.0, 1080.0), (3840.0, 2160.0), (1280.0, 720.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1080.0)];
    fn state(bar: Edge, dock: Option<Edge>) -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(crate::state::one_bar(), look);
        st.cfg.bar.edge = bar;
        if let Some(e) = dock {
            st.cfg.dock.edge = e;
            st.cfg.switch_dock(true);
        }
        st.tasks = (0..9).map(|n| smooth_core::tasks::Task { id: format!("app{n}"), ..Default::default() }).collect();
        st
    }
    fn ctx(row: Row, (w, h): (f32, f32)) -> Ctx {
        Ctx { apps: 0, monitor: 0, row, w, h }
    }
    fn apart_by(a: Rect, b: Rect) -> f32 {
        (a.x - b.right()).max(b.x - a.right()).max(a.y - b.bottom()).max(b.y - a.bottom())
    }
    fn pairs() -> impl Iterator<Item = (Edge, Edge)> {
        Edge::ALL.iter().flat_map(|a| Edge::ALL.iter().filter(move |b| *b != a).map(|b| (*a, *b)))
    }

    #[test]
    fn without_a_dock_all_of_the_screen_is_for_the_bar() {
        for edge in Edge::ALL.iter().copied() {
            let st = state(edge, None);
            let c = ctx(Row::Bar, (1920.0, 1080.0));
            assert_eq!((other(&st, c), free(&st, c), inner(&st, c)), (None, rect(0.0, 0.0, 1920.0, 1080.0), c));
            assert_eq!(reach(&st, c), (0.0, edge.turn((1920.0, 1080.0)).0));
            assert!(there(&st, 0, Row::Bar) && !there(&st, 0, Row::Dock));
            for w in [What::Start, What::Home, What::Quick(Quick::Main), What::Windows("a".into()), What::Widget(Cpu), What::Find] {
                assert_eq!(of(&st, 0, &w), Row::Bar, "{w:?}");
            }
        }
    }
    #[test]
    fn the_two_rows_never_touch() {
        let sh = Gfx::fonts().unwrap();
        for (bar, dock) in pairs() {
            for screen in SCREENS {
                for s in [Size::Small, Size::Larger] {
                    let mut st = state(bar, Some(dock));
                    st.cfg.general.size = s;
                    // Some of them in every corner there is.
                    st.cfg.put(Cpu, Row::Bar, None, Stand::Start);
                    st.cfg.put(Memory, Row::Bar, None, Stand::End);
                    st.cfg.put(Disk, Row::Dock, None, Stand::Start);
                    st.cfg.put(ShowDesktop, Row::Dock, None, Stand::End);
                    let [a, b] = Row::ALL.map(|r| islands(&st, &sh, &mut ctx(r, screen), None));
                    let on = format!("bar {bar:?}, dock {dock:?} on {screen:?}: {a:?} {b:?}");
                    assert_eq!(b.iter().map(|i| i.0).collect::<Vec<_>>(), [Disk, Apps, ShowDesktop], "{on}");
                    assert!([Cpu, Status, Pill, Memory].iter().all(|i| a.iter().any(|p| p.0 == *i)), "{on}");
                    for (i, r) in a.iter().chain(&b) {
                        assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= screen.0 && r.bottom() <= screen.1, "{i:?} {on}");
                    }
                    for (i, r) in &a {
                        for (k, q) in &b {
                            assert!(apart_by(*r, *q) >= GAP, "{i:?} {k:?} {on}");
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn panels_open_at_what_they_belong_to_and_stay_off_the_other_row() {
        let sh = Gfx::fonts().unwrap();
        let all = [What::Start, What::Home, What::Clips, What::Quick(Quick::Main), What::Weather, What::Widget(Cpu), What::Windows("app1".into())];
        for (bar, dock) in pairs() {
            for screen in SCREENS {
                let mut st = state(bar, Some(dock));
                st.cfg.put(Cpu, Row::Dock, None, Stand::End);
                for w in &all {
                    let row = of(&st, 0, w);
                    let want = if matches!(w, What::Start | What::Windows(_) | What::Widget(_)) { Row::Dock } else { Row::Bar };
                    assert_eq!(row, want, "{w:?}");
                    let mut c = ctx(row, screen);
                    let own = islands(&st, &sh, &mut c, None);
                    let from = own.iter().find(|i| Some(i.0) == owner(&st, w)).unwrap_or_else(|| panic!("{w:?} {own:?}")).1;
                    let s = size(&st, &sh, c, w);
                    let r = match grows_from(&st, w) {
                        Some(i) => islands(&st, &sh, &mut c, Some((i, s))).into_iter().find(|p| p.0 == i).unwrap().1,
                        None if panel_owner(w).is_some() => popover(&st, c, from, s),
                        None => above(&st, c, from, s, 10.0),
                    };
                    let on = format!("{w:?}, bar {bar:?}, dock {dock:?} on {screen:?}: {r:?}");
                    assert!(r.x >= MARGIN && r.y >= MARGIN && r.right() <= screen.0 - MARGIN && r.bottom() <= screen.1 - MARGIN, "{on}");
                    let rest = islands(&st, &sh, &mut ctx(if row == Row::Bar { Row::Dock } else { Row::Bar }, screen), None);
                    for (i, q) in rest {
                        assert!(apart_by(r, q) > 0.0, "it lies on {i:?} {q:?}: {on}");
                    }
                    // Not at the other end of the screen: it begins at its own row.
                    let deep = st.cfg.edge(row).seat(screen, r).off;
                    assert!(deep <= bar_depth(&st) + 24.0, "{deep} {on}");
                }
                // A menu at the pointer, wherever that is.
                for (x, y) in [(3.0, 3.0), (screen.0 - 3.0, 3.0), (3.0, screen.1 - 3.0), (screen.0 / 2.0, screen.1 / 2.0), (screen.0 - 3.0, screen.1 - 3.0)] {
                    for row in Row::ALL {
                        let r = at(&st, ctx(row, screen), x, y, (240.0, 300.0));
                        assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= screen.0 && r.bottom() <= screen.1, "{row:?} {x} {y} {r:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn panels_are_in_order_whatever_size_they_have() {
        use crate::layout::{clear, start_at};
        use smooth_core::sizes::Fit;
        let sh = Gfx::fonts().unwrap();
        for (bar, dock) in pairs() {
            for (w, h) in SCREENS {
                for (own, docks, panels) in [(Size::Larger, Fit::Same, Fit::Normal), (Size::Small, Fit::Larger, Fit::Larger), (Size::Larger, Fit::Small, Fit::Small), (Size::Normal, Fit::Same, Fit::Same)] {
                    let mut st = state(bar, Some(dock));
                    (st.cfg.general.size, st.cfg.sizes.dock, st.cfg.sizes.panels) = (own, docks, panels);
                    st.cfg.bar.floating_panels = true;
                    // On a real screen of 100%. Each row has units of its own.
                    let of = |row| { let k = st.cfg.row_size(row).factor(); ctx(row, (w / k, h / k)) };
                    let on = format!("bar {bar:?}, dock {dock:?}, {own:?} {docks:?} {panels:?} on {w}x{h}");
                    let whole = |r: Rect, c: Ctx| r.x >= MARGIN && r.y >= MARGIN && r.right() <= c.w - MARGIN + 0.01 && r.bottom() <= c.h - MARGIN + 0.01;
                    // Start stands in the middle, wherever its button is.
                    let c = of(Row::Dock);
                    let start = popover(&st, c, start_at(&st, c, dock.place((c.w, c.h), smooth_core::layout::Seat { at: 300.0, len: 40.0, off: 10.0, deep: 40.0 })), size(&st, &sh, c, &What::Start));
                    let along = |r: Rect| dock.turn(r.center_point()).0;
                    let free = free(&st, c);
                    // Beside a bar it goes as far to the middle as that leaves it.
                    let middle = along(rect(0.0, 0.0, c.w, c.h));
                    assert!(whole(start, c), "{start:?} {on}");
                    assert!((along(start) - middle).abs() < 1.0 || dock.turn((start.w, start.h)).0 > dock.turn((free.w, free.h)).0 - bar_depth(&st) * 4.0, "{start:?} {on}");
                    // All panels of the bar begin at the same distance from it.
                    let c = of(Row::Bar);
                    let corner = bar.place((c.w, c.h), smooth_core::layout::Seat { at: 20.0, len: 40.0, off: 8.0, deep: 40.0 });
                    let quick = popover(&st, c, corner, size(&st, &sh, c, &What::Quick(Quick::Main)));
                    let agents = above(&st, c, corner, size(&st, &sh, c, &What::Widget(Agents)), clear(&st, c) + 3.0);
                    assert!(whole(quick, c) && whole(agents, c), "{quick:?} {agents:?} {on}");
                    let off = |r: Rect| bar.seat((c.w, c.h), r).off;
                    assert!((off(quick) - off(agents)).abs() < 1.0, "{} {} {on}", off(quick), off(agents));
                }
            }
        }
    }
    #[test]
    fn panels_at_an_end_of_the_screen_share_its_edge() {
        use crate::layout::lined;
        for edge in Edge::ALL.iter().copied() {
            let mut st = state(edge, None);
            let c = ctx(Row::Bar, (1920.0, 1080.0));
            let long = edge.turn((c.w, c.h)).0;
            let seat = |at: f32| edge.place((c.w, c.h), smooth_core::layout::Seat { at, len: 90.0, off: 8.0, deep: 40.0 });
            let places = [(Cpu, seat(8.0)), (Memory, seat(300.0)), (Status, seat(long - 220.0)), (Agents, seat(long - 98.0))];
            for (i, to) in [(Cpu, Stand::Start), (Memory, Stand::Row), (Status, Stand::End), (Agents, Stand::End)] {
                st.cfg.put(i, Row::Bar, None, to);
            }
            let at = |n: usize| edge.turn(lined(&st, c, &places, places[n].1).center_point()).0;
            assert_eq!([at(0), at(1), at(2), at(3)], [0.0, 345.0, long, long], "{edge:?}");
            let ends = |w: f32, n: usize| { let r = popover(&st, c, lined(&st, c, &places, places[n].1), edge.turn((w, 300.0))); edge.turn((r.right(), r.bottom())).0 };
            assert_eq!(ends(360.0, 2), ends(400.0, 3), "{edge:?}");
        }
    }
    #[test]
    fn start_opens_at_its_button_for_those_who_want_that() {
        use crate::layout::start_at;
        let mut st = state(Edge::Top, Some(Edge::Bottom));
        let (c, button) = (ctx(Row::Dock, (1920.0, 1080.0)), rect(700.0, 1030.0, 40.0, 40.0));
        assert_eq!(start_at(&st, c, button).cx(), 960.0);
        // Apps in a corner have it there as well.
        st.cfg.set_stand(Row::Dock, Apps, Stand::Start);
        assert_eq!(start_at(&st, c, button), button);
        st.cfg.set_stand(Row::Dock, Apps, Stand::Row);
        st.cfg.bar.start_at_button = true;
        assert_eq!(start_at(&st, c, button), button);
    }
    #[test]
    fn a_dock_is_only_where_it_has_something_to_show() {
        let mut st = state(Edge::Top, Some(Edge::Bottom));
        st.places = vec![(0, "one".into()), (1, "two".into())];
        (st.cfg.bar.all_screens, st.cfg.bar.per_screen) = (true, true);
        assert!([0, 1].iter().all(|m| there(&st, *m, Row::Dock)));
        st.cfg.bar.show_on("two", Apps, false, &["one".into(), "two".into()]);
        assert_eq!([0, 1].map(|m| there(&st, m, Row::Dock)), [true, false]);
        // There, the bar shows what would be with the dock, and has the screen to itself.
        assert_eq!([0, 1].map(|m| carrier(&st, m)), [Row::Dock, Row::Bar]);
        assert_eq!(other(&st, Ctx { monitor: 1, ..ctx(Row::Bar, (1920.0, 1080.0)) }), None);
        for i in st.cfg.line(Row::Dock) {
            st.cfg.put(i, Row::Bar, None, Stand::Row);
        }
        assert!([0, 1].iter().all(|m| !there(&st, *m, Row::Dock) && there(&st, *m, Row::Bar)));
    }
    /// What is for the bar alone to say, a row has to be asked. Code that comes from Smooth Desktop knows one row only.
    #[test]
    fn nobody_asks_the_bar_what_depends_on_the_row() {
        let files = [("layout", include_str!("layout.rs")), ("overlay", include_str!("overlay.rs")), ("surface", include_str!("surface.rs")), ("bar", include_str!("views/bar.rs")), ("input", include_str!("input.rs")), ("app", include_str!("app.rs")), ("acts", include_str!("acts.rs")), ("state", include_str!("state.rs"))];
        for (name, text) in files {
            let code = text.split("#[cfg(test)]\nmod tests").next().unwrap().split("#[cfg(test)]\r\nmod tests").next().unwrap();
            for (n, line) in code.lines().enumerate() {
                let bad = ["cfg.bar.in_line()", "cfg.bar.stand(", "cfg.bar.hide", "cfg.bar.floats()", "cfg.bar.start_left()", "cfg.bar.reserve_space", "cfg.bar.edge."].iter().find(|b| line.replace("cfg.bar.hidden_apps", "").contains(**b));
                assert!(bad.is_none(), "{name}.rs:{}: {}", n + 1, line.trim());
            }
        }
    }
}
