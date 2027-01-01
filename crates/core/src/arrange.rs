//! How the islands are arranged on the screen as a whole: ready-made ways, what bringing one somewhere means, and the way back.

use crate::config::{Config, Edge, Island, Stand};
use crate::dock::{Dock, Row};
use std::collections::{BTreeMap, BTreeSet};

/// Everything in the settings that says where the islands are, and nothing else.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrangement {
    edge: Edge,
    order: Vec<Island>,
    stands: BTreeMap<Island, Stand>,
    without: BTreeMap<String, BTreeSet<Island>>,
    dock: (bool, Edge, Vec<Island>, BTreeMap<Island, Stand>),
}

/// What letting go of an island somewhere means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drop {
    /// See `Config::put`.
    At(Row, Option<Island>, Stand),
    /// It is not to be seen.
    Off,
}

/// A screen that has islands of its own: its place, and the places of all screens there are.
pub type Own<'a> = Option<(&'a str, &'a [String])>;

impl Config {
    pub fn arrangement(&self) -> Arrangement {
        let (b, d) = (&self.bar, &self.dock);
        Arrangement {
            edge: b.edge,
            order: b.order.clone(),
            stands: b.stands.clone(),
            without: b.without.clone(),
            dock: (d.on, d.edge, d.order.clone(), d.stands.clone()),
        }
    }
    pub fn arrange(&mut self, a: Arrangement) {
        let pill = |c: &Config| c.row_of(Island::Pill).map(|r| (r, c.edge(r), c.stand(r, Island::Pill)));
        let was = pill(self);
        let (b, d) = (&mut self.bar, &mut self.dock);
        (b.edge, b.order, b.stands, b.without) = (a.edge, a.order, a.stands, a.without);
        (d.on, d.edge, d.order, d.stands) = a.dock;
        if pill(self) != was {
            // Where it was held is no place for it any more.
            self.bar.locked_at.clear();
        }
    }
    /// An island is let go of. Where each screen has its own, that is about this one only.
    pub fn bring(&mut self, i: Island, to: Drop, own: Own) {
        match (to, own) {
            (Drop::At(row, next, stand), _) => {
                if row == Row::Dock && !self.dock.on {
                    // The first one makes the dock.
                    self.dock.order = vec![i];
                    self.switch_dock(true);
                }
                let new = !self.bar.order.contains(&i);
                self.put(i, row, next, stand);
                if let Some((place, all)) = own {
                    if new {
                        for other in all.iter().filter(|p| *p != place) {
                            self.bar.without.entry(other.clone()).or_default().insert(i);
                        }
                    }
                    self.bar.show_on(place, i, true, all);
                }
            }
            (Drop::Off, Some((place, all))) => self.bar.show_on(place, i, false, all),
            (Drop::Off, None) if !i.fixed() => self.bar.order.retain(|o| *o != i),
            (Drop::Off, None) => {}
        }
    }
    /// The dock goes with the last of its islands. Not while one is still on the pointer: it may come back.
    pub fn settle(&mut self) {
        if self.dock.on && self.line(Row::Dock).is_empty() {
            let usual = Dock::default();
            (self.dock.on, self.dock.order, self.dock.stands) = (false, usual.order, usual.stands);
        }
    }
}

/// An arrangement to begin with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ready {
    /// All of them in one row, wherever the bar is.
    OneBar,
    /// The bar at the top, with the clock, the agents and the button for the desktop in the corner, and the apps at the bottom.
    BarAndDock,
    /// At the bottom, with the apps in the middle, and the clock and the button for the desktop in the corner.
    LikeTaskbar,
}
impl Ready {
    pub const ALL: [Ready; 3] = [Ready::OneBar, Ready::BarAndDock, Ready::LikeTaskbar];

    pub fn apply(self, c: &mut Config) {
        c.bar.stands.clear();
        c.bar.locked_at.clear();
        c.switch_dock(false);
        match self {
            Ready::OneBar => {}
            Ready::BarAndDock => {
                (c.bar.edge, c.dock.edge) = (Edge::Top, Edge::Bottom);
                let usual = Config::default();
                c.bar.stands = usual.bar.stands.into_iter().filter(|(i, _)| c.bar.order.contains(i)).collect();
                (c.dock.order, c.dock.stands) = (usual.dock.order, usual.dock.stands);
                c.switch_dock(true);
            }
            Ready::LikeTaskbar => {
                use Island::*;
                c.bar.edge = Edge::Bottom;
                if !c.bar.order.contains(&ShowDesktop) {
                    c.bar.order.push(ShowDesktop);
                }
                let stand = |i: &Island| match i {
                    Pill | Apps => Stand::Row,
                    Tray | Status | ShowDesktop => Stand::End,
                    _ => Stand::Start,
                };
                c.bar.stands = c.bar.order.iter().map(|i| (*i, stand(i))).collect();
                // The others keep the order they are in.
                let last = [Pill, Apps, Tray, Status, ShowDesktop];
                c.bar.order.sort_by_key(|i| last.iter().position(|l| l == i).map_or(0, |n| n + 1));
            }
        }
    }
    /// Are they arranged like that?
    pub fn is(self, c: &Config) -> bool {
        let mut then = c.clone();
        self.apply(&mut then);
        let seen = |c: &Config| Row::ALL.map(|r| (c.line(r).into_iter().map(|i| (i, c.stand(r, i))).collect::<Vec<_>>(), c.edge(r)));
        seen(c) == seen(&then)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Island::*;

    fn top() -> Config {
        Config::parse("[bar]\nedge = 'top'\nicon_size = 24.0\norder = ['disk', 'status', 'tray', 'pill', 'apps', 'cpu']\n[bar.stands]\ndisk = 'end'")
    }

    #[test]
    fn ready_made_ones_are_what_they_say() {
        let mut c = top();
        assert!(!Ready::ALL.iter().any(|r| r.is(&c)), "one stands apart, so it is somebody's own");
        Ready::OneBar.apply(&mut c);
        assert_eq!((c.edge(Row::Bar), c.line(Row::Bar), c.dock.on), (Edge::Top, vec![Disk, Status, Tray, Pill, Apps, Cpu], false));
        assert!(c.line(Row::Bar).iter().all(|i| c.stand(Row::Bar, *i) == Stand::Row));

        Ready::BarAndDock.apply(&mut c);
        assert_eq!((c.edge(Row::Bar), c.line(Row::Bar)), (Edge::Top, vec![Disk, Tray, Pill, Cpu, Status]));
        assert_eq!((c.edge(Row::Dock), c.line(Row::Dock)), (Edge::Bottom, vec![Apps]));

        Ready::LikeTaskbar.apply(&mut c);
        assert_eq!((c.edge(Row::Bar), c.dock.on), (Edge::Bottom, false));
        assert_eq!(c.line(Row::Bar), [Disk, Cpu, Pill, Apps, Tray, Status, ShowDesktop]);
        assert_eq!(c.line(Row::Bar).into_iter().map(|i| c.stand(Row::Bar, i)).collect::<Vec<_>>(), [Stand::Start, Stand::Start, Stand::Row, Stand::Row, Stand::End, Stand::End, Stand::End]);
        assert!(c.start_first(), "Start is on the left of the apps, as there");
    }
    #[test]
    fn each_is_told_from_the_others() {
        for r in Ready::ALL {
            // Whatever it was before, and as often as it is chosen.
            for before in Ready::ALL {
                let mut c = top();
                before.apply(&mut c);
                r.apply(&mut c);
                let once = c.clone();
                r.apply(&mut c);
                assert_eq!(c, once, "{r:?}");
                assert_eq!(Ready::ALL.map(|x| x.is(&c)), Ready::ALL.map(|x| x == r), "{r:?} after {before:?}");
                assert_eq!(c.bar.icon_size, 24.0, "the rest of the settings is not touched");
                assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            }
        }
        // Where a dock would be says nothing while there is none.
        let mut c = Config::default();
        assert!(Ready::BarAndDock.is(&c), "what it comes with is one of them");
        Ready::OneBar.apply(&mut c);
        c.dock.edge = Edge::Left;
        assert!(Ready::OneBar.is(&c));
        // One step away from it, it is somebody's own.
        Ready::BarAndDock.apply(&mut c);
        c.put(Cpu, Row::Dock, None, Stand::Row);
        assert!(!Ready::ALL.iter().any(|r| r.is(&c)));
    }
    #[test]
    fn the_way_back_is_about_places_only() {
        let was = top();
        let mut c = was.clone();
        Ready::BarAndDock.apply(&mut c);
        c.bring(Memory, Drop::At(Row::Dock, None, Stand::End), None);
        c.bar.icon_size = 30.0;
        c.dock.hide = crate::config::Hide::Always;
        c.bar.locked_at.insert("a".into(), 40.0);
        c.arrange(was.arrangement());
        assert_eq!(c.arrangement(), was.arrangement());
        assert_eq!(c.bar.locked_at.len(), 1, "the pill did not move");
        c.bring(Pill, Drop::At(Row::Dock, None, Stand::Row), None);
        c.bar.locked_at.insert("a".into(), 40.0);
        c.arrange(was.arrangement());
        assert!(c.bar.locked_at.is_empty());
        assert_eq!((c.bar.icon_size, c.dock.hide), (30.0, crate::config::Hide::Always));
    }
    #[test]
    fn the_first_one_makes_the_dock_and_the_last_one_takes_it_along() {
        let mut c = top();
        c.bring(Cpu, Drop::At(Row::Dock, None, Stand::Row), None);
        assert_eq!((c.dock.on, c.line(Row::Dock)), (true, vec![Cpu]), "only what was brought there");
        c.bring(Github, Drop::At(Row::Dock, Some(Cpu), Stand::Row), None);
        assert_eq!(c.line(Row::Dock), [Github, Cpu]);
        c.bring(Github, Drop::Off, None);
        c.settle();
        assert_eq!((c.line(Row::Dock), c.row_of(Github)), (vec![Cpu], None));
        c.bring(Cpu, Drop::At(Row::Bar, None, Stand::Row), None);
        assert!(c.dock.on, "it could still be brought back");
        c.settle();
        assert!(!c.dock.on);
        // Switched on again it is not empty.
        c.switch_dock(true);
        assert_eq!(c.line(Row::Dock), [Apps]);
    }
    #[test]
    fn some_have_to_stay() {
        let mut c = top();
        for i in [Pill, Apps, Status, Disk] {
            c.bring(i, Drop::Off, None);
        }
        assert_eq!(c.line(Row::Bar), [Status, Tray, Pill, Apps, Cpu]);
    }
    #[test]
    fn a_screen_with_its_own_changes_alone() {
        let all = ["a".to_string(), "b".into()];
        let on = |c: &Config, place: &str, i: Island| c.bar.order.contains(&i) && c.bar.without.get(place).is_none_or(|w| !w.contains(&i));
        let mut c = top();
        c.bar.per_screen = true;
        c.bring(Github, Drop::At(Row::Bar, None, Stand::Row), Some(("b", &all)));
        assert_eq!((on(&c, "a", Github), on(&c, "b", Github)), (false, true), "new on this one only");
        c.bring(Disk, Drop::Off, Some(("a", &all)));
        assert_eq!((on(&c, "a", Disk), on(&c, "b", Disk)), (false, true));
        // One that is on the other already comes to this one as well.
        c.bring(Disk, Drop::At(Row::Bar, Some(Status), Stand::Row), Some(("a", &all)));
        assert_eq!((on(&c, "a", Disk), on(&c, "b", Disk)), (true, true));
        // The apps have to be on one of them.
        for place in ["a", "b"] {
            c.bring(Apps, Drop::Off, Some((place, &all)));
        }
        assert_eq!((on(&c, "a", Apps), on(&c, "b", Apps)), (false, true));
    }
}
