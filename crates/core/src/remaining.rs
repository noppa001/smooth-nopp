//! How long something still takes that only says how many percent of it are done.
use std::collections::VecDeque;

/// Steps older than this say little about how fast it is now, as long as there are some newer ones.
const SPAN: f64 = 60.0;
/// So many steps and seconds it takes before there is anything to say.
const STEPS: u8 = 3;
const SOON: f64 = 6.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remaining {
    /// When it got to how many percent, in seconds. How long it had been at the first number is not known, so that is not here.
    steps: VecDeque<(f64, u8)>,
    last: Option<u8>,
}
impl Remaining {
    /// It is at so many percent now. `going`: it is neither paused nor broken off.
    pub fn step(&mut self, now: f64, percent: u8, going: bool) {
        // After a pause, or with the next file, it begins anew.
        if !going || self.last.is_some_and(|l| percent < l) {
            *self = Self { steps: VecDeque::new(), last: going.then_some(percent) };
            return;
        }
        if self.last.replace(percent).is_some_and(|l| percent > l) {
            self.steps.push_back((now, percent));
        }
        while self.steps.len() > STEPS as usize + 1 && now - self.steps[1].0 >= SPAN {
            self.steps.pop_front();
        }
    }
    /// The seconds that are left, as far as that can be told.
    pub fn left(&self, now: f64) -> Option<f64> {
        let ((from, was), (to, is)) = (*self.steps.front()?, *self.steps.back()?);
        if is - was < STEPS || to - from < SOON || is >= 100 {
            return None;
        }
        let (each, idle) = ((to - from) / (is - was) as f64, (now - to).max(0.0));
        // The next percent is overdue, so it has become slower.
        let each = each.max((now - from) / (is - was + 1) as f64);
        Some(each * (100 - is) as f64 - idle.min(each))
    }
}
/// As exact as such a guess can be: whole minutes, and for what takes long only every fifth.
pub fn rounded(secs: f64) -> i64 {
    let minutes = (secs / 60.0).ceil().max(1.0) as i64;
    60 * if minutes > 30 { (minutes + 2) / 5 * 5 } else { minutes }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One percent every so many seconds, from `from` up to `to`.
    fn run(r: &mut Remaining, at: &mut f64, each: f64, from: u8, to: u8) {
        for p in from..=to {
            r.step(*at, p, true);
            *at += each;
        }
        *at -= each;
    }
    #[test]
    fn says_nothing_before_it_knows() {
        let (mut r, mut at) = (Remaining::default(), 0.0);
        run(&mut r, &mut at, 10.0, 20, 23);
        assert_eq!(r.left(at), None, "how long it had been at the first one is not known");
        run(&mut r, &mut at, 10.0, 24, 25);
        assert!(r.left(at).is_some());
        // A great many at once do not make a speed.
        let mut r = Remaining::default();
        [0, 30, 60].into_iter().for_each(|p| r.step(1.0, p, true));
        assert_eq!(r.left(1.1), None);
    }
    #[test]
    fn counts_down_between_the_steps_and_up_when_it_gets_stuck() {
        let (mut r, mut at) = (Remaining::default(), 0.0);
        run(&mut r, &mut at, 6.0, 9, 50);
        assert_eq!(r.left(at), Some(300.0));
        assert_eq!(r.left(at + 5.0), Some(295.0));
        let stuck = r.left(at + 120.0).unwrap();
        assert!(stuck > 400.0, "{stuck}");
    }
    #[test]
    fn follows_the_speed_it_has_now() {
        let (mut r, mut at) = (Remaining::default(), 0.0);
        run(&mut r, &mut at, 1.0, 0, 30);
        at += 10.0;
        run(&mut r, &mut at, 10.0, 31, 50);
        assert_eq!(r.left(at), Some(500.0));
    }
    #[test]
    fn begins_anew_after_a_pause_and_with_the_next_file() {
        let (mut r, mut at) = (Remaining::default(), 0.0);
        run(&mut r, &mut at, 5.0, 0, 50);
        let mut next = r.clone();
        r.step(at, 50, false);
        assert_eq!(r.left(at), None);
        next.step(at, 2, true);
        assert_eq!(next.left(at), None);
        run(&mut next, &mut at, 5.0, 3, 10);
        assert_eq!(next.left(at), Some(450.0));
        r.step(at, 100, true);
        assert_eq!(r.left(at), None);
    }
    #[test]
    fn a_guess_is_told_as_one() {
        assert_eq!([0.0, 59.0, 61.0, 1790.0, 1860.0, 4000.0].map(|s| rounded(s) / 60), [1, 1, 2, 30, 30, 65]);
    }
}
