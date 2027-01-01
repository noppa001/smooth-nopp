//! Windows as cards that stand behind each other: where each of them is and how it is turned. Measured in the width of a card.
//! The geometry comes from basarersek's edition of Smooth.

/// How many cards there are to each side of the chosen one.
pub const SIDE: usize = 4;
/// How far away the eye is.
pub const DISTANCE: f32 = 2.2;
const TURN: f32 = 48.0;
const FIRST: f32 = 0.9;
const STEP: f32 = 0.3;
const BACK: f32 = 0.8;
const DEEPER: f32 = 0.15;
const SHADE: (f32, f32) = (0.14, 0.1);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub x: f32,
    pub z: f32,
    pub turn: f32,
    pub shade: f32,
    pub alpha: f32,
}

/// How many places the window `i` of `n` is to the right of the chosen one. They stand in a ring, so that going on from the
/// last one to the first is a step like any other. Two would only change places in it.
pub fn away(i: usize, chosen: usize, n: usize) -> isize {
    if n < 3 {
        return i as isize - chosen as isize;
    }
    let on = (i + n - chosen % n) % n;
    if on > n / 2 {
        on as isize - n as isize
    } else {
        on as isize
    }
}
/// The most that stand on one side then.
pub fn side(n: usize) -> usize {
    (n / 2).clamp(1, SIDE)
}

/// The card that is so many places to the right of the chosen one.
pub fn pose(away: isize) -> Pose {
    let n = away.unsigned_abs().min(SIDE + 1);
    if n == 0 {
        return Pose { x: 0.0, z: 0.0, turn: 0.0, shade: 0.0, alpha: 1.0 };
    }
    // One that is not seen waits where the outermost one is: it must not come from beyond the glass.
    let (side, more) = (away.signum() as f32, (n.min(SIDE) - 1) as f32);
    Pose { x: side * (FIRST + STEP * more), z: -(BACK + DEEPER * more), turn: -side * TURN, shade: SHADE.0 + SHADE.1 * more, alpha: (n <= SIDE) as u8 as f32 }
}

/// How far from the middle the outer edge of such a card is seen, and how large that edge looks.
pub fn edge(n: usize) -> (f32, f32) {
    let p = pose(n as isize);
    let (sin, cos) = p.turn.abs().to_radians().sin_cos();
    let near = DISTANCE / (DISTANCE - p.z - sin / 2.0);
    ((p.x + cos / 2.0) * near, near)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_first_comes_after_the_last() {
        let all = |chosen, n| (0..n).map(|i| away(i, chosen, n)).collect::<Vec<_>>();
        assert_eq!((all(0, 5), all(4, 5)), (vec![0, 1, 2, -2, -1], vec![1, 2, -2, -1, 0]));
        assert_eq!((all(0, 2), all(1, 2)), (vec![0, 1], vec![-1, 0]));
        assert_eq!(all(1, 4), [-1, 0, 1, 2]);
        for n in 3..20 {
            for c in 0..n {
                let (now, next) = (all(c, n), all((c + 1) % n, n));
                assert_eq!(now.iter().zip(next).filter(|(a, b)| **a - 1 != *b).count(), 1, "one changes ends");
            }
        }
    }
    #[test]
    fn both_sides_are_alike_and_every_card_shows_its_edge() {
        for n in 1..=SIDE as isize {
            let (l, r) = (pose(-n), pose(n));
            assert_eq!((l.x, l.z, l.turn, l.shade), (-r.x, r.z, -r.turn, r.shade));
            assert!(edge(n as usize).0 > edge(n as usize - 1).0, "{n} is not behind the one before");
        }
        assert_eq!(pose(SIDE as isize + 1), Pose { alpha: 0.0, ..pose(SIDE as isize) });
    }
}
