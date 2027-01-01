//! The small picture of a screen on the layout page of the settings: where the islands stand in it, and what letting go of one
//! at some point of it means. The same rules apply as on the bar itself.

use crate::arrange::Drop;
use crate::config::{Config, Edge, Island, Stand};
use crate::dock::Row;
use crate::layout::{brought, Seat};
use crate::{rect, Rect};

/// How deep a row is.
pub const DEEP: f32 = 34.0;
/// Between a row and the edge of the screen.
const EDGE: f32 = 9.0;
/// Between two islands: each lights up a little beyond its edge, and two of these keep apart. An upright row has no room for that.
const GAP: f32 = 8.0;
const CLOSE: f32 = 5.0;
/// Between those that stand apart.
const APART: f32 = 12.0;
/// So far beside a row it is still meant.
const REACH: f32 = 14.0;

/// An island in the picture, and the row it is in, if it is in one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chip {
    pub island: Island,
    pub r: Rect,
    pub row: Option<Row>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub row: Row,
    pub edge: Edge,
    pub r: Rect,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub frame: Rect,
    /// The bar, and the place of the dock. That is there without one, too: something may be brought there.
    pub strips: [Strip; 2],
    pub chips: Vec<Chip>,
    /// What the rows leave, for those that are not shown.
    pub shelf: Rect,
}

/// How much longer than others some are. An upright row has less room for that.
fn units(i: Island, e: Edge) -> f32 {
    match (i, e.upright()) {
        (Island::Apps, false) => 3.0,
        (Island::Apps, true) | (Island::Pill | Island::Status, false) => 1.8,
        (Island::Pill | Island::Status, true) => 1.2,
        _ => 1.0,
    }
}

fn gap(e: Edge) -> f32 {
    if e.upright() { CLOSE } else { GAP }
}
/// Upright rows need more room to be arranged in.
pub fn height(c: &Config) -> f32 {
    if c.edge(Row::Bar).upright() || c.edge(Row::Dock).upright() { 316.0 } else { 214.0 }
}

impl Picture {
    /// The same, drawn larger or smaller.
    pub fn scale(&mut self, k: f32) {
        let chips = self.chips.iter_mut().map(|c| &mut c.r);
        let all = [&mut self.frame, &mut self.shelf].into_iter().chain(self.strips.iter_mut().map(|s| &mut s.r)).chain(chips);
        all.for_each(|r| *r = r.scale(k));
    }
    /// `shown`: whether an island that is switched on is there on this screen.
    pub fn new(c: &Config, shown: impl Fn(Island) -> bool, frame: Rect) -> Picture {
        let all = frame.inset(EDGE, EDGE);
        let side = |r: Rect, e: Edge| {
            let s = e.seat((r.w, r.h), rect(0.0, 0.0, r.w, r.h));
            e.place((r.w, r.h), Seat { deep: DEEP, ..s }).offset(r.x, r.y)
        };
        let (bar, dock) = (c.edge(Row::Bar), dock_edge(c));
        // The corners are for the bar.
        let rest = beside(all, side(all, bar), bar);
        let strips = [Strip { row: Row::Bar, edge: bar, r: side(all, bar) }, Strip { row: Row::Dock, edge: dock, r: side(rest, dock) }];
        let shelf = beside(rest, strips[1].r, dock);
        let mut chips = vec![];
        for s in &strips {
            let line: Vec<_> = c.line(s.row).into_iter().filter(|i| shown(*i)).map(|i| (i, c.stand(s.row, i))).collect();
            chips.extend(along(s, &line));
        }
        let off: Vec<_> = Island::ALL.iter().copied().filter(|i| !chips.iter().any(|p| p.island == *i)).collect();
        // In as many lines as they need, below the words that say what this is.
        let fit = (((shelf.w - 2.0 * GAP + GAP) / (DEEP + GAP)) as usize).clamp(1, off.len().max(1));
        let lines = off.len().div_ceil(fit) as f32;
        let top = shelf.cy() - (lines * (DEEP + GAP) - GAP) / 2.0 + WORDS / 2.0;
        for (n, part) in off.chunks(fit).enumerate() {
            let left = shelf.cx() - (part.len() as f32 * (DEEP + GAP) - GAP) / 2.0;
            chips.extend(part.iter().enumerate().map(|(k, i)| Chip { island: *i, r: rect(left + k as f32 * (DEEP + GAP), top + n as f32 * (DEEP + GAP), DEEP, DEEP), row: None }));
        }
        Picture { frame, strips, chips, shelf }
    }
    pub fn chip(&self, i: Island) -> Option<&Chip> {
        self.chips.iter().find(|p| p.island == i)
    }
    /// Where those are that are not shown. `None`: there are none.
    pub fn off(&self) -> Option<Rect> {
        self.chips.iter().filter(|p| p.row.is_none()).map(|p| p.r).reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
        })
    }
    /// What letting go of an island there means.
    pub fn drop(&self, c: &Config, i: Island, x: f32, y: f32) -> Drop {
        let far = |r: Rect| (r.x - x).max(x - r.right()).max(r.y - y).max(y - r.bottom()).max(0.0);
        let Some(s) = self.strips.iter().filter(|s| far(s.r) <= REACH).min_by(|a, b| far(a.r).total_cmp(&far(b.r))) else { return Drop::Off };
        let screen = (self.frame.w, self.frame.h);
        let seat = |r: Rect| s.edge.seat(screen, r.offset(-self.frame.x, -self.frame.y));
        let line: Vec<_> = self.chips.iter().filter(|p| p.row == Some(s.row)).map(|p| (p.island, seat(p.r), c.stand(s.row, p.island))).collect();
        let own = seat(s.r);
        let (next, stand) = brought(line, i, units(i, s.edge) * DEEP, s.edge.turn((x - self.frame.x, y - self.frame.y)).0, (own.at, own.end()), gap(s.edge));
        Drop::At(s.row, next, stand)
    }
}
/// Where the dock is, or would be.
pub fn dock_edge(c: &Config) -> Edge {
    if c.dock.on {
        return c.dock.edge;
    }
    let mut then = c.clone();
    then.switch_dock(true);
    then.dock.edge
}
/// What of `r` is left beside a row at that edge of it.
fn beside(r: Rect, row: Rect, e: Edge) -> Rect {
    match e {
        Edge::Top => rect(r.x, row.bottom() + EDGE, r.w, r.bottom() - row.bottom() - EDGE),
        Edge::Bottom => rect(r.x, r.y, r.w, row.y - EDGE - r.y),
        Edge::Left => rect(row.right() + EDGE, r.y, r.right() - row.right() - EDGE, r.h),
        Edge::Right => rect(r.x, r.y, row.x - EDGE - r.x, r.h),
    }
}
/// The islands of a row, as large as there is room for.
fn along(s: &Strip, line: &[(Island, Stand)]) -> Vec<Chip> {
    let (len, _) = s.edge.turn((s.r.w, s.r.h));
    let group = |to: Stand| line.iter().filter(|l| l.1 == to).map(|l| l.0).collect::<Vec<_>>();
    let groups = [group(Stand::Start), group(Stand::Row), group(Stand::End)];
    let gap = gap(s.edge);
    let between: f32 = groups.iter().map(|g| g.len().saturating_sub(1) as f32 * gap).sum::<f32>() + groups.iter().filter(|g| !g.is_empty()).count().saturating_sub(1) as f32 * APART;
    let unit = ((len - between) / line.iter().map(|l| units(l.0, s.edge)).sum::<f32>().max(1.0)).min(DEEP);
    let size = |g: &[Island]| g.iter().map(|i| units(*i, s.edge) * unit + gap).sum::<f32>() - gap;
    let after = |g: &[Island]| if g.is_empty() { 0.0 } else { size(g) + APART };
    let (first, last) = (after(&groups[0]), len - after(&groups[2]));
    let middle = ((len - size(&groups[1])) / 2.0).min(last - size(&groups[1])).max(first);
    let mut out = vec![];
    for (g, from) in groups.iter().zip([0.0, middle, len - size(&groups[2])]) {
        let mut at = from;
        for i in g {
            let l = units(*i, s.edge) * unit;
            let ((x, y), (w, h)) = (s.edge.turn((at, 0.0)), s.edge.turn((l, DEEP)));
            out.push(Chip { island: *i, r: rect(s.r.x + x, s.r.y + y, w, h), row: Some(s.row) });
            at += l + gap;
        }
    }
    out
}
/// How high the words above those not shown are, with the space below them.
pub const WORDS: f32 = 26.0;

#[cfg(test)]
mod tests {
    use super::*;
    use Island::*;

    const FRAME: Rect = Rect { x: 26.0, y: 60.0, w: 612.0, h: 214.0 };
    fn with(bar: Edge, dock: Option<Edge>) -> Config {
        let mut c = Config::parse("[bar]\norder = ['disk', 'memory', 'cpu', 'status', 'pill', 'apps']");
        c.set_edge(Row::Bar, bar);
        if let Some(e) = dock {
            c.dock.edge = e;
            c.switch_dock(true);
        }
        c
    }
    fn picture(c: &Config) -> Picture {
        Picture::new(c, |_| true, Rect { h: height(c), ..FRAME })
    }
    fn layouts() -> Vec<Config> {
        let mut v = vec![];
        for a in Edge::ALL.iter().copied() {
            v.push(with(a, None));
            v.extend(Edge::ALL.iter().filter(|b| **b != a).map(|b| with(a, Some(*b))));
        }
        let mut all: Vec<_> = v.clone();
        for c in &mut all {
            // As many as there are, and some of them apart.
            c.bar.order = Island::ALL.to_vec();
            c.put(Cpu, Row::Bar, None, Stand::Start);
            c.put(ShowDesktop, Row::Bar, None, Stand::End);
            if c.dock.on {
                c.put(Disk, Row::Dock, None, Stand::End);
                c.put(Memory, Row::Dock, None, Stand::Start);
            }
        }
        v.extend(all);
        // Nearly all of them at one end.
        for (to, e) in [(Stand::Start, Edge::Top), (Stand::End, Edge::Bottom)] {
            let mut c = with(e, None);
            c.bar.order = Island::ALL.to_vec();
            for i in Island::ALL.iter().filter(|i| ![Apps, Pill].contains(i)) {
                c.put(*i, Row::Bar, None, to);
            }
            v.push(c);
        }
        v
    }

    #[test]
    fn every_island_is_there_once_and_none_lies_on_another() {
        for c in layouts() {
            let p = picture(&c);
            let on = format!("bar {:?}, dock {:?} {:?}: {p:?}", c.bar.edge, c.dock.on, c.dock.edge);
            assert_eq!(p.chips.len(), Island::ALL.len(), "{on}");
            for (n, a) in p.chips.iter().enumerate() {
                assert_eq!(a.row, c.row_of(a.island), "{on}");
                assert!(a.r.x >= p.frame.x && a.r.y >= p.frame.y && a.r.right() <= p.frame.right() && a.r.bottom() <= p.frame.bottom(), "{a:?} {on}");
                assert!(a.r.w.min(a.r.h) >= 15.0, "too small to be taken: {a:?} {on}");
                for b in &p.chips[n + 1..] {
                    let gap = (a.r.x - b.r.right()).max(b.r.x - a.r.right()).max(a.r.y - b.r.bottom()).max(b.r.y - a.r.bottom());
                    assert!(gap >= CLOSE - 0.01, "{a:?} {b:?} {on}");
                }
            }
            // Those not shown are in the middle, with the words above them, which lie on nothing.
            if let Some(off) = p.off() {
                assert!(off.y - WORDS >= p.shelf.y - 0.01, "{on}");
                assert!((off.y - WORDS + off.bottom() - 2.0 * p.shelf.cy()).abs() < 0.1 && (off.cx() - p.shelf.cx()).abs() < 0.1, "{on}");
            }
        }
    }
    #[test]
    fn let_go_where_it_was_nothing_changes() {
        for c in layouts() {
            let p = picture(&c);
            for a in p.chips.iter().filter(|a| a.row.is_some()) {
                let mut then = c.clone();
                then.bring(a.island, p.drop(&c, a.island, a.r.cx(), a.r.cy()), None);
                for r in Row::ALL {
                    assert_eq!(then.line(r), c.line(r), "{:?} bar {:?} dock {:?}", a.island, c.bar.edge, c.dock.edge);
                }
                assert_eq!(then.edge(Row::Bar), c.edge(Row::Bar));
            }
        }
    }
    #[test]
    fn an_island_goes_where_it_is_let_go_of() {
        let c = with(Edge::Top, Some(Edge::Bottom));
        let p = picture(&c);
        assert_eq!(c.line(Row::Bar), [Disk, Memory, Cpu, Status, Pill]);
        let (dock, bar) = (p.strips[1].r, p.strips[0].r);
        let apps = p.chip(Apps).unwrap().r;
        // To the dock: on either side of the apps, and to its ends.
        assert_eq!(p.drop(&c, Cpu, apps.x - 10.0, dock.cy()), Drop::At(Row::Dock, Some(Apps), Stand::Row));
        assert_eq!(p.drop(&c, Cpu, apps.right() + 10.0, dock.cy()), Drop::At(Row::Dock, None, Stand::Row));
        assert_eq!(p.drop(&c, Cpu, dock.x + 5.0, dock.cy()), Drop::At(Row::Dock, Some(Apps), Stand::Start));
        assert_eq!(p.drop(&c, Cpu, dock.right() - 5.0, dock.cy()), Drop::At(Row::Dock, None, Stand::End));
        // Along the bar.
        let disk = p.chip(Disk).unwrap().r;
        assert_eq!(p.drop(&c, Cpu, disk.x, bar.cy()), Drop::At(Row::Bar, Some(Disk), Stand::Row));
        // Beside one that stands apart it does so too.
        let mut own = c.clone();
        own.put(Disk, Row::Bar, None, Stand::End);
        let q = picture(&own);
        let disk = q.chip(Disk).unwrap().r;
        assert_eq!(q.drop(&own, Cpu, disk.x - 8.0, bar.cy()), Drop::At(Row::Bar, Some(Disk), Stand::End));
        // One that is not shown.
        assert_eq!(p.drop(&c, Github, bar.right() - 4.0, bar.y - 3.0), Drop::At(Row::Bar, None, Stand::End));
        // A little beside a row is still that row. In the middle of the screen it is taken away.
        assert_eq!(p.drop(&c, Github, bar.cx(), bar.bottom() + REACH - 1.0), p.drop(&c, Github, bar.cx(), bar.cy()));
        assert_eq!(p.drop(&c, Cpu, p.shelf.cx(), p.shelf.cy()), Drop::Off);
    }
    #[test]
    fn a_dock_can_be_made_by_bringing_something_there() {
        for bar in Edge::ALL.iter().copied() {
            let c = with(bar, None);
            let p = picture(&c);
            assert!(p.chips.iter().all(|a| a.row != Some(Row::Dock)));
            let to = p.strips[1];
            assert_ne!(to.edge, bar);
            let mut then = c.clone();
            then.bring(Memory, p.drop(&c, Memory, to.r.cx(), to.r.cy()), None);
            assert_eq!((then.dock.on, then.line(Row::Dock), then.edge(Row::Dock), then.edge(Row::Bar)), (true, vec![Memory], to.edge, bar), "it is where it was shown");
        }
    }
    #[test]
    fn a_screen_shows_its_own() {
        let c = with(Edge::Top, Some(Edge::Bottom));
        let p = Picture::new(&c, |i| i != Memory && i != Apps, FRAME);
        assert_eq!((p.chip(Memory).unwrap().row, p.chip(Apps).unwrap().row, p.chip(Cpu).unwrap().row), (None, None, Some(Row::Bar)));
        assert_eq!(p.chips.len(), Island::ALL.len());
    }
}
