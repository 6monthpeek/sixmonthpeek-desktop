//! When to look again at something that somebody else keeps putting back.
//!
//! Explorer shows its taskbar again when a strip is reserved at an edge of the screen: ten times within half a second, and some of
//! them 3 ms after it was hidden. To hide it at every such message is a race without an end, and to leave out those that come too
//! soon after another one loses the last of them, which is the one that counts. So it is hidden once, and looked at again until it
//! has stayed away. Whatever happens, a look comes after it.

/// How soon to look again, in milliseconds. It takes longer the longer it goes on: Explorer may be busy, or not answer at all.
const SOON: u32 = 40;
const LATEST: u32 = 2000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eye {
    /// A look is going to come.
    waiting: bool,
    tries: u32,
}
impl Eye {
    /// It was shown. Is somebody to look at once? Not when that happens soon anyway.
    pub fn told(&self) -> bool {
        !self.waiting
    }
    /// Somebody has looked, and `seen` whether there was something to hide. In how many milliseconds to come back, if at all.
    pub fn looked(&mut self, seen: bool) -> Option<u32> {
        (self.waiting, self.tries) = (seen, if seen { self.tries + 1 } else { 0 });
        // Half a second at full pace, which is as long as it usually takes.
        seen.then(|| (SOON * (1 + self.tries / 12)).min(LATEST))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers that look like chance and are the same every time.
    struct Dice(u64);
    impl Dice {
        fn up_to(&mut self, n: u64) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 33) % n
        }
    }

    /// An Explorer with two taskbars. It shows them at the times of `plan`, and `again` says how soon it puts one back that was
    /// hidden. To hide one takes it some time as well. `true`: both are out of sight in the end.
    fn stays_away(plan: &[(u64, usize)], mut again: impl FnMut(usize) -> Option<u64>, mut slow: impl FnMut() -> u64, mut look: impl FnMut(u64, bool, bool) -> bool) -> bool {
        let (mut plan, mut shown, mut hide_at) = (plan.to_vec(), [false; 2], [None; 2]);
        for t in 0..4000 {
            let mut told = false;
            for b in 0..2 {
                if hide_at[b] == Some(t) {
                    (shown[b], hide_at[b]) = (false, None);
                    plan.extend(again(b).map(|ms| (t + ms, b)));
                }
                if plan.contains(&(t, b)) {
                    told |= !shown[b];
                    shown[b] = true;
                }
            }
            if look(t, told, shown[0] || shown[1]) {
                for b in (0..2).filter(|b| shown[*b]) {
                    hide_at[b] = hide_at[b].or(Some(t + 1 + slow()));
                }
            }
        }
        shown == [false; 2]
    }
    /// What the program does, and how often it looked.
    fn with_an_eye(plan: &[(u64, usize)], again: impl FnMut(usize) -> Option<u64>, slow: impl FnMut() -> u64) -> (bool, u32) {
        let (mut eye, mut next, mut looks) = (Eye::default(), None, 0);
        let away = stays_away(plan, again, slow, |t, told, seen| {
            let now = told && eye.told() || next == Some(t);
            if now {
                looks += 1;
                next = eye.looked(seen).map(|ms| t + u64::from(ms));
            }
            now
        });
        (away && next.is_none(), looks)
    }
    /// Written down on a desktop with two screens when a strip was asked for at the lower edge. Every time the second taskbar was
    /// hidden it was back 2 ms later, three times. To look 300 ms after the first message, and to be deaf for 30 ms after each that was
    /// heard, left it there: the last one comes after 330 ms.
    const RECORDED: [(u64, usize); 7] = [(0, 0), (58, 0), (64, 1), (161, 0), (219, 0), (305, 0), (317, 0)];

    #[test]
    fn it_stays_away_however_often_it_is_put_back() {
        for late in 0..30 {
            let mut left = 3;
            let back = |b: usize| (b == 1 && left > 0).then(|| left -= 1).map(|()| 2);
            assert!(with_an_eye(&RECORDED, back, || late).0, "{late} ms to hide it");
        }
        for seed in 0..1500 {
            let (mut d, mut e) = (Dice(seed), Dice(seed + 9000));
            let mut left = 4 + d.up_to(16);
            let back = |_| (left > 0).then(|| left -= 1).map(|()| 1 + if d.up_to(3) == 0 { d.up_to(90) } else { d.up_to(7) });
            let (away, looks) = with_an_eye(&[(0, 0), (5, 1)], back, || e.up_to(6));
            assert!(away, "seed {seed}");
            assert!(looks < 60, "and then nobody looks any more: {looks}");
        }
    }
    #[test]
    fn it_takes_its_time_with_an_explorer_that_does_not_answer() {
        let mut eye = Eye::default();
        assert!(eye.told());
        let pauses: Vec<_> = (0..1000).map_while(|_| eye.looked(true)).collect();
        assert!(pauses.len() == 1000 && !eye.told(), "it does not give up");
        assert!(pauses[..10].iter().all(|p| *p == SOON) && pauses[999] == LATEST && pauses.is_sorted());
        assert_eq!((eye.looked(false), eye.told()), (None, true));
        assert_eq!(eye.looked(true), Some(SOON), "the next time it is quick again");
    }
}
