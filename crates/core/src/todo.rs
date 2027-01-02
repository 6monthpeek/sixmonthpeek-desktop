//! The list of things to do: what comes first, and what happens to one that is done.
use crate::config::{Repeat, TodoSort};
use crate::date::Date;
use crate::store::Todo;

impl Todo {
    pub fn new(text: String, day: Date) -> Todo {
        Todo { text, done: false, day, due: None, star: false, repeat: Repeat::Never }
    }
    pub fn late(&self, today: Date) -> bool {
        !self.done && self.due.is_some_and(|d| d < today)
    }
    /// Done, or not after all. One that comes again is due on its next day then.
    pub fn tick(&mut self, today: Date) {
        self.done ^= true;
        let step = match self.repeat {
            Repeat::Never => return,
            Repeat::Daily => 1,
            Repeat::Weekly => 7,
        };
        let due = self.due.unwrap_or(today);
        self.due = Some(if !self.done {
            today
        } else {
            // On the same day of the week as ever, however late it was.
            let mut next = due.add(step);
            while next <= today {
                next = next.add(step);
            }
            next
        });
    }
}

/// The places of the to-dos in the order they are shown. Important ones are always on top.
pub fn order(all: &[Todo], sort: TodoSort) -> Vec<usize> {
    let mut v: Vec<usize> = (0..all.len()).collect();
    match sort {
        TodoSort::Own => {}
        TodoSort::Name => v.sort_by_cached_key(|i| (all[*i].done, all[*i].text.to_lowercase())),
        TodoSort::Date => v.sort_by_key(|i| (all[*i].done, all[*i].due.is_none(), all[*i].due)),
    }
    v.sort_by_key(|i| !all[*i].star);
    v
}
/// Put one where another is. Those between them make room.
pub fn shift(all: &mut Vec<Todo>, from: usize, to: usize) -> bool {
    let fits = from != to && from < all.len() && to < all.len() && all[from].star == all[to].star;
    if fits {
        let t = all.remove(from);
        all.insert(to, t);
    }
    fits
}
/// A new day: what was done before is gone, and what comes again is to be done again.
pub fn tidy(all: &mut Vec<Todo>, today: Date) {
    all.retain(|t| !(t.done && t.repeat == Repeat::Never && t.day < today));
    all.iter_mut().filter(|t| t.done && t.due.is_some_and(|d| d <= today)).for_each(|t| t.done = false);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn day(d: u32) -> Date {
        Date::new(2027, 1, 1).add(d as i64 - 1)
    }
    fn of(text: &str) -> Todo {
        Todo::new(text.into(), day(1))
    }
    fn names(v: &[Todo], sort: TodoSort) -> String {
        order(v, sort).into_iter().map(|i| v[i].text.as_str()).collect::<Vec<_>>().join(" ")
    }
    #[test]
    fn important_ones_come_first_in_every_order() {
        let mut v = vec![of("milk"), of("Bread"), of("tax"), of("call")];
        (v[2].star, v[3].due, v[0].due) = (true, Some(day(2)), Some(day(9)));
        assert_eq!(names(&v, TodoSort::Own), "tax milk Bread call");
        assert_eq!(names(&v, TodoSort::Name), "tax Bread call milk");
        assert_eq!(names(&v, TodoSort::Date), "tax call milk Bread");
        assert!(!shift(&mut v, 0, 2), "not past the important ones");
        assert!(shift(&mut v, 3, 0) && v[0].text == "call" && v[1].text == "milk");
    }
    #[test]
    fn what_repeats_comes_back() {
        let mut v = vec![of("once"), of("pills"), of("bins")];
        (v[1].repeat, v[2].repeat, v[2].due) = (Repeat::Daily, Repeat::Weekly, Some(day(1)));
        // The bins are three days late.
        v.iter_mut().for_each(|t| t.tick(day(4)));
        assert_eq!((v[1].due, v[2].due), (Some(day(5)), Some(day(8))));
        tidy(&mut v, day(4));
        assert!(v.len() == 2 && v.iter().all(|t| t.done), "still done today");
        tidy(&mut v, day(5));
        assert_eq!((v[0].done, v[1].done), (false, true));
        assert!(!v[0].late(day(5)) && v[0].late(day(6)));
        // Ticked by mistake.
        v[1].tick(day(5));
        assert_eq!((v[1].done, v[1].due), (false, Some(day(5))));
    }
}
