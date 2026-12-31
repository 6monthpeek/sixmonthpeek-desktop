//! Under when to tell of agents: which of them are here, and whether they are connected.
use super::*;
use crate::connect::{Do, Stage, ALL};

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
    }
    l.note(&tr("Works with {}. Connecting adds a small plugin, which tells only how a session stands and never what it is about.").replace("{}", "T3 Code, Hermes Agent, Claude Code, Codex"));
}
