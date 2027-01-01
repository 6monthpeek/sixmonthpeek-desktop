//! Start of Windows has come up although ours is wanted. That happens where the Windows key does not get to us: Windows keeps
//! all keys from programs like this one while something that runs as administrator is in front, as some games do. So its
//! Start is closed again and ours opens in its place. Times are in milliseconds.

/// How long its Start is given to close before it is told once more.
const AGAIN: u64 = 60;
const TIMES: u64 = 4;
/// If it is still there after that, it stays.
const GIVE_UP: u64 = 400;
/// One that comes right after that is no new wish.
const REST: u64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Look again in a moment.
    Wait,
    /// Tell it to close.
    Close,
    /// It is gone: ours can open.
    Open,
    /// Leave it there.
    Leave,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StandIn {
    since: Option<u64>,
    told: u64,
    over: Option<u64>,
}
impl StandIn {
    pub fn busy(&self) -> bool {
        self.since.is_some()
    }
    /// `there`: Start of Windows has the keyboard. Asked when another window comes to the front, and then until this is over.
    pub fn step(&mut self, now: u64, there: bool) -> Step {
        let Some(since) = self.since else {
            if !there || self.over.is_some_and(|t| now.saturating_sub(t) < REST) {
                return Step::Leave;
            }
            (self.since, self.told) = (Some(now), 1);
            return Step::Close;
        };
        let passed = now.saturating_sub(since);
        if there && passed < GIVE_UP {
            if self.told < TIMES && passed >= AGAIN * self.told {
                self.told += 1;
                return Step::Close;
            }
            return Step::Wait;
        }
        (self.since, self.over) = (None, Some(now));
        if there { Step::Leave } else { Step::Open }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_and_ours_in_its_place() {
        let mut s = StandIn::default();
        assert_eq!((s.step(1000, false), s.busy()), (Step::Leave, false), "another window");
        assert_eq!((s.step(1100, true), s.busy()), (Step::Close, true));
        assert_eq!([s.step(1115, true), s.step(1130, true)], [Step::Wait; 2]);
        assert_eq!((s.step(1140, false), s.busy()), (Step::Open, false));
        // What is still on its way then is not taken for another press, and a later one is.
        assert_eq!(s.step(1200, true), Step::Leave);
        assert_eq!(s.step(1140 + REST, true), Step::Close);
    }
    #[test]
    fn one_that_does_not_close_stays() {
        let mut s = StandIn::default();
        let all: Vec<_> = (0..).map(|i| s.step(i * 15, true)).take_while(|x| *x != Step::Leave).collect();
        assert_eq!(all.iter().filter(|x| **x == Step::Close).count() as u64, TIMES);
        assert!(all.len() as u64 * 15 <= GIVE_UP + 15 && !s.busy());
    }
}
