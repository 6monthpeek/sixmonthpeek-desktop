//! What is said about File Pilot and RustWTM: in the settings, and once on a card of its own when one is missing.
use crate::guests::{Do, Stage};
use crate::state::*;
use crate::ui::*;
use smooth_core::guests::{Guest, TERMS};
use smooth_core::i18n::{percent, tr};
use smooth_core::{rect, Rect};

/// The card comes after the three of the welcome, and by itself for those who had that long ago.
pub const STEP: u8 = 3;

/// What opens it, for the switch that takes this from Windows.
pub fn keys(st: &State, guest: Guest) -> String {
    let theirs = guest.chosen(&st.general()) && st.guests[guest as usize].here;
    match guest {
        Guest::FilePilot if theirs => tr("Folders and Win+E open {}").replace("{}", guest.name()),
        Guest::RustWtm if theirs => tr("Ctrl+Shift+Esc opens {}").replace("{}", guest.name()),
        Guest::FilePilot => tr("Folders and Win+E open the built-in file manager").into(),
        Guest::RustWtm => tr("Ctrl+Shift+Esc and Ctrl+Alt+Del open the built-in one").into(),
    }
}
/// How it stands with it, and what the button next to that says. No button: nothing is to be done, or it is being done.
pub fn stands(st: &State, guest: Guest) -> (String, Option<&'static str>) {
    let s = &st.guests[guest as usize];
    match &s.stage {
        Stage::Fetching(n) => (tr("Fetching it, {}").replace("{}", &percent(*n as u32)), None),
        Stage::Installing if guest == Guest::RustWtm => (tr("Windows asks for permission").into(), None),
        Stage::Installing => (tr("Installing it").into(), None),
        Stage::Failed(e) => (e.clone(), Some(tr("Try again"))),
        Stage::Idle => match (s.here, s.newer, s.version) {
            (false, ..) => (tr("Not installed. The built-in one opens until it is.").into(), Some(tr("Install"))),
            (_, Some(v), _) => (tr("Version {} is out").replace("{}", &v.to_string()), Some(tr("Update"))),
            (_, _, Some(v)) => (format!("{} {v}", tr("Version")), None),
            _ => (String::new(), None),
        },
    }
}
/// What it does, and what a click on its button means.
pub fn offers(guest: Guest) -> &'static str {
    match guest {
        Guest::FilePilot => tr("Opens folders. Installing it accepts its terms of use."),
        Guest::RustWtm => tr("Shows the tasks. Windows asks for your permission."),
    }
}

pub fn draw(ui: &mut Ui) {
    let c = ui.c;
    let mut a = ui.p.area().inset(34.0, 30.0);
    let mut foot = a.cut_bottom(40.0);
    ui.text(tr("Two good tools"), a.cut_top(36.0), 24.0, 600, c.text);
    let h = ui.para(tr("They come straight from their makers, and open in place of the built-in file manager and task manager. You can change that in the settings."), a, 13.5, c.dim);
    a.cut_top(h + 16.0);
    for guest in Guest::ALL {
        card(ui, a.cut_top(84.0).inset(0.0, 4.0), guest);
    }
    let terms = tr("Terms of use of {}").replace("{}", Guest::FilePilot.name());
    let r = a.cut_top(30.0);
    let r = rect(r.x, r.y, (ui.p.measure(&terms, 12.5, 400) + 40.0).min(r.w), r.h);
    ui.spot(r, &terms, 9.0, Act::Url(TERMS.into()));
    ui.p.icon(g::LINK, rect(r.x + 8.0, r.y, 14.0, r.h), 12.0, c.dim);
    ui.text(&terms, rect(r.x + 30.0, r.y, r.w - 36.0, r.h), 12.5, 400, c.dim);

    let done = foot.cut_right(120.0);
    let missing = Guest::ALL.into_iter().any(|x| !ui.st.guests[x as usize].here);
    if missing {
        let label = tr("Use the built-in ones");
        let w = (ui.p.measure(label, 13.0, 600) + 36.0).min(foot.w - 12.0);
        ui.button(foot.cut_right(w + 12.0).inset(6.0, 0.0), None, label, Kind::Quiet, Act::Guest(Do::Decline));
    }
    ui.button(done, None, if missing { tr("Not now") } else { tr("Close") }, Kind::Primary, Act::Close);
}
fn card(ui: &mut Ui, r: Rect, guest: Guest) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut q = r.inset(16.0, 0.0);
    let sign = q.cut_left(28.0);
    ui.p.icon(if guest == Guest::FilePilot { g::FOLDER } else { g::PULSE }, sign.center(24.0, 24.0), 19.0, c.accent);
    q.cut_left(12.0);
    let s = &st.guests[guest as usize];
    let (now, button) = stands(st, guest);
    match button {
        Some(label) => {
            let w = ui.p.measure(label, 13.0, 600) + 32.0;
            ui.button(q.cut_right(w).center(w, 32.0), None, label, Kind::Normal, Act::Guest(Do::Get(guest))).detail = guest.name().into();
        }
        None if s.here && s.stage == Stage::Idle => ui.p.icon(g::CHECK, q.cut_right(20.0), 14.0, c.accent),
        None => {}
    }
    q.cut_right(10.0);
    // Before anything has happened: what one gets, and not that it is missing.
    let sub = if !s.here && s.stage == Stage::Idle { offers(guest).to_string() } else { now };
    // Whole, over two lines if need be: it says what one agrees to.
    let h = ui.p.shared().measure(&sub, 12.0, 400, Some(q.w)).1;
    let q = q.center(q.w, 20.0 + h);
    ui.text(guest.name(), rect(q.x, q.y, q.w, 20.0), 13.5, 600, c.text);
    ui.para(&sub, rect(q.x, q.y + 20.0, q.w, h), 12.0, c.dim);
}
