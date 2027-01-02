//! A second row of islands, the dock, at another edge of the screen than the bar.
//!
//! `Bar::order` goes on naming every island there is. So with the dock switched off all of them are back where they were,
//! and a version that knows no dock shows a whole bar.

use crate::config::{Agents, Config, Edge, Hide, Island, Stand};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    Bar,
    Dock,
}
impl Row {
    pub const ALL: [Row; 2] = [Row::Bar, Row::Dock];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dock {
    pub on: bool,
    pub edge: Edge,
    /// What stands there, from its start to its end. An island that is switched off keeps its place.
    pub order: Vec<Island>,
    /// See `Bar::stands`.
    pub stands: BTreeMap<Island, Stand>,
    pub hide: Hide,
    /// See `Bar::hide_apart`. On a screen that burns in, the dock is as still as the bar.
    pub hide_apart: bool,
    pub hides: BTreeMap<String, Hide>,
    /// Only while it never hides.
    pub reserve_space: bool,
}
impl Default for Dock {
    fn default() -> Self {
        Self { on: true, edge: Edge::Bottom, order: vec![Island::Apps], stands: BTreeMap::new(), hide: Hide::Covered, hide_apart: false, hides: BTreeMap::new(), reserve_space: true }
    }
}

impl Config {
    /// Does anybody want to know what the agents are up to? Those who have their island do, also without them in the pill.
    pub fn hears_agents(&self) -> bool {
        self.alerts.agents != Agents::Off || self.row_of(Island::Agents).is_some()
    }
    /// Where an island stands. `None`: it is switched off.
    pub fn row_of(&self, i: Island) -> Option<Row> {
        let row = if self.dock.on && self.dock.order.contains(&i) { Row::Dock } else { Row::Bar };
        self.bar.order.contains(&i).then_some(row)
    }
    fn parts(&self, row: Row) -> (&[Island], &BTreeMap<Island, Stand>) {
        match row {
            Row::Bar => (&self.bar.order, &self.bar.stands),
            Row::Dock => (&self.dock.order, &self.dock.stands),
        }
    }
    pub fn edge(&self, row: Row) -> Edge {
        match row {
            Row::Bar => self.bar.edge,
            Row::Dock => self.dock.edge,
        }
    }
    /// The edge the row of an island is at.
    pub fn edge_of(&self, i: Island) -> Edge {
        self.edge(self.row_of(i).unwrap_or(Row::Bar))
    }
    /// Is Start before the apps? It is on the side of the pill, and first where the pill is not in their row.
    pub fn start_first(&self) -> bool {
        let rows = (self.row_of(Island::Apps), self.row_of(Island::Pill));
        let line = self.line(rows.0.unwrap_or(Row::Bar));
        let at = |i| line.iter().position(|o| *o == i);
        (rows.0 != rows.1 || at(Island::Pill) < at(Island::Apps)) != self.bar.start_far
    }
    pub fn hide(&self, row: Row) -> Hide {
        match row {
            Row::Bar => self.bar.hide,
            Row::Dock => self.dock.hide,
        }
    }
    /// How a row hides on each screen that has a way of its own. With one bar for all of them there is only one way.
    fn apart(&self, row: Row) -> Option<&BTreeMap<String, Hide>> {
        let (apart, hides) = match row {
            Row::Bar => (self.bar.hide_apart, &self.bar.hides),
            Row::Dock => (self.dock.hide_apart, &self.dock.hides),
        };
        (apart && self.bar.all_screens).then_some(hides)
    }
    /// How a row hides on the screen at `place`.
    pub fn hide_on(&self, row: Row, place: &str) -> Hide {
        self.apart(row).and_then(|h| h.get(place)).copied().unwrap_or(self.hide(row))
    }
    /// Is that how this row hides on any screen?
    pub fn row_hides(&self, row: Row, how: Hide) -> bool {
        self.hide(row) == how || self.apart(row).is_some_and(|h| h.values().any(|h| *h == how))
    }
    /// Is that how any of the rows there are hides?
    pub fn hides(&self, how: Hide) -> bool {
        self.row_hides(Row::Bar, how) || self.dock.on && self.row_hides(Row::Dock, how)
    }
    /// How much wider an island is than what is in it. An upright row is as wide as it is.
    pub fn wider(&self, i: Island) -> f32 {
        if self.edge_of(i).upright() { 0.0 } else { self.bar.wider(i) }
    }
    /// As `Bar::stand`, for either row.
    pub fn stand(&self, row: Row, i: Island) -> Stand {
        let (order, stands) = self.parts(row);
        let last = || order.iter().rfind(|o| self.row_of(**o) == Some(row)) == Some(&i);
        stands.get(&i).copied().unwrap_or_else(|| if i == Island::ShowDesktop && last() { Stand::End } else { Stand::Row })
    }
    /// The islands of a row as they are seen, from its start to its end.
    pub fn line(&self, row: Row) -> Vec<Island> {
        let mut v = self.parts(row).0.to_vec();
        v.retain(|i| self.row_of(*i) == Some(row));
        v.sort_by_key(|i| rank(self.stand(row, *i)));
        v
    }
    /// Bring an island to a row, and switch it on if it was not: before `next`, or after all that stand where it is to stand.
    pub fn put(&mut self, i: Island, row: Row, next: Option<Island>, stand: Stand) {
        if i == Island::Pill && (self.row_of(i), self.stand(row, i)) != (Some(row), stand) {
            // Where it was held is no place for it any more.
            self.bar.locked_at.clear();
        }
        // Said now, as the last place says something about the button for the desktop.
        let desktop = self.line(row).contains(&Island::ShowDesktop).then(|| self.stand(row, Island::ShowDesktop));
        if !self.bar.order.contains(&i) {
            self.bar.order.push(i);
        }
        let (order, stands) = match row {
            Row::Bar => (&mut self.bar.order, &mut self.bar.stands),
            Row::Dock => (&mut self.dock.order, &mut self.dock.stands),
        };
        stands.extend(desktop.map(|s| (Island::ShowDesktop, s)));
        stands.insert(i, stand);
        let group = |o: &Island| rank(stands.get(o).copied().unwrap_or(Stand::Row));
        order.retain(|o| *o != i);
        order.sort_by_key(group);
        let at = next.and_then(|n| order.iter().position(|o| *o == n)).unwrap_or(order.len());
        order.insert(at, i);
        if row == Row::Bar {
            self.dock.order.retain(|o| *o != i);
        }
    }
    pub fn set_stand(&mut self, row: Row, i: Island, to: Stand) {
        match row {
            Row::Bar => self.bar.set_stand(i, to),
            Row::Dock => drop(self.dock.stands.insert(i, to)),
        }
    }
    /// One of them changes places with the next in its group.
    pub fn swap(&mut self, row: Row, a: Island, b: Island) {
        if row == Row::Bar {
            return self.bar.swap(a, b);
        }
        // Said now, as the last place says something about the button for the desktop.
        for i in [a, b] {
            let stand = self.stand(row, i);
            self.dock.stands.insert(i, stand);
        }
        let at = |i| self.dock.order.iter().position(|o| *o == i);
        if let (Some(x), Some(y)) = (at(a), at(b)) {
            self.dock.order.swap(x, y);
        }
    }
    /// Those next to an island that stand where it does.
    pub fn beside(&self, row: Row, i: Island) -> [Option<Island>; 2] {
        let (line, stand) = (self.line(row), self.stand(row, i));
        let at = line.iter().position(|o| *o == i);
        [-1, 1].map(|by| at.and_then(|n| line.get(n.checked_add_signed(by)?)).copied().filter(|o| self.stand(row, *o) == stand))
    }
    /// Without the dock its islands are back on the bar, where they were.
    pub fn switch_dock(&mut self, on: bool) {
        self.dock.on = on;
        if on && self.line(Row::Dock).is_empty() {
            self.dock.order = Dock::default().order;
        }
        self.repair_dock();
    }
    /// If the other row is there, the two change places.
    pub fn set_edge(&mut self, row: Row, to: Edge) {
        let was = self.edge(row);
        let (this, other) = match row {
            Row::Bar => (&mut self.bar.edge, &mut self.dock.edge),
            Row::Dock => (&mut self.dock.edge, &mut self.bar.edge),
        };
        *this = to;
        if self.dock.on && *other == to {
            *other = was;
        }
    }
    /// How far maximised windows stay away from each edge of the screen at `place`. `depth`: what a row and the gap to it need. `shown`:
    /// whether an island is there on that screen.
    pub fn kept_free(&self, place: &str, depth: f32, shown: impl Fn(Island) -> bool) -> [(Edge, f32); 4] {
        let gap = if self.bar.gap_around { f32::from(self.bar.work_area_gap) } else { 0.0 };
        let taken = |row: Row| match row {
            // Alone, the bar is there even with nothing on it.
            Row::Bar => self.bar.reserve_space && self.hide_on(row, place) == Hide::Never && (!self.dock.on || self.line(row).into_iter().any(&shown)),
            Row::Dock => self.dock.reserve_space && self.hide_on(row, place) == Hide::Never && self.line(row).into_iter().any(&shown),
        };
        [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right].map(|e| (e, if Row::ALL.into_iter().any(|r| self.edge(r) == e && taken(r)) { depth } else { gap }))
    }
    pub(crate) fn repair_dock(&mut self) {
        let mut seen = HashSet::new();
        self.dock.order.retain(|i| seen.insert(*i));
        if self.dock.on && self.dock.edge == self.bar.edge {
            self.dock.edge = match self.bar.edge {
                Edge::Bottom => Edge::Top,
                Edge::Top => Edge::Bottom,
                Edge::Left => Edge::Right,
                Edge::Right => Edge::Left,
            };
        }
    }
}
fn rank(s: Stand) -> u8 {
    match s {
        Stand::Start => 0,
        Stand::Row => 1,
        Stand::End => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Island::*;

    const FILE: &str = "[bar]\nedge = 'top'\nhide = 'never'\norder = ['apps', 'status', 'pill', 'cpu', 'disk']\n[bar.stands]\ndisk = 'end'\n";
    fn with_dock() -> Config {
        let mut c = Config::parse(FILE);
        c.switch_dock(true);
        c.dock.hide = Hide::Never;
        c
    }
    /// What holds however somebody arranges them.
    fn sound(c: &Config) {
        let (bar, dock) = (c.line(Row::Bar), c.line(Row::Dock));
        assert!(bar.iter().all(|i| !dock.contains(i)), "in one place only: {bar:?} {dock:?}");
        assert_eq!(bar.iter().chain(&dock).collect::<HashSet<_>>(), c.bar.order.iter().collect(), "none is lost");
        assert_eq!(bar.len() + dock.len(), c.bar.order.len(), "none is there twice");
        for i in [Pill, Status, Apps] {
            assert!(c.row_of(i).is_some());
        }
        assert!(!c.dock.on || c.edge(Row::Bar) != c.edge(Row::Dock));
        assert_eq!(&Config::parse(&toml::to_string_pretty(c).unwrap()), c, "it is written down and read again");
    }

    #[test]
    fn their_island_is_reason_enough_to_listen_to_the_agents() {
        let mut c = Config::parse(FILE);
        c.alerts.agents = crate::config::Agents::Off;
        assert!(!c.hears_agents());
        c.bar.order.push(Island::Agents);
        assert!(c.hears_agents());
        (c.dock.on, c.dock.order) = (true, vec![Island::Agents]);
        assert!(c.hears_agents());
        c.bar.order.retain(|i| *i != Island::Agents);
        assert!(!c.hears_agents(), "it is off, wherever it was");
        c.alerts.agents = crate::config::Agents::Needed;
        assert!(c.hears_agents());
    }
    #[test]
    fn who_has_no_dock_notices_nothing() {
        let c = Config::parse(FILE);
        assert!(!c.dock.on);
        assert_eq!((c.line(Row::Bar), c.line(Row::Dock)), (c.bar.in_line(), vec![]));
        assert_eq!((c.row_of(Apps), c.row_of(Cpu), c.row_of(Github)), (Some(Row::Bar), Some(Row::Bar), None));
        sound(&c);
    }
    #[test]
    fn the_apps_go_down_and_come_back() {
        let was = Config::parse(FILE);
        let mut c = with_dock();
        assert_eq!((c.edge(Row::Bar), c.line(Row::Bar)), (Edge::Top, vec![Status, Pill, Cpu, Disk]));
        assert_eq!((c.edge(Row::Dock), c.line(Row::Dock)), (Edge::Bottom, vec![Apps]));
        sound(&c);
        // Whatever is done there, on the bar each has kept its place.
        c.put(Cpu, Row::Dock, Some(Apps), Stand::Start);
        c.put(Apps, Row::Dock, None, Stand::End);
        assert_eq!((c.line(Row::Dock), c.line(Row::Bar)), (vec![Cpu, Apps], vec![Status, Pill, Disk]));
        sound(&c);
        c.switch_dock(false);
        assert_eq!((c.line(Row::Bar), &c.bar), (was.line(Row::Bar), &was.bar));
    }
    #[test]
    fn an_island_stands_where_it_is_put() {
        let mut c = with_dock();
        c.put(Cpu, Row::Dock, None, Stand::Row);
        c.put(Pill, Row::Dock, Some(Cpu), Stand::Row);
        assert_eq!((c.line(Row::Dock), c.row_of(Pill)), (vec![Apps, Pill, Cpu], Some(Row::Dock)));
        // Up again, and to another place than before.
        c.put(Cpu, Row::Bar, Some(Status), Stand::Row);
        assert_eq!((c.line(Row::Bar), c.line(Row::Dock)), (vec![Cpu, Status, Disk], vec![Apps, Pill]));
        c.put(Cpu, Row::Bar, None, Stand::Row);
        assert_eq!(c.line(Row::Bar), [Status, Cpu, Disk], "in the row, before those at the end");
        c.put(Cpu, Row::Bar, None, Stand::End);
        assert_eq!((c.line(Row::Bar), c.stand(Row::Bar, Cpu)), (vec![Status, Disk, Cpu], Stand::End));
        // One that was switched off.
        c.put(Github, Row::Dock, Some(Apps), Stand::Row);
        assert_eq!(c.line(Row::Dock), [Github, Apps, Pill]);
        c.put(Memory, Row::Bar, Some(Status), Stand::Start);
        assert_eq!(c.line(Row::Bar), [Memory, Status, Disk, Cpu]);
        // Beside itself, and beside one of the other row: nothing is lost.
        c.put(Apps, Row::Dock, Some(Apps), Stand::Row);
        c.put(Status, Row::Bar, Some(Pill), Stand::Row);
        sound(&c);
    }
    #[test]
    fn next_to_one_that_stands_apart_it_is_still_one_of_the_row() {
        let start = Config::parse("[bar]\nedge = 'top'\norder = ['disk', 'status', 'pill', 'apps', 'memory']\n[bar.stands]\ndisk = 'end'\nmemory = 'start'");
        let with = |next| {
            let mut c = start.clone();
            c.put(Cpu, Row::Bar, Some(next), Stand::Row);
            sound(&c);
            c.line(Row::Bar)
        };
        assert_eq!(with(Disk), [Memory, Status, Pill, Apps, Cpu, Disk]);
        assert_eq!(with(Memory), [Memory, Cpu, Status, Pill, Apps, Disk]);
        assert_eq!(with(Pill), [Memory, Status, Cpu, Pill, Apps, Disk]);
    }
    #[test]
    fn a_place_at_one_row_says_nothing_about_the_other() {
        let mut c = with_dock();
        c.put(Disk, Row::Dock, None, Stand::Start);
        assert_eq!((c.stand(Row::Dock, Disk), c.stand(Row::Bar, Disk), c.line(Row::Dock)), (Stand::Start, Stand::End, vec![Disk, Apps]));
        // The button for the desktop goes to the corner of whichever row it ends.
        c.put(ShowDesktop, Row::Bar, None, Stand::Row);
        assert_eq!(c.stand(Row::Bar, ShowDesktop), Stand::Row);
        let c = Config::parse("[dock]\non = true\norder = ['apps', 'show-desktop']\n[bar]\nedge = 'top'\norder = ['show-desktop', 'status', 'pill', 'apps']");
        assert_eq!((c.stand(Row::Dock, ShowDesktop), c.stand(Row::Bar, ShowDesktop)), (Stand::End, Stand::Row));
    }
    #[test]
    fn the_button_for_the_desktop_keeps_its_corner() {
        let mut c = Config::parse("[bar]\nedge = 'top'\norder = ['status', 'pill', 'apps', 'show-desktop']");
        assert_eq!(c.stand(Row::Bar, ShowDesktop), Stand::End);
        c.put(Cpu, Row::Bar, None, Stand::End);
        assert_eq!((c.line(Row::Bar), c.stand(Row::Bar, ShowDesktop)), (vec![Status, Pill, Apps, ShowDesktop, Cpu], Stand::End));
        // Not said for it where it is not.
        assert!(c.dock.stands.is_empty());
        // The last one that is seen is the last.
        let mut c = Config::parse("[bar]\nedge = 'top'\norder = ['status', 'pill', 'show-desktop', 'apps']");
        assert_eq!(c.stand(Row::Bar, ShowDesktop), Stand::Row);
        c.switch_dock(true);
        assert_eq!(c.stand(Row::Bar, ShowDesktop), Stand::End);
    }
    #[test]
    fn a_pill_that_is_held_is_let_go_when_it_moves() {
        let mut c = with_dock();
        let held = BTreeMap::from([("0,0".to_string(), 156.5)]);
        c.bar.locked_at = held.clone();
        c.put(Cpu, Row::Dock, None, Stand::Row);
        c.put(Pill, Row::Bar, None, Stand::Row);
        assert_eq!(c.bar.locked_at, held);
        c.put(Pill, Row::Dock, None, Stand::Row);
        assert!(c.bar.locked_at.is_empty());
    }
    #[test]
    fn one_that_is_switched_off_keeps_its_place_on_the_dock() {
        let mut c = with_dock();
        c.put(Cpu, Row::Dock, Some(Apps), Stand::Row);
        c.bar.order.retain(|i| *i != Cpu);
        assert_eq!((c.line(Row::Dock), c.row_of(Cpu)), (vec![Apps], None));
        c.bar.order.push(Cpu);
        assert_eq!(c.line(Row::Dock), [Cpu, Apps]);
        sound(&c);
    }
    #[test]
    fn an_island_knows_the_edge_it_is_at() {
        let mut c = with_dock();
        c.dock.hide = Hide::Always;
        assert_eq!((c.edge_of(Apps), c.edge_of(Pill), c.edge_of(Github)), (Edge::Bottom, Edge::Top, Edge::Top));
        assert_eq!((c.hide(Row::Dock), c.hide(Row::Bar)), (Hide::Always, c.bar.hide));
        assert!(c.hides(Hide::Always) && !c.hides(Hide::Covered));
        c.switch_dock(false);
        assert_eq!((c.edge_of(Apps), c.hides(Hide::Always)), (Edge::Top, false));
    }
    #[test]
    fn start_is_first_on_a_dock_of_its_own() {
        for order in ["'apps', 'status', 'pill'", "'pill', 'status', 'apps'"] {
            let mut c = Config::parse(&format!("[bar]\nedge = 'top'\norder = [{order}]"));
            assert_eq!(c.start_first(), c.bar.start_left());
            c.switch_dock(true);
            assert!(c.start_first());
            c.bar.start_far = true;
            assert!(!c.start_first());
            // Beside the pill again, wherever both are.
            c.bar.start_far = false;
            c.put(Pill, Row::Dock, None, Stand::Row);
            assert!(!c.start_first());
            c.put(Pill, Row::Dock, Some(Apps), Stand::Row);
            assert!(c.start_first());
        }
    }
    #[test]
    fn neighbours_change_places_in_either_row() {
        let mut c = with_dock();
        for i in [Cpu, Memory, ShowDesktop] {
            c.put(i, Row::Dock, None, if i == ShowDesktop { Stand::End } else { Stand::Row });
        }
        assert_eq!((c.beside(Row::Dock, Apps), c.beside(Row::Dock, Memory), c.beside(Row::Dock, ShowDesktop)), ([None, Some(Cpu)], [Some(Cpu), None], [None, None]));
        c.swap(Row::Dock, Apps, Cpu);
        assert_eq!(c.line(Row::Dock), [Cpu, Apps, Memory, ShowDesktop]);
        // The last one is told where it stands, so it does not go to the middle when it is the last no more.
        c.set_stand(Row::Dock, Memory, Stand::End);
        assert_eq!(c.line(Row::Dock), [Cpu, Apps, Memory, ShowDesktop]);
        c.swap(Row::Dock, Memory, ShowDesktop);
        assert_eq!((c.line(Row::Dock), c.stand(Row::Dock, ShowDesktop)), (vec![Cpu, Apps, ShowDesktop, Memory], Stand::End));
        // On the bar as before, whoever of the dock is between them there.
        assert_eq!((c.line(Row::Bar), c.beside(Row::Bar, Status)), (vec![Status, Pill, Disk], [None, Some(Pill)]));
        c.swap(Row::Bar, Status, Pill);
        assert_eq!(c.line(Row::Bar), [Pill, Status, Disk]);
        c.set_stand(Row::Bar, Status, Stand::Start);
        assert_eq!((c.line(Row::Bar), c.stand(Row::Dock, Status)), (vec![Status, Pill, Disk], Stand::Row));
        sound(&c);
    }
    #[test]
    fn two_rows_never_share_an_edge() {
        for bar in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            for dock in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                let mut c = Config::default();
                (c.bar.edge, c.dock.edge) = (bar, dock);
                assert_eq!((c.edge(Row::Bar), c.dock.edge), (bar, dock), "without a dock nobody is in the way");
                // The bar was there first.
                c.switch_dock(true);
                assert_eq!(c.edge(Row::Bar), bar);
                assert!(c.edge(Row::Dock) != bar && (dock == bar || c.edge(Row::Dock) == dock));
                sound(&c);
                // Later they change places.
                let (a, b) = (c.edge(Row::Bar), c.edge(Row::Dock));
                c.set_edge(Row::Bar, b);
                assert_eq!((c.edge(Row::Bar), c.edge(Row::Dock)), (b, a));
                c.set_edge(Row::Dock, b);
                assert_eq!((c.edge(Row::Bar), c.edge(Row::Dock)), (a, b));
            }
        }
        // Somebody has written it into the file.
        let c = Config::parse("[bar]\nedge = 'left'\n[dock]\non = true\nedge = 'left'");
        assert_eq!((c.edge(Row::Bar), c.edge(Row::Dock)), (Edge::Left, Edge::Right));
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[bar]\nedge = 'top'\n[dock]\non = true\nhide = 'sometimes'\nedge = 'middle'\norder = ['cpu', 'cpu', 'apps']");
        assert_eq!((c.dock.on, c.dock.hide, c.dock.edge, c.dock.order.clone()), (true, Hide::Covered, Edge::Bottom, vec![Cpu, Apps]));
        sound(&c);
        // An island of a newer version costs the order of the dock, not the dock.
        let c = Config::parse("[dock]\non = true\norder = ['apps', 'something-new']");
        assert_eq!((c.dock.on, c.line(Row::Dock)), (true, vec![Apps]));
    }
    #[test]
    fn a_screen_can_hide_its_rows_in_its_own_way() {
        let mut c = with_dock();
        (c.bar.all_screens, c.bar.hide, c.dock.hide) = (true, Hide::Never, Hide::Never);
        let (oled, other) = ("0,0", "3840,0");
        c.bar.hides.insert(oled.into(), Hide::Always);
        c.dock.hides.insert(oled.into(), Hide::Covered);
        let at = |c: &Config, p: &str| Row::ALL.map(|r| c.hide_on(r, p));
        assert_eq!(at(&c, oled), [Hide::Never; 2], "not before it is switched on");
        (c.bar.hide_apart, c.dock.hide_apart) = (true, true);
        assert_eq!((at(&c, oled), at(&c, other)), ([Hide::Always, Hide::Covered], [Hide::Never; 2]));
        assert!([Hide::Never, Hide::Covered, Hide::Always].iter().all(|h| c.hides(*h)));
        // Windows keep off where they stay, and only there.
        let kept = |c: &Config, p: &str| c.kept_free(p, 60.0, |_| true).iter().filter(|k| k.1 > 0.0).count();
        assert_eq!((kept(&c, oled), kept(&c, other)), (0, 2));
        // With one bar there is only one way.
        c.bar.all_screens = false;
        assert!(at(&c, oled) == [Hide::Never; 2] && !c.hides(Hide::Always));
    }
    #[test]
    fn windows_stay_between_the_two() {
        let at = |c: &Config| [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right].map(|e| c.kept_free("", 60.0, |_| true).into_iter().find(|s| s.0 == e).unwrap().1);
        let mut c = Config::parse(FILE);
        assert_eq!(at(&c), [0.0, 60.0, 0.0, 0.0]);
        c.switch_dock(true);
        c.dock.hide = Hide::Never;
        assert_eq!(at(&c), [60.0, 60.0, 0.0, 0.0]);
        // The gap is for the edges that have nothing else.
        (c.bar.gap_around, c.bar.work_area_gap) = (true, 8);
        assert_eq!(at(&c), [60.0, 60.0, 8.0, 8.0]);
        c.dock.hide = Hide::Covered;
        assert_eq!(at(&c), [8.0, 60.0, 8.0, 8.0]);
        (c.dock.hide, c.dock.reserve_space, c.bar.gap_around) = (Hide::Never, false, false);
        assert_eq!(at(&c), [0.0, 60.0, 0.0, 0.0]);
        // A row with nothing in it takes no room.
        c.dock.reserve_space = true;
        c.put(Apps, Row::Bar, None, Stand::Row);
        assert_eq!((c.line(Row::Dock), at(&c)), (vec![], [0.0, 60.0, 0.0, 0.0]));
        for i in c.bar.order.clone() {
            c.put(i, Row::Dock, None, Stand::Row);
        }
        assert_eq!((c.line(Row::Bar), at(&c)), (vec![], [60.0, 0.0, 0.0, 0.0]));
        sound(&c);
        // On a screen without the apps there is no dock. The bar alone is there as before.
        let mut c = with_dock();
        assert_eq!(c.kept_free("", 60.0, |i| i != Apps).map(|s| s.1), [0.0, 60.0, 0.0, 0.0]);
        c.switch_dock(false);
        assert_eq!(c.kept_free("", 60.0, |_| false).map(|s| s.1), [0.0, 60.0, 0.0, 0.0]);
    }
    #[test]
    fn however_it_is_arranged() {
        // Not chance, so that it is the same every time.
        let (mut c, mut n) = (with_dock(), 7u32);
        let mut any = |of: usize| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (n >> 16) as usize % of
        };
        for _ in 0..800 {
            let (i, next, row) = (Island::ALL[any(Island::ALL.len())], Island::ALL[any(Island::ALL.len())], Row::ALL[any(2)]);
            let edges = [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right];
            match any(8) {
                0 => c.set_edge(row, edges[any(4)]),
                1 => c.switch_dock(!c.dock.on),
                2 if !i.fixed() => c.bar.order.retain(|o| *o != i),
                _ => {
                    // With the dock switched off there is no row to put it into.
                    let row = if c.dock.on { row } else { Row::Bar };
                    c.put(i, row, (any(3) > 0).then_some(next), [Stand::Start, Stand::Row, Stand::End][any(3)]);
                    assert_eq!(c.row_of(i), Some(row));
                }
            }
            sound(&c);
        }
    }
}
