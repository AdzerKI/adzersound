use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WINDOW: usize = 7;
const SETTLED: usize = 3;
const SURE: usize = 2;
const TRIES: u32 = 2;
const PART: f64 = 0.7;
const STEADY: Duration = Duration::from_secs(600);
const NEAR: f64 = 0.15;
const SLACK: f64 = 0.3;
const SHARE: f64 = 0.5;
const SAME: Duration = Duration::from_secs(10);
const PACE: f64 = 0.003;
const GAIN: f64 = 2.0 * PACE;
const LEARN: f64 = PACE * PACE;
pub const LIMIT: f64 = 0.001;
pub const STEP: f64 = 0.1;

#[derive(Debug, PartialEq)]
pub enum Step {
    Hold,
    Ratio(f64),
    Shift(f64),
}

#[derive(Debug, PartialEq)]
pub enum Lesson {
    Start(f64),
    Extra(f64),
}

pub struct Control {
    start: Option<f64>,
    least: Option<f64>,
    uncut: Option<f64>,
    early: Duration,
    extra: f64,
    rise: f64,
    drift: f64,
    goal: Option<f64>,
    lesson: Option<Lesson>,
    begun: Option<Instant>,
    broken: Option<Instant>,
    lowered: bool,
    tried: Option<Instant>,
    moved: Option<Instant>,
    tries: u32,
    seen: VecDeque<f64>,
}

impl Control {
    pub fn new(
        start: Option<f64>,
        least: Option<f64>,
        early: Duration,
        extra: Option<f64>,
        rise: f64,
        broken: Option<Instant>,
    ) -> Self {
        Self {
            start,
            least,
            uncut: least,
            early,
            extra: extra.unwrap_or(0.0),
            rise,
            drift: 0.0,
            goal: None,
            lesson: None,
            begun: None,
            broken,
            lowered: extra.is_none() && least.is_some(),
            tried: None,
            moved: None,
            tries: 0,
            seen: VecDeque::new(),
        }
    }

    pub fn fail(&mut self, now: Instant) -> Option<f64> {
        let goal = self.goal?;
        let raised = self.raise(goal, now);
        if raised == goal {
            return None;
        }
        self.goal = Some(raised);
        self.seen.clear();
        Some(raised - goal)
    }

    pub fn nudge(&mut self, steps: i32, now: Instant) -> Option<f64> {
        let goal = self.goal?;
        let extra = (self.extra + steps as f64 * STEP).max(0.0);
        let change = extra - self.extra;
        self.extra = extra;
        self.goal = Some(goal + change);
        if change < 0.0 {
            (self.lowered, self.moved) = (true, Some(now));
        }
        self.lesson = Some(Lesson::Extra(extra));
        self.seen.clear();
        Some(change)
    }

    pub fn ahead(&self) -> f64 {
        self.uncut.map_or(self.extra, |_| 0.0)
    }

    pub fn goal(&self) -> Option<f64> {
        self.goal
    }

    pub fn spare(&self) -> bool {
        self.extra > STEP / 2.0
    }

    pub fn broken(&self) -> Option<Instant> {
        self.broken
    }

    pub fn lag(&self) -> Option<f64> {
        (!self.seen.is_empty()).then(|| self.median())
    }

    pub fn learned(&mut self) -> Option<Lesson> {
        self.lesson.take()
    }

    pub fn observe(&mut self, lag: f64, now: Instant) -> Step {
        let begun = *self.begun.get_or_insert(now);
        self.seen.push_back(lag);
        if self.seen.len() > WINDOW {
            self.seen.pop_front();
        }
        if self.seen.len() < SETTLED {
            return Step::Hold;
        }
        if self.stalled() {
            self.seen.drain(..self.seen.len() - SURE);
        } else if self.moved.is_some_and(|moved| now - moved > SAME) {
            self.tries = 0;
        }
        let lag = self.median();
        let least = self.uncut.take_if(|_| now - begun > self.early);
        let (goal, reach) = match (self.goal, least) {
            (goal, Some(mut least)) => {
                if goal.is_none() {
                    self.lesson = Some(Lesson::Start(lag));
                    least = least.min(lag);
                    self.least = Some(least);
                }
                (least + self.extra, NEAR)
            }
            (None, None) => {
                let own = lag - self.ahead();
                self.lesson = Some(Lesson::Start(own));
                let known = self.start.filter(|&start| usual(own, start));
                let held = known.map_or(own, |start| start.min(own));
                let goal = self.uncut.map_or(held + self.extra, |_| own);
                (goal, slack(goal))
            }
            (Some(_), None) if self.uncut.is_some() => (lag, NEAR),
            (Some(goal), None) if usual(lag, goal) => (goal, slack(goal)),
            (Some(goal), None) => {
                let raised = self.raise(goal, now);
                if self.least.is_some() {
                    (self.uncut, self.begun, self.lowered) = (self.least, Some(now), true);
                    (lag, NEAR)
                } else {
                    (raised, NEAR)
                }
            }
        };
        self.goal = Some(goal);
        let excess = lag - goal;
        if excess.abs() > reach {
            self.moved = Some(now);
            self.seen.clear();
            if self.early.is_zero() && excess > PART {
                self.uncut = self.least;
                return Step::Shift(excess / (excess / PART).ceil());
            }
            return Step::Shift(excess);
        }
        if self.uncut.is_none() && std::mem::take(&mut self.lowered) {
            self.tried = Some(now);
        }
        Step::Ratio(1.0 - self.slowdown(excess))
    }

    fn stalled(&self) -> bool {
        let fast = self.early.is_zero() && self.uncut.is_none();
        let goal = self.goal.filter(|_| fast);
        let mut last = self.seen.iter().rev().take(SURE);
        goal.is_some_and(|goal| last.all(|&lag| !usual(lag, goal)))
    }

    fn slowdown(&mut self, excess: f64) -> f64 {
        let learned = self.drift + excess * LEARN;
        let wanted = learned + excess * GAIN;
        if wanted.abs() < LIMIT {
            self.drift = learned;
        }
        wanted.clamp(-LIMIT, LIMIT)
    }

    fn raise(&mut self, goal: f64, now: Instant) -> f64 {
        if self.begun.is_none_or(|begun| now - begun < self.early) {
            return goal;
        }
        let recent = |past: Option<Instant>| past.is_some_and(|past| now - past < SAME);
        let cut = self.early.is_zero() && recent(self.moved) && self.moved > self.broken;
        if cut {
            self.tries += 1;
            if self.tries < TRIES {
                return goal;
            }
        } else if recent(self.broken) {
            return goal;
        }
        self.tries = 0;
        let last = self.broken.replace(now).max(self.tried);
        if !cut && last.is_none_or(|last| now - last > STEADY) {
            return goal;
        }
        self.extra += self.rise;
        self.lesson = Some(Lesson::Extra(self.extra));
        goal + self.rise
    }

    fn median(&self) -> f64 {
        let mut sorted: Vec<f64> = self.seen.iter().copied().collect();
        sorted.sort_by(f64::total_cmp);
        sorted[sorted.len() / 2]
    }
}

pub fn usual(lag: f64, known: f64) -> bool {
    lag - known <= slack(known)
}

fn slack(goal: f64) -> f64 {
    (goal * SHARE).max(SLACK)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEAT: Duration = Duration::from_millis(800);
    const EARLY: Duration = Duration::from_secs(25);
    const RISE: f64 = 2.0 * STEP;

    struct Stream {
        control: Control,
        now: Instant,
    }

    impl Stream {
        fn new(extra: f64, broken: Option<Instant>) -> Self {
            Self::known(None, extra, broken)
        }

        fn known(start: Option<f64>, extra: f64, broken: Option<Instant>) -> Self {
            Self {
                control: Control::new(start, None, EARLY, Some(extra), RISE, broken),
                now: Instant::now(),
            }
        }

        fn run(&mut self, mut lag: f64, drift: f64, length: Duration) -> (f64, f64) {
            let (end, mut most) = (self.now + length, lag);
            while self.now < end {
                self.now += BEAT;
                let ratio = match self.control.observe(lag, self.now) {
                    Step::Hold => 1.0,
                    Step::Ratio(ratio) => ratio,
                    Step::Shift(excess) => panic!("sound is cut by {excess}"),
                };
                assert!((1.0 - LIMIT..=1.0 + LIMIT).contains(&ratio));
                lag += (ratio - 1.0 + drift) * BEAT.as_secs_f64();
                most = most.max(lag);
            }
            (lag, most)
        }

        fn shift(&mut self, lag: f64, length: Duration) -> Option<f64> {
            let end = self.now + length;
            while self.now < end {
                self.now += BEAT;
                if let Step::Shift(excess) = self.control.observe(lag, self.now) {
                    return Some((excess * 10.0).round() / 10.0);
                }
            }
            None
        }
    }

    #[test]
    fn start_of_waking_receiver_is_unusual() {
        for (lag, known, expected) in [(0.6, 0.6, true), (0.8, 0.6, true), (3.3, 0.6, false)] {
            assert_eq!(usual(lag, known), expected);
        }
    }

    #[test]
    fn stream_keeps_reserve_receiver_started_with_and_extra_sent_ahead_without_any_cut() {
        for extra in [0.0, RISE] {
            let mut stream = Stream::new(extra, None);
            assert_eq!(stream.shift(0.6 + extra, BEAT * 3), None);
            let Some(Lesson::Start(own)) = stream.control.learned() else {
                panic!("start is not learned")
            };
            assert!((own - 0.6).abs() < 1e-9, "{own}");
            assert_eq!(stream.shift(0.6 + extra, STEADY), None);
            assert_eq!(stream.control.learned(), None);
        }
    }

    #[test]
    fn reserve_that_may_be_cut_goes_down_once_receiver_settles_and_never_below_least() {
        for (extra, cut) in [(0.0, 3.7), (1.0, 2.7)] {
            let mut stream = Stream {
                control: Control::new(Some(3.0), Some(0.3), EARLY, Some(extra), STEP, None),
                now: Instant::now(),
            };
            assert_eq!(stream.control.ahead(), 0.0);
            assert_eq!(stream.shift(3.0, EARLY / 2), None);
            assert_eq!(stream.control.learned(), Some(Lesson::Start(3.0)));
            assert_eq!(stream.shift(4.0, EARLY / 2), None);
            assert_eq!(stream.shift(4.0, BEAT * 3), Some(cut));
            assert_eq!(stream.control.broken(), None);
            stream.control.nudge(-100, stream.now);
            assert!((stream.control.goal().unwrap() - 0.3).abs() < 1e-9);
            assert!(!stream.control.spare());
        }
    }

    #[test]
    fn reserve_below_least_is_not_raised_to_it() {
        let mut stream = Stream {
            control: Control::new(None, Some(1.4), Duration::ZERO, None, RISE, None),
            now: Instant::now(),
        };
        assert_eq!(stream.shift(0.8, STEADY), None);
        assert_eq!(stream.control.goal(), Some(0.8));
    }

    #[test]
    fn reserve_cut_at_once_goes_down_with_first_known_lag_and_soon_after_break() {
        let mut stream = Stream {
            control: Control::new(None, Some(1.4), Duration::ZERO, None, RISE, None),
            now: Instant::now(),
        };
        assert_eq!(stream.shift(2.4, BEAT * 2), None);
        assert_eq!(stream.shift(2.4, BEAT), Some(0.5));
        assert_eq!(stream.control.learned(), Some(Lesson::Start(2.4)));
        assert_eq!(stream.shift(1.9, BEAT * 3), Some(0.5));
        assert_eq!(stream.shift(1.4, BEAT * 3), None);
        assert_eq!(stream.shift(2.4, BEAT * 2), None);
        assert_eq!(stream.shift(2.4, BEAT), Some(0.5));
    }

    #[test]
    fn break_right_after_cut_or_step_down_adds_to_known_reserve_only_when_repeated() {
        let mut stream = Stream {
            control: Control::new(None, Some(1.4), Duration::ZERO, Some(0.0), RISE, None),
            now: Instant::now(),
        };
        let cut = |stream: &mut Stream, mut lag: f64| {
            while let Some(part) = stream.shift(lag, BEAT * 3) {
                assert!(part <= PART);
                lag -= part;
            }
            (lag * 10.0).round() / 10.0
        };
        for (lag, held) in [(2.7, 1.4), (2.4, 1.4), (2.4, 1.6)] {
            assert_eq!(cut(&mut stream, lag), held);
        }
        assert_eq!(stream.shift(1.6, SAME * 2), None);
        stream.control.nudge(-1, stream.now);
        assert_eq!(stream.shift(1.5, BEAT * 3), None);
        for held in [1.5, 1.7] {
            assert_eq!(cut(&mut stream, 2.5), held);
        }
    }

    #[test]
    fn only_break_soon_after_another_adds_to_reserve() {
        for (calm, back, lesson) in [
            (STEADY / 2, 0.6, Some(Lesson::Extra(RISE))),
            (STEADY + BEAT * 9, 0.8, None),
        ] {
            let mut stream = Stream::new(0.0, None);
            assert_eq!(stream.shift(0.6, EARLY * 2), None);
            stream.control.learned();
            assert_eq!(stream.shift(1.4, BEAT * 7), Some(0.8));
            assert_eq!(stream.control.learned(), None);
            assert_eq!(stream.shift(0.6, calm), None);
            assert_eq!(stream.shift(1.4, BEAT * 7), Some(back));
            assert_eq!(stream.control.learned(), lesson);
        }
    }

    #[test]
    fn first_break_adds_to_reserve_lowered_not_long_ago() {
        for (extra, steps, calm, back, lesson) in [
            (None, 0, BEAT * 4, 0.8, Some(Lesson::Extra(RISE))),
            (None, 0, Duration::ZERO, 1.0, None),
            (None, 0, STEADY + BEAT * 9, 1.0, None),
            (Some(0.0), 0, EARLY * 2, 1.0, None),
            (Some(RISE), -2, BEAT * 4, 0.8, Some(Lesson::Extra(RISE))),
        ] {
            let mut stream = Stream {
                control: Control::new(None, Some(0.3), EARLY, extra, RISE, None),
                now: Instant::now(),
            };
            assert_eq!(stream.shift(3.0, EARLY), None);
            assert!(stream.shift(3.0, BEAT * 3).is_some());
            stream.control.nudge(steps, stream.now);
            assert_eq!(stream.shift(0.3, calm), None);
            stream.control.learned();
            assert_eq!(stream.shift(1.3, BEAT * 7), None);
            assert_eq!(stream.control.learned(), lesson);
            assert_eq!(stream.shift(1.3, EARLY + BEAT * 4), Some(back));
        }
    }

    #[test]
    fn nudge_moves_extra_at_once_but_never_below_reserve_of_receiver() {
        let mut stream = Stream::new(0.0, None);
        assert_eq!(stream.control.nudge(1, stream.now), None);
        assert_eq!(stream.shift(0.6, EARLY * 2), None);
        for (steps, change, extra) in [(2, 0.2, 0.2), (-1, -0.1, 0.1), (-3, -0.1, 0.0)] {
            let moved = stream.control.nudge(steps, stream.now).unwrap();
            assert!((moved - change).abs() < 1e-9, "{moved}");
            let Some(Lesson::Extra(learned)) = stream.control.learned() else {
                panic!("extra is not learned")
            };
            assert!((learned - extra).abs() < 1e-9, "{learned}");
            assert_eq!(stream.control.spare(), extra > 0.0);
            assert_eq!(stream.shift(0.6 + extra, EARLY), None);
        }
        assert_eq!(stream.control.broken(), None);
    }

    #[test]
    fn single_outlier_is_not_break() {
        let mut stream = Stream::new(0.0, None);
        assert_eq!(stream.shift(0.6, EARLY * 2), None);
        assert_eq!(stream.shift(1.9, BEAT), None);
        assert_eq!(stream.shift(0.6, EARLY), None);
        assert_eq!(stream.control.broken(), None);
    }

    #[test]
    fn receiver_silenced_again_soon_gets_more_and_silent_start_does_not_count() {
        let mut broken = None;
        for (length, lesson) in [
            (EARLY / 2, None),
            (EARLY * 2, None),
            (EARLY * 2, Some(Lesson::Extra(RISE))),
        ] {
            let mut stream = Stream::new(0.0, broken);
            stream.now = broken.unwrap_or(stream.now);
            assert_eq!(stream.shift(0.6, length), None);
            stream.control.learned();
            stream.control.fail(stream.now);
            assert_eq!(stream.control.learned(), lesson);
            broken = stream.control.broken();
        }
    }

    #[test]
    fn break_told_twice_adds_to_reserve_once() {
        let mut stream = Stream::new(0.0, None);
        assert_eq!(stream.shift(0.6, EARLY * 2), None);
        for (pause, risen) in [
            (BEAT, false),
            (BEAT, false),
            (SAME * 6, true),
            (BEAT, false),
            (SAME * 6, true),
        ] {
            stream.now += pause;
            assert_eq!(stream.control.fail(stream.now).is_some(), risen);
        }
        assert_eq!(stream.control.learned(), Some(Lesson::Extra(2.0 * RISE)));
    }

    #[test]
    fn endless_breaks_add_to_reserve_until_they_end() {
        let mut stream = Stream::new(0.0, None);
        assert_eq!(stream.shift(0.6, EARLY * 2), None);
        let risen = (0..10).filter(|_| {
            stream.now += SAME / 2;
            stream.control.fail(stream.now).is_some()
        });
        assert_eq!(risen.count(), 4);
    }

    #[test]
    fn clocks_apart_never_move_reserve_away_nor_look_like_break() {
        for (start, lag, drift) in [
            (None, 0.6, 0.0005),
            (None, 0.6, -0.0005),
            (Some(0.6), 0.85, 0.0005),
        ] {
            let mut stream = Stream::known(start, 0.0, None);
            let (settled, most) = stream.run(lag, drift, STEADY * 6);
            assert!((settled - 0.6).abs() < 0.01, "{settled}");
            assert!(most < lag + NEAR, "{most}");
            assert_eq!(stream.control.broken(), None);
        }
    }
}
