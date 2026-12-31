//! The order of all apps in Start, and what they stand under in the list.
use crate::config::AppsBy;
use crate::search::fold;

/// An app, as far as its place depends on it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Entry<'a> {
    pub name: &'a str,
    /// For how many seconds it was in front lately.
    pub used: i64,
    /// When it came to this computer, in seconds since 1970. 0: nobody knows.
    pub since: i64,
}

/// Names that begin with a figure or a sign.
pub const SIGNS: char = '#';
/// Those in writings with more signs than there is room for.
pub const OTHER: char = '…';

/// What a name stands under: its first letter, without marks.
pub fn letter(name: &str) -> char {
    let c = name.trim_start().chars().next().map_or(' ', fold);
    match c {
        c if !c.is_alphabetic() => SIGNS,
        // From here on it is Chinese, Japanese and Korean.
        '\u{2E80}'.. => OTHER,
        c => c.to_uppercase().next().unwrap_or(c),
    }
}
/// Names in the order of their letters. By their codes "Çizim" would come after "Zoom", and "_" between "Z" and "a".
fn key(name: &str) -> (u32, String) {
    let group = match letter(name) {
        SIGNS => 0,
        OTHER => u32::MAX,
        l => l.into(),
    };
    (group, name.trim_start().chars().map(fold).collect())
}
/// Which of them comes first, second and so on. Those that are alike are in the order of their names.
pub fn order(all: &[Entry], by: AppsBy) -> Vec<usize> {
    let mut v: Vec<usize> = (0..all.len()).collect();
    v.sort_by_cached_key(|i| {
        let e = &all[*i];
        let first = match by {
            AppsBy::Name => 0,
            AppsBy::Used => -e.used,
            AppsBy::New => -e.since,
        };
        (first, key(e.name))
    });
    v
}

/// What each of them stands under in the list. It is only said once, at the first of those that share it.
pub fn letters<'a>(names: impl Iterator<Item = &'a str>) -> Vec<Option<char>> {
    let mut last = None;
    names
        .map(|n| {
            let l = Some(letter(n));
            let new = l != last;
            last = l;
            l.filter(|_| new)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sorted<'a>(all: &[(&'a str, i64, i64)], by: AppsBy) -> Vec<&'a str> {
        let e: Vec<_> = all.iter().map(|(name, used, since)| Entry { name, used: *used, since: *since }).collect();
        order(&e, by).into_iter().map(|i| all[i].0).collect()
    }
    #[test]
    fn names_are_in_the_order_of_their_letters() {
        let all = ["Zoom", "çizim", "7-Zip", "Cihazlar", "_tools", "メモ", "Ćwiczenia", "Яндекс", "İzle", "ısı", "Audacity", " Blender", "Ärzte", "Bugs", "Bash"].map(|n| (n, 0, 0));
        assert_eq!(sorted(&all, AppsBy::Name), ["7-Zip", "_tools", "Ärzte", "Audacity", "Bash", " Blender", "Bugs", "Cihazlar", "çizim", "Ćwiczenia", "ısı", "İzle", "Zoom", "Яндекс", "メモ"]);
        assert_eq!(all.map(|a| letter(a.0)), ['Z', 'C', '#', 'C', '#', '…', 'C', 'Я', 'I', 'I', 'A', 'B', 'A', 'B', 'B']);
        assert_eq!((letter(""), letter("  "), letter("한글"), letter("Ωmega")), ('#', '#', '…', 'Ω'));
    }
    #[test]
    fn what_is_used_most_or_came_last_is_first() {
        let all = [("Mail", 50, 0), ("Notes", 900, 300), ("Editor", 50, 700), ("Calculator", 0, 300)];
        assert_eq!(sorted(&all, AppsBy::Used), ["Notes", "Editor", "Mail", "Calculator"]);
        assert_eq!(sorted(&all, AppsBy::New), ["Editor", "Calculator", "Notes", "Mail"], "nobody knows when the last one came");
    }
    #[test]
    fn each_letter_is_said_once() {
        let names = ["7-Zip", "_tools", "Audacity", "Ärzte", "AVG", "Blender"];
        assert_eq!(letters(names.into_iter()), [Some('#'), None, Some('A'), None, None, Some('B')]);
        assert!(letters([].into_iter()).is_empty());
    }
}
