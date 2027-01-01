//! Under when to tell of agents: which of them are here, and whether they are connected.
use super::*;
use crate::connect::{Do, Stage, ALL};
use smooth_core::told::Source;

/// A plugin of ours from the marketplace of Hermes, which shows all accounts there and tells them here. Hermes asks before it
/// installs anything.
const QUOTA_BOARD: &str = "hermes://plugin/install?repo=6monthpeek/hermes-quota-board&enable=1";

fn limits(l: &mut List) {
    let (name, tells) = (tr("All accounts in Hermes Agent"), l.ui.st.limits.hermes_tells());
    if tells {
        let says = tr("Their usage limits are in the panel of the agents");
        if let Some(r) = l.card(name, says, 0.0) {
            // There is nothing to click, but it is to be read out.
            let s = l.ui.spot(r, name, 0.0, Act::None);
            (s.detail, s.glow) = (says.into(), None);
        }
        return;
    }
    l.button(name, tr("The plugin Quota Board shows their usage limits, there and here"), tr("Install"), Act::Url(QUOTA_BOARD.into()));
}

pub(super) fn rows(l: &mut List) {
    let st = l.ui.st;
    if st.t3().is_some() {
        l.card("T3 Code", tr("The pill tells, a click opens the thread"), 0.0);
    }
    for (s, seen) in ALL.into_iter().zip(&st.links).filter(|(_, seen)| seen.here) {
        let (join, leave) = (Act::Agents(Do::Join(s)), Act::Agents(Do::Leave(s)));
        match (&seen.stage, seen.on) {
            (Stage::Joining, _) => drop(l.card(s.name(), tr("Connecting…"), 0.0)),
            (Stage::Leaving, _) => drop(l.card(s.name(), tr("Disconnecting…"), 0.0)),
            (Stage::Failed(e), on) => l.button(s.name(), e, tr("Try again"), if on { leave } else { join }),
            (Stage::Idle, true) => l.button(s.name(), if seen.asks { tr("Choose “Trust all” when it asks") } else { tr("Connected") }, tr("Disconnect"), leave),
            (Stage::Idle, false) => l.button(s.name(), tr("Not connected"), tr("Connect"), join),
        }
        if s == Source::Hermes && st.cfg.alerts.limits {
            limits(l);
        }
    }
    l.note(&tr("Works with {}. Connecting adds a small plugin, which tells only how a session stands and never what it is about.").replace("{}", "T3 Code, Hermes Agent, Claude Code, Codex"));
}
