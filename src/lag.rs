use std::collections::VecDeque;

const WINDOW: usize = 7;
const SETTLED: usize = 3;
const TRIAL: usize = 30;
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

struct Trial {
    back: f64,
    left: usize,
}

pub struct Control {
    chosen: Option<f64>,
    goal: Option<f64>,
    held: Option<f64>,
    fresh: Option<f64>,
    trial: Option<Trial>,
    urgent: bool,
    heard: usize,
    seen: VecDeque<f64>,
}

impl Control {
    pub fn new(chosen: Option<f64>, held: Option<f64>) -> Self {
        Self {
            chosen,
            goal: None,
            held,
            fresh: None,
            trial: None,
            urgent: false,
            heard: 0,
            seen: VecDeque::new(),
        }
    }

    pub fn choose(&mut self, chosen: Option<f64>) {
        self.chosen = chosen;
        self.goal = chosen.or(self.held);
        self.trial = None;
        self.urgent = true;
    }

    pub fn tuning(&self) -> bool {
        self.trial.is_some()
    }

    pub fn fail(&mut self) -> Option<f64> {
        let goal = self.goal?;
        match self.trial.take() {
            Some(trial) => Some(trial.back),
            None => (self.heard > TRIAL).then_some(goal + RISE),
        }
    }

    pub fn learned(&mut self) -> Option<f64> {
        self.fresh.take()
    }

    pub fn observe(&mut self, lag: f64) -> Step {
        self.heard += 1;
        self.seen.push_back(lag);
        if self.seen.len() > WINDOW {
            self.seen.pop_front();
        }
        if self.seen.len() < SETTLED {
            return Step::Hold;
        }
        let lag = self.median();
        let goal = self.aim(lag);
        let excess = lag - goal;
        let reach = if self.urgent { NEAR } else { slack(goal) };
        self.urgent = false;
        if excess.abs() > reach {
            self.trial = (excess > 0.0).then_some(Trial {
                back: lag,
                left: TRIAL,
            });
            self.seen.clear();
            return Step::Shift(excess);
        }
        Step::Ratio((1.0 - excess * GAIN).clamp(1.0 - LIMIT, 1.0 + LIMIT))
    }

    fn aim(&mut self, lag: f64) -> f64 {
        let Some(goal) = self.goal else {
            let goal = match (self.chosen, self.held) {
                (Some(chosen), held) => chosen.max(held.unwrap_or_default()),
                (None, Some(held)) if lag < held || lag - held > slack(held) => held,
                (None, _) => lag,
            };
            self.urgent = self.held.is_none() || lag < goal;
            self.goal = Some(goal);
            return goal;
        };
        let broken = lag - goal > slack(goal);
        let settled = match &mut self.trial {
            Some(trial) if broken => trial.back.min(lag),
            Some(Trial { left: 1, .. }) => goal,
            Some(trial) => {
                trial.left -= 1;
                return goal;
            }
            None if broken && !self.urgent => goal + RISE,
            None => return goal,
        };
        self.trial = None;
        self.goal = Some(settled);
        self.held = Some(settled);
        self.fresh = Some(settled);
        settled
    }

    fn median(&self) -> f64 {
        let mut sorted: Vec<f64> = self.seen.iter().copied().collect();
        sorted.sort_by(f64::total_cmp);
        sorted[sorted.len() / 2]
    }
}

fn slack(goal: f64) -> f64 {
    (goal * SHARE).max(SLACK)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(control: &mut Control, lag: f64) -> Step {
        for _ in 1..SETTLED {
            control.observe(lag);
        }
        control.observe(lag)
    }

    fn shift(step: Step) -> f64 {
        let Step::Shift(excess) = step else {
            panic!("{step:?}")
        };
        excess
    }

    #[test]
    fn stream_starts_at_chosen_lag_or_known_reserve_of_receiver() {
        for (chosen, held, start, goal) in [
            (Some(0.5), None, 2.8, 0.5),
            (Some(0.5), Some(1.8), 2.8, 1.8),
            (Some(1.0), Some(0.5), 0.6, 1.0),
            (Some(0.5), Some(1.8), 0.6, 1.8),
            (None, Some(0.5), 2.8, 0.5),
            (None, Some(1.8), 0.6, 1.8),
        ] {
            let mut control = Control::new(chosen, held);
            assert!((shift(settle(&mut control, start)) - (start - goal)).abs() < 1e-9);
        }
        for (held, start) in [(None, 0.6), (Some(1.8), 2.4)] {
            let mut control = Control::new(Some(0.5), held);
            assert!(matches!(settle(&mut control, start), Step::Ratio(_)));
        }
    }

    #[test]
    fn automatic_lag_keeps_reserve_receiver_started_with() {
        for (held, start) in [(None, 2.8), (Some(0.5), 0.6)] {
            let mut control = Control::new(None, held);
            for _ in 0..TRIAL {
                let step = control.observe(start);
                assert!(matches!(step, Step::Hold | Step::Ratio(1.0)));
            }
            assert!(!control.tuning() && control.learned().is_none());
        }
    }

    #[test]
    fn automatic_lag_leaves_failed_choice_for_held_reserve() {
        let mut control = Control::new(Some(1.0), Some(0.5));
        settle(&mut control, 1.0);
        control.choose(None);
        assert!((shift(control.observe(1.0)) - 0.5).abs() < 1e-9);
        assert!(control.tuning());
    }

    #[test]
    fn chosen_lag_receiver_cannot_hold_returns_to_previous_once() {
        let mut control = Control::new(Some(0.5), Some(1.8));
        settle(&mut control, 1.8);
        control.choose(Some(1.0));
        assert!((shift(control.observe(1.8)) - 0.8).abs() < 1e-9);
        assert!(matches!(settle(&mut control, 1.8), Step::Ratio(_)));
        assert_eq!(control.learned(), Some(1.8));
        assert!(!control.tuning());
        for _ in 0..TRIAL * 2 {
            assert!(matches!(control.observe(1.9), Step::Ratio(_)));
        }
    }

    #[test]
    fn silenced_receiver_gets_reserve_it_played_with() {
        let mut control = Control::new(Some(0.6), Some(0.6));
        settle(&mut control, 0.6);
        assert_eq!(control.fail(), None);
        for _ in 0..TRIAL {
            control.observe(0.6);
        }
        assert!((control.fail().unwrap() - 0.8).abs() < 1e-9);
        control.choose(Some(0.2));
        shift(control.observe(0.6));
        assert_eq!(control.fail(), Some(0.6));
    }

    #[test]
    fn chosen_lag_that_holds_is_learned() {
        let mut control = Control::new(Some(0.5), None);
        settle(&mut control, 0.6);
        control.choose(Some(0.4));
        assert!((shift(control.observe(0.6)) - 0.2).abs() < 1e-9);
        for _ in 0..TRIAL + SETTLED {
            assert!(!matches!(control.observe(0.4), Step::Shift(_)));
        }
        assert_eq!(control.learned(), Some(0.4));
    }

    #[test]
    fn break_raises_reserve_and_single_outlier_does_not() {
        let mut control = Control::new(Some(0.5), None);
        settle(&mut control, 0.6);
        assert!(matches!(control.observe(1.9), Step::Ratio(_)));
        let excess = (0..WINDOW).find_map(|_| match control.observe(1.4) {
            Step::Shift(excess) => Some(excess),
            _ => None,
        });
        assert!((excess.unwrap() - 0.7).abs() < 1e-9);
        assert!((control.learned().unwrap() - 0.7).abs() < 1e-9);
    }

    #[test]
    fn drift_is_steered_towards_goal_within_limit() {
        for (lag, sign) in [(0.8, -1.0), (0.4, 1.0)] {
            let mut control = Control::new(Some(0.6), None);
            settle(&mut control, 0.6);
            control.seen.clear();
            let Step::Ratio(ratio) = settle(&mut control, lag) else {
                panic!()
            };
            assert!((ratio - 1.0) * sign > 0.0 && (1.0 - LIMIT..=1.0 + LIMIT).contains(&ratio));
        }
    }
}
