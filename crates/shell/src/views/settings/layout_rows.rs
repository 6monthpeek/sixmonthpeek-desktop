//! The page about where things are: a picture of the screen to arrange the islands in, ready-made ways to do it, and the dock.
use super::*;
use smooth_core::arrange::{Drop, Ready};
use smooth_core::dock::Row;
use smooth_core::picture::{self, dock_edge, Picture, WORDS};
use smooth_compose::Painter;
use smooth_core::color::Color;

/// What stands for an island where there is no room for its name.
fn sign(i: Island) -> char {
    match i {
        Island::Status => g::CLOCK,
        Island::Tray => g::UP,
        Island::Pill => g::HOME,
        Island::Apps => g::APPS,
        Island::Agents => g::ROBOT,
        Island::Memory => g::MEMORY,
        Island::Cpu => g::CPU,
        Island::Disk => g::DISK,
        Island::Network => g::NETWORK,
        Island::Github => g::CODE,
        Island::ScreenTime => g::TIMER,
        Island::Wallpaper => g::PICTURE,
        Island::ShowDesktop => g::SCREEN,
    }
}
/// How an island looks there: the clock says how late it is, and the apps are those that are on the bar.
fn chip(st: &State, i: Island, on: bool) -> Drawn {
    let mut chip = Chip { sign: sign(i), words: String::new(), icons: vec![], on };
    match i {
        Island::Status => chip.words = st.clock(st.now.rem_euclid(86400) / 60),
        Island::Apps => {
            let app = |id: &String| st.icon(st.cfg.bar.icons.get(id).unwrap_or(id)).map_or_else(|| Drawn::Letter(st.app_name(id)), |b| Drawn::Icon(b, 1.0));
            chip.icons = [Drawn::Mark].into_iter().chain(st.tasks.iter().take(5).map(|t| app(&t.id))).collect();
        }
        _ => {}
    }
    Drawn::Chip(chip)
}
/// The outline of a place where nothing is yet.
fn dashed(p: &Painter, r: Rect, q: f32, col: Color) {
    const WIDE: f32 = 1.5;
    let r = r.inset(WIDE / 2.0, WIDE / 2.0);
    for (x, y, from) in [(r.right() - q, r.y + q, 0.0), (r.right() - q, r.bottom() - q, 0.25), (r.x + q, r.bottom() - q, 0.5), (r.x + q, r.y + q, 0.75)] {
        p.arc(x, y, q, WIDE, from + 0.04, from + 0.21, col);
    }
    // As many as fit, with as much space at the ends as between them.
    let side = |len: f32| {
        let n = (len / 13.0).floor().max(1.0);
        let gap = (len - n * 7.0) / (n + 1.0);
        (0..n as usize).map(move |k| gap + k as f32 * (7.0 + gap))
    };
    for at in side(r.w - 2.0 * q) {
        for y in [r.y, r.bottom()] {
            p.fill(rect(r.x + q + at, y - WIDE / 2.0, 7.0, WIDE), WIDE / 2.0, col);
        }
    }
    for at in side(r.h - 2.0 * q) {
        for x in [r.x, r.right()] {
            p.fill(rect(x - WIDE / 2.0, r.y + q + at, WIDE, 7.0), WIDE / 2.0, col);
        }
    }
}
/// What an island of the picture is called while it is dragged.
pub fn key(i: Island) -> String {
    format!("chip:{i:?}")
}
/// The screen the picture is of, if each has islands of its own: its place, and the places of all.
pub fn own(st: &State) -> Option<(isize, String, Vec<String>)> {
    let b = &st.cfg.bar;
    if !b.per_screen || !b.all_screens || st.places.len() < 2 {
        return None;
    }
    let there = |id: isize| st.places.iter().find(|p| p.0 == id);
    let p = st.picture_of.and_then(there).or_else(|| there(st.monitor)).unwrap_or(&st.places[0]);
    Some((p.0, p.1.clone(), st.places.iter().map(|p| p.1.clone()).collect()))
}
/// An island is let go of in the picture.
pub fn bring(st: &State, i: Island, to: Drop) -> Change {
    let own = own(st);
    Rc::new(move |c| c.bring(i, to, own.as_ref().map(|o| (o.1.as_str(), &o.2[..]))))
}

/// The picture is above the rows of the page: it stays while they scroll, and the islands in it glide to their places.
pub(super) fn head(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let own = own(st);
    if let Some((now, ..)) = &own {
        let items: Vec<_> = st.places.iter().enumerate().map(|(n, p)| (screen(st, n), p.0 == *now, Act::PictureOf(p.0))).collect();
        ui.segments(a.cut_top(34.0), &items);
        a.cut_top(8.0);
    }
    let frame = a.cut_top(picture::height(&st.cfg).min(a.h * 0.62));
    a.cut_top(4.0);
    match &st.wallpaper {
        Some(b) => ui.p.image(b, frame, 16.0, 1.0),
        None => ui.p.fill_gradient(frame, 16.0, &[(0.0, c.accent.mix(c.solid, 0.55)), (1.0, c.accent.mix(c.solid, 0.8))], true),
    }
    ui.p.stroke(frame, 16.0, 1.0, c.line);
    let pic = Picture::new(&st.cfg, |i| own.as_ref().is_none_or(|o| st.shows_on(o.0, i)), frame);

    let dock = pic.strips[1];
    if !pic.chips.iter().any(|p| p.row == Some(Row::Dock)) {
        ui.p.fill(dock.r, 11.0, c.solid.alpha(0.34));
        dashed(ui.p, dock.r, 11.0, c.text.alpha(0.5));
        let words = tr("Drag an island here for a dock");
        let w = ui.p.measure(words, 12.5, 400) + 20.0;
        let mut q = dock.r.center(w, dock.r.h);
        if dock.edge.upright() || w > dock.r.w - 16.0 {
            ui.p.icon_mid(g::ADD, dock.r, 13.0, c.text);
        } else {
            ui.p.icon_mid(g::ADD, q.cut_left(12.0), 12.0, c.text);
            q.cut_left(8.0);
            ui.text(words, q, 12.5, 400, c.text);
        }
    }
    let off = pic.off();
    let words = if off.is_some() { tr("Hidden islands") } else { tr("Drag an island here to hide it") };
    let w = (ui.p.measure(words, 12.5, 600) + 8.0).min(pic.shelf.w - 20.0);
    let line = off.map_or(pic.shelf.center(w, 20.0), |o| rect(o.cx() - w / 2.0, o.y - WORDS, w, 20.0));
    let wide = off.map_or(w, |o| o.w.max(w)) + 20.0;
    ui.p.fill(rect(line.cx() - wide / 2.0, line.y - 6.0, wide, off.map_or(20.0, |o| o.bottom() - line.y) + 16.0 - if off.is_some() { 0.0 } else { 4.0 }), 14.0, c.solid.alpha(0.66));
    ui.center(words, line, 12.5, 600, c.text);

    for p in &pic.chips {
        let (name, key, on) = (island_name(p.island), key(p.island), p.row.is_some());
        ui.out.sprites.push(Sprite { key: key.clone(), r: p.r, draw: chip(st, p.island, on), magnify: false });
        // It covers its own light, so that is a little larger, where there is room.
        let by = if p.row.is_some_and(|r| st.cfg.edge(r).upright()) { 0.0 } else { 2.0 };
        let s = ui.spot(p.r.inset(-by, -by), name, 11.0 + by, Act::Open(What::Menu(Menu::Island(p.island))));
        s.alt = s.act.clone();
        (s.tip, s.drag, s.pic) = (Some(name.into()), Some(key.clone()), Some(key));
        s.detail = where_it_is(p.row).into();
    }
    ui.out.picture = Some(pic);
}
fn where_it_is(row: Option<Row>) -> &'static str {
    match row {
        Some(Row::Bar) => tr("On the bar"),
        Some(Row::Dock) => tr("On the dock"),
        None => tr("Hidden"),
    }
}
pub(super) fn screen(st: &State, n: usize) -> String {
    let name = tr("Screen {}").replace("{}", &(n + 1).to_string());
    if st.places[n].0 == st.main { format!("{name} · {}", tr("Main screen")) } else { name }
}
/// The names of the two ends of a row.
fn ends(e: Edge) -> (&'static str, &'static str) {
    if e.upright() { (tr("Top"), tr("Bottom")) } else { (tr("Left"), tr("Right")) }
}

/// Everything that can be done by dragging an island, for the keyboard and for those who rather choose.
pub fn menu(st: &State, i: Island) -> Vec<Option<(char, &'static str, Act)>> {
    let (own, cfg) = (own(st), &st.cfg);
    let row = cfg.row_of(i).filter(|_| own.as_ref().is_none_or(|o| st.shows_on(o.0, i)));
    let to = |r: Row| {
        let glyph = match if r == Row::Bar { cfg.edge(r) } else { dock_edge(cfg) } {
            Edge::Top => g::UP,
            Edge::Bottom => g::DOWN,
            Edge::Left => g::LEFT,
            Edge::Right => g::RIGHT,
        };
        Some((glyph, if r == Row::Bar { tr("To the bar") } else { tr("To the dock") }, Act::Set(bring(st, i, Drop::At(r, None, Stand::Row)))))
    };
    let Some(row) = row else { return Row::ALL.map(to).into() };
    let mut v = vec![to(if row == Row::Bar { Row::Dock } else { Row::Bar }), None];
    let (edge, now) = (cfg.edge(row), cfg.stand(row, i));
    let (first, last) = ends(edge);
    for (name, stand) in [(first, Stand::Start), (tr("Middle"), Stand::Row), (last, Stand::End)] {
        v.push(Some((if stand == now { g::CHECK } else { super::super::menu::NONE }, name, Act::Set(Rc::new(move |c| c.set_stand(row, i, stand))))));
    }
    let [before, after] = cfg.beside(row, i);
    if before.or(after).is_some() {
        v.push(None);
    }
    let up = edge.upright();
    let steps = [(before, if up { (g::UP, tr("Move up")) } else { (g::LEFT, tr("Move left")) }), (after, if up { (g::DOWN, tr("Move down")) } else { (g::RIGHT, tr("Move right")) })];
    v.extend(steps.into_iter().filter_map(|(o, (glyph, name))| o.map(|o| Some((glyph, name, Act::Set(Rc::new(move |c: &mut Config| c.swap(row, i, o)) as Change))))));
    let elsewhere = own.as_ref().is_some_and(|o| st.places.iter().any(|p| p.0 != o.0 && st.shows_on(p.0, i)));
    if !i.fixed() || elsewhere {
        v.extend([None, Some((g::HIDE, tr("Hide"), Act::Set(bring(st, i, Drop::Off))))]);
    }
    v
}

pub(super) fn rows(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    l.note(tr("Drag the islands to where you want them. Click one for what else there is."));
    l.section(tr("Ready-made"));
    ready(l);
    l.section(tr("Dock"));
    l.toggle(tr("Show the dock"), tr("A second row of islands at another edge of the screen"), cfg.dock.on, |c| c.switch_dock(!c.dock.on));
    if cfg.dock.on {
        edge(l, Row::Dock, tr("Dock"));
        l.pick(
            tr("Hide by itself"),
            tr("Touch the screen edge to bring it back"),
            picks!(cfg.dock.hide, dock.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
        );
        apart(l, Row::Dock);
        if cfg.row_hides(Row::Dock, Hide::Never) {
            let sub = if cfg.dock.edge == Edge::Bottom { tr("Maximised windows end above it") } else { tr("Maximised windows end beside it") };
            l.toggle(tr("Keep space for the dock"), sub, cfg.dock.reserve_space, |c| c.dock.reserve_space ^= true);
        }
    }
    // Whoever looks for it finds it on the page of the bar.
    if l.find.is_none() {
        l.section(tr("Bar"));
        edge(l, Row::Bar, "");
    }
}
/// A row that stays on one screen can hide on another.
pub(super) fn apart(l: &mut List, row: Row) {
    let st = l.ui.st;
    if !st.cfg.bar.all_screens || st.places.len() < 2 {
        return;
    }
    let (on, sub) = match row {
        Row::Bar => (st.cfg.bar.hide_apart, tr("The bar can stay on one and hide on another")),
        Row::Dock => (st.cfg.dock.hide_apart, tr("Dock")),
    };
    l.toggle(tr("Differently on each screen"), sub, on, match row {
        Row::Bar => |c| c.bar.hide_apart ^= true,
        Row::Dock => |c| c.dock.hide_apart ^= true,
    });
    for (n, (_, place)) in st.places.iter().enumerate().filter(|_| on) {
        let now = st.cfg.hide_on(row, place);
        let items = [(tr("Never"), Hide::Never), (tr("When in the way"), Hide::Covered), (tr("Always"), Hide::Always)].map(|(name, h)| {
            let place = place.clone();
            let act = move |c: &mut Config| {
                let hides = match row {
                    Row::Bar => &mut c.bar.hides,
                    Row::Dock => &mut c.dock.hides,
                };
                hides.insert(place.clone(), h);
            };
            (name.to_string(), h == now, Act::Set(Rc::new(act)))
        });
        // Found by a search, they stand without the heading that says which row this is.
        l.choose(&screen(st, n), if row == Row::Dock { tr("Dock") } else { "" }, &items);
    }
}
/// At which edge a row is. If the other one is there, the two change places.
pub(super) fn edge(l: &mut List, row: Row, sub: &str) {
    let now = l.ui.st.cfg.edge(row);
    let all = [(tr("Bottom"), Edge::Bottom), (tr("Top"), Edge::Top), (tr("Left"), Edge::Left), (tr("Right"), Edge::Right)];
    l.pick(tr("Place on the screen"), sub, &all.map(|(name, e)| (name, now == e, Rc::new(move |c: &mut Config| c.set_edge(row, e)) as Change)));
}
/// Ways to arrange them, each shown with the islands there are.
fn ready(l: &mut List) {
    let st = l.ui.st;
    let all = [(Ready::OneBar, tr("One bar")), (Ready::BarAndDock, tr("Bar and dock")), (Ready::LikeTaskbar, tr("Like the taskbar"))];
    let act = |r: Ready| Act::Set(Rc::new(move |c| r.apply(c)));
    if l.find.is_some() {
        return l.choose(tr("Ready-made"), "", &all.map(|(r, name)| (name.to_string(), r.is(&st.cfg), act(r))));
    }
    let r = l.a.cut_top(110.0).inset(0.0, 3.0);
    if l.dry {
        return;
    }
    if l.viewport.is_some_and(|(top, bottom)| r.y < top || r.bottom() > bottom) {
        l.ui.p.clip(rect(0.0, 0.0, 0.0, 0.0));
        l.clipped = true;
    }
    let c = l.ui.c;
    for (r, (ready, name)) in r.columns(all.len(), 8.0).into_iter().zip(all) {
        let on = ready.is(&st.cfg);
        l.ui.p.fill(r, ROW_RADIUS, c.card);
        if on {
            l.ui.p.stroke(r, ROW_RADIUS, 1.5, c.accent);
        }
        let mut q = r.inset(10.0, 10.0);
        l.ui.center(name, q.cut_bottom(18.0), 13.0, if on { 600 } else { 400 }, c.text);
        q.cut_bottom(8.0);
        l.ui.p.fill(q, 8.0, c.track);
        let mut then = st.cfg.clone();
        ready.apply(&mut then);
        let k = q.w / 612.0;
        for p in Picture::new(&then, |_| true, rect(0.0, 0.0, q.w / k, q.h / k)).chips.iter().filter(|p| p.row.is_some()) {
            let r = p.r.scale(k).offset(q.x, q.y);
            l.ui.p.fill(r, r.w.min(r.h) / 3.0, c.text.alpha(if p.island == Island::Apps { 0.8 } else { 0.36 }));
        }
        l.ui.spot(r, name, ROW_RADIUS, act(ready)).role = Role::Radio(on);
    }
}

/// The islands one by one, in the order they stand in: the picture in words.
pub(super) fn order(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    for row in Row::ALL {
        let line = cfg.line(row);
        if row == Row::Dock && !line.is_empty() {
            l.section(tr("Dock"));
        }
        let (first, last) = ends(cfg.edge(row));
        let places = [(first, Stand::Start), (tr("Middle"), Stand::Row), (last, Stand::End)];
        let w = (places.iter().map(|p| l.ui.p.measure(p.0, 12.5, 600)).fold(0.0, f32::max) + 24.0).min(96.0) * 3.0;
        for island in line {
            let Some(r) = l.row(island_name(island), "", w + 88.0) else { continue };
            let stand = cfg.stand(row, island);
            let from = l.ui.out.spots.len();
            let choices = places.map(|(name, to)| (name.to_string(), to == stand, Act::Set(Rc::new(move |c: &mut Config| c.set_stand(row, island, to)) as _)));
            l.ui.segments(rect(r.right() - 84.0 - w, r.cy() - 16.0, w, 32.0), &choices);
            l.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = island_name(island).into());
            for ((offset, glyph, label), next) in [(70.0, g::UP, tr("Move left")), (32.0, g::DOWN, tr("Move right"))].into_iter().zip(cfg.beside(row, island)) {
                let Some(next) = next else { continue };
                let at = rect(r.right() - offset, r.cy() - 15.0, 32.0, 30.0);
                l.ui.button(at, Some(glyph), "", Kind::Normal, Act::Set(Rc::new(move |c| c.swap(row, island, next)))).detail = format!("{} · {label}", island_name(island));
            }
        }
    }
}
