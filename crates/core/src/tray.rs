//! What an icon of the tray is called in the settings, and which of the icons that are there a name means.
//!
//! A program tells its icons apart by a GUID or a number of its own. Most use the same one each time. Some make up another each time
//! they start, such as WhatsApp, and what was pinned would be gone after every start. So a name has the program in it as well.

/// An icon that its program names by a GUID. `program` is the name of its file, or nothing if that is not known.
pub fn by_guid(guid: u128, program: &str) -> String {
    if program.is_empty() { format!("guid:{guid:032x}") } else { format!("guid:{guid:032x}:{}", program.to_lowercase()) }
}
pub fn by_number(program: &str, number: u32) -> String {
    format!("app:{}:{number}", program.to_lowercase())
}

/// The program in a name, or the class of its window where Windows does not say more. Older versions wrote neither beside a GUID.
fn program(name: &str) -> Option<(bool, &str)> {
    // The second of two with the same name, see `State::tray_key`.
    let name = name.rsplit_once('#').filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map_or(name, |(name, _)| name);
    let (kind, rest) = name.split_once(':')?;
    let program = match kind {
        "guid" => rest.split_once(':')?.1,
        "app" | "class" => rest.rsplit_once(':')?.0,
        _ => return None,
    };
    (!program.is_empty()).then_some((kind == "class", program))
}

/// Which of the icons that are there each of these names means. One that is not there by that name is still meant if it is clear
/// which one that is: its program has a single icon, and no other name means it.
pub fn find(names: &[String], there: &[String]) -> Vec<Option<usize>> {
    let same = |name: &str, icon: &str| name == icon || name.starts_with("guid:") && icon.strip_prefix(name).is_some_and(|more| more.starts_with(':'));
    let mut out: Vec<Option<usize>> = names.iter().map(|n| there.iter().position(|t| same(n, t))).collect();
    for (i, name) in names.iter().enumerate() {
        let Some(p) = program(name).filter(|_| out[i].is_none()) else { continue };
        let mut its = (0..there.len()).filter(|t| program(&there[*t]) == Some(p));
        if let (Some(only), None) = (its.next(), its.next()) {
            if !out.contains(&Some(only)) {
                out[i] = Some(only);
            }
        }
    }
    out
}

/// Call those that go by another name now by that one.
pub fn renew(names: &mut [String], there: &[String]) {
    for (i, at) in find(names, there).into_iter().enumerate() {
        if let Some(at) = at {
            names[i].clone_from(&there[at]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn a_program_that_names_its_icon_anew_keeps_its_pin() {
        let (monday, tuesday) = (by_guid(1, "WhatsApp.Root"), by_guid(2, "WhatsApp.Root"));
        assert_eq!(monday, "guid:00000000000000000000000000000001:whatsapp.root");
        assert_eq!(find(std::slice::from_ref(&monday), &[by_number("chat", 1), tuesday.clone()]), [Some(1)]);
        // The same for a number that is counted on.
        assert_eq!(find(&of("app:sharex:1"), &of("app:sharex:2")), [Some(0)]);
        // Its place among the others goes with it.
        let mut order = vec![by_number("chat", 1), monday, by_number("zen", 2)];
        renew(&mut order, &[by_number("zen", 2), tuesday.clone()]);
        assert_eq!(order, [by_number("chat", 1), tuesday, by_number("zen", 2)], "who is not there keeps his name");
    }
    #[test]
    fn where_it_is_not_clear_nothing_is_guessed() {
        assert_eq!(find(&of("app:sensors:1"), &of("app:sensors:2 app:sensors:3")), [None], "it has several");
        assert_eq!(find(&of("app:sensors:2 app:sensors:1"), &of("app:sensors:2")), [Some(0), None], "that one is another's");
        assert_eq!(find(&of("app:a:1 app:a:3"), &of("app:a:2")), [Some(0), None], "it is there once");
        assert_eq!(find(&of("app:a:1"), &of("app:b:1 class:a:1x")), [None]);
        // The right one is never given up for a guess.
        assert_eq!(find(&of("app:a:1 app:a:2"), &of("app:a:2")), [None, Some(0)]);
    }
    #[test]
    fn names_from_older_versions_still_hold() {
        let g = format!("guid:{:032x}", 7);
        assert_eq!(find(std::slice::from_ref(&g), &[by_guid(7, "Steam")]), [Some(0)]);
        assert_eq!(find(std::slice::from_ref(&g), &[by_guid(8, "Steam")]), [None], "nobody knows whose that was");
        assert_eq!(find(&[by_guid(7, "")], &[g]), [Some(0)]);
        assert_eq!(find(&of("guid: app: nonsense # #1"), &of("app:a:1")), [None; 5]);
    }
    #[test]
    fn names_with_marks_in_them() {
        assert_eq!(find(&of("app:c#:1 app:chat:1#1"), &of("app:c#:9 app:chat:1 app:chat:1#1")), [Some(0), Some(2)]);
        assert_eq!(program("class:Afx:00400000:8:12"), Some((true, "Afx:00400000:8")));
    }
}
