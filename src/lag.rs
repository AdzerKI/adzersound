use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WINDOW: usize = 7;
const SETTLED: usize = 3;
const EARLY: Duration = Duration::from_secs(25);
const STEADY: Duration = Duration::from_secs(600);
const NEAR: f64 = 0.15;
const SLACK: f64 = 0.3;
const SHARE: f64 = 0.5;
const RISE: f64 = 0.2;
const GAIN: f64 = 0.001;
pub const LIMIT: f64 = 0.0002;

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
    extra: f64,
    goal: Option<f64>,
    lesson: Option<Lesson>,
    begun: Option<Instant>,
    broken: Option<Instant>,
    seen: VecDeque<f64>,
}

impl Control {
    pub fn new(extra: f64, broken: Option<Instant>) -> Self {
        Self {
            extra,
            goal: None,
            lesson: None,
            begun: None,
            broken,
            seen: VecDeque::new(),
        }
    }

    pub fn fail(&mut self, now: Instant) {
        if let Some(goal) = self.goal {
            self.raise(goal, now);
        }
    }

    pub fn broken(&self) -> Option<Instant> {
        self.broken
    }

    pub fn learned(&mut self) -> Option<Lesson> {
        self.lesson.take()
    }

    pub fn observe(&mut self, lag: f64, now: Instant) -> Step {
        self.begun.get_or_insert(now);
        self.seen.push_back(lag);
        if self.seen.len() > WINDOW {
            self.seen.pop_front();
        }
        if self.seen.len() < SETTLED {
            return Step::Hold;
        }
        let lag = self.median();
        let (goal, reach) = match self.goal {
            None => {
                self.lesson = Some(Lesson::Start(lag));
                (lag + self.extra, NEAR)
            }
            Some(goal) if usual(lag, goal) => (goal, slack(goal)),
            Some(goal) => (self.raise(goal, now), NEAR),
        };
        self.goal = Some(goal);
        let excess = lag - goal;
        if excess.abs() > reach {
            self.seen.clear();
            return Step::Shift(excess);
        }
        Step::Ratio((1.0 - excess * GAIN).clamp(1.0 - LIMIT, 1.0 + LIMIT))
    }

    fn raise(&mut self, goal: f64, now: Instant) -> f64 {
        if self.begun.is_none_or(|begun| now - begun < EARLY) {
            return goal;
        }
        let last = self.broken.replace(now);
        if last.is_none_or(|last| now - last > STEADY) {
            return goal;
        }
        self.extra += RISE;
        self.lesson = Some(Lesson::Extra(self.extra));
        goal + RISE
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

    struct Stream {
        control: Control,
        now: Instant,
    }

    impl Stream {
        fn new(extra: f64, broken: Option<Instant>) -> Self {
            Self {
                control: Control::new(extra, broken),
                now: Instant::now(),
            }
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
    fn stream_keeps_reserve_receiver_started_with_and_adds_learned_extra() {
        for (extra, shift) in [(0.0, None), (0.4, Some(-0.4))] {
            let mut stream = Stream::new(extra, None);
            assert_eq!(stream.shift(0.6, BEAT * 3), shift);
            assert_eq!(stream.control.learned(), Some(Lesson::Start(0.6)));
            assert_eq!(stream.shift(0.6 + extra, STEADY), None);
            assert_eq!(stream.control.learned(), None);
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
            assert_eq!(stream.shift(0.6, length), None);
            stream.control.learned();
            stream.control.fail(stream.now);
            assert_eq!(stream.control.learned(), lesson);
            broken = stream.control.broken();
        }
    }

    #[test]
    fn drift_is_steered_towards_goal_within_limit() {
        for (lag, sign) in [(0.8, -1.0), (0.4, 1.0)] {
            let mut stream = Stream::new(0.0, None);
            stream.shift(0.6, EARLY);
            stream.control.seen.clear();
            stream.shift(lag, BEAT * 2);
            let Step::Ratio(ratio) = stream.control.observe(lag, stream.now) else {
                panic!()
            };
            assert!((ratio - 1.0) * sign > 0.0 && (1.0 - LIMIT..=1.0 + LIMIT).contains(&ratio));
        }
    }
}
