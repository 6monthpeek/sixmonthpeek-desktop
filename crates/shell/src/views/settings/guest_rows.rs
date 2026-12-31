//! Under the switches that take folders and tasks from Windows: whose program does it, and how it stands with that one.
use super::super::guests::{offers, stands};
use super::*;
use crate::guests::{Do, Stage};
use smooth_core::config::{FilesIn, TasksIn};

pub(super) fn rows(l: &mut List, guest: Guest) {
    let st = l.ui.st;
    let (g, s) = (st.general(), &st.guests[guest as usize]);
    if !(if guest == Guest::FilePilot { g.own_files } else { g.own_tasks }) {
        return;
    }
    let theirs = guest.chosen(&g);
    let version = s.version.filter(|_| theirs).map_or(String::new(), |v| format!("{} {v}", tr("Version")));
    match guest {
        Guest::FilePilot => l.pick(tr("File manager"), &version, &[(guest.name(), theirs, Rc::new(|c: &mut Config| c.general.files_in = FilesIn::FilePilot) as Change), (tr("Built-in"), !theirs, Rc::new(|c: &mut Config| c.general.files_in = FilesIn::BuiltIn))]),
        Guest::RustWtm => {
            // Any other program can do it as well.
            let other = !g.tasks_exe.is_empty();
            let name = if other { smooth_platform::util::file_stem(&g.tasks_exe) } else { tr("Choose").into() };
            let to = |to: TasksIn| {
                Act::Set(Rc::new(move |c: &mut Config| {
                    c.general.tasks_in = to;
                    c.general.tasks_exe.clear();
                }))
            };
            let items = [(guest.name().to_string(), theirs, to(TasksIn::Rustwtm)), (tr("Built-in").to_string(), !theirs && !other, to(TasksIn::BuiltIn)), (name, other, Act::ChooseTasks)];
            l.choose(tr("Task Manager"), &version, &items);
        }
    }
    if !theirs {
        return;
    }
    match stands(st, guest) {
        (now, Some(label)) => l.button(guest.name(), &now, label, Act::Guest(Do::Get(guest))),
        (now, None) if s.stage != Stage::Idle => drop(l.card(guest.name(), &now, 0.0)),
        _ => {}
    }
    if !s.here {
        l.note(offers(guest));
    } else if guest == Guest::RustWtm && !s.everywhere && !st.permanent.active {
        l.note(&tr("For Ctrl+Alt+Del, switch on the same in the settings of {}.").replace("{}", guest.name()));
    }
}
