use crate::format::{Format, SOURCE};
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub type Frame = [f32; 2];
pub const LOST: Duration = Duration::from_secs(3);
pub const STUCK: Duration = Duration::from_secs(10);
pub const BLOCK: usize = SOURCE as usize * 12 / 1000;

const OPENING: Duration = Duration::from_secs(12);
const GAP: Duration = Duration::from_millis(250);
const HOLD: Duration = Duration::from_secs(4);
const LOOK: Duration = Duration::from_millis(100);
pub const AUDIBLE: f32 = 0.01;

pub struct Tape {
    pub format: Format,
    state: Mutex<State>,
    ready: Condvar,
}

struct State {
    frames: VecDeque<Frame>,
    sent: u64,
    lead: usize,
    held: usize,
    fill: usize,
    poured: usize,
    hold: Option<Instant>,
    skip: usize,
    pause: usize,
    cutting: bool,
    rising: bool,
    ratio: f64,
    fed: Instant,
    joined: bool,
    closed: bool,
    loud: Option<Stretch>,
    lag: Option<Duration>,
    faltered: bool,
    deaf: bool,
}

#[derive(Clone, Copy)]
struct Stretch {
    woke: Instant,
    last: Instant,
}

impl Stretch {
    fn grown(before: Option<Self>, now: Instant) -> Self {
        let woke = before.filter(|it| now - it.last < GAP);
        Self {
            woke: woke.map_or(now, |it| it.woke),
            last: now,
        }
    }

    fn lasts(&self, length: Duration, now: Instant) -> bool {
        now - self.last < GAP && now - self.woke > length
    }
}

pub struct Block {
    pub frames: Vec<Frame>,
    pub ratio: f64,
}

impl Block {
    fn silence(length: usize, ratio: f64) -> Self {
        Self {
            frames: vec![[0.0; 2]; length],
            ratio,
        }
    }
}

impl Tape {
    pub fn new(format: Format) -> Self {
        let state = State {
            frames: VecDeque::new(),
            sent: 0,
            lead: 0,
            held: 0,
            fill: 0,
            poured: 0,
            hold: None,
            skip: 0,
            pause: 0,
            cutting: false,
            rising: true,
            ratio: 1.0,
            fed: Instant::now() + OPENING,
            joined: false,
            closed: false,
            loud: None,
            lag: None,
            faltered: false,
            deaf: false,
        };
        Self {
            format,
            state: Mutex::new(state),
            ready: Condvar::new(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    pub fn record(&self, frames: &[Frame]) {
        let mut state = self.state();
        state.frames.extend(frames);
        if frames.iter().flatten().any(|sample| sample.abs() > AUDIBLE) {
            state.loud = Some(Stretch::grown(state.loud, Instant::now()));
        }
        self.ready.notify_one();
    }

    pub fn trail(&self, lag: f64) {
        self.state().lag = Some(Duration::from_secs_f64(lag.max(0.0)));
    }

    pub fn heard(&self, length: Duration) -> bool {
        let state = self.state();
        let (Some(loud), Some(lag)) = (state.loud, state.lag) else {
            return false;
        };
        loud.lasts(lag + length, Instant::now())
    }

    pub fn falter(&self) {
        self.state().faltered = true;
    }

    pub fn faltered(&self) -> bool {
        std::mem::take(&mut self.state().faltered)
    }

    pub fn deafen(&self) {
        self.state().deaf = true;
    }

    pub fn deaf(&self) -> bool {
        self.state().deaf
    }

    pub fn take(&self) -> Option<Block> {
        let mut state = self.state();
        loop {
            if state.closed {
                return None;
            }
            if state.poured > 0 {
                state.poured -= BLOCK;
                return Some(Block::silence(BLOCK, state.ratio));
            }
            if let Some(until) = state.hold {
                state.frames.clear();
                state.fed = Instant::now();
                let left = until.saturating_duration_since(state.fed);
                if !left.is_zero() {
                    let waited = self.ready.wait_timeout(state, left.min(LOOK)).unwrap();
                    return Some(Block::silence(0, waited.0.ratio));
                }
                state.hold = None;
            }
            if state.cutting {
                let gone = state.skip.min(state.frames.len());
                state.frames.drain(..gone);
                state.skip -= gone;
                state.cutting = state.skip + state.pause > 0;
                state.fed = Instant::now();
                let due = state.held.saturating_sub(state.pause) + BLOCK;
                if state.pause > 0 && (state.held == 0 || state.frames.len() >= due) {
                    state.pause -= BLOCK;
                    return Some(Block::silence(BLOCK, state.ratio));
                }
            }
            if !state.cutting && state.frames.len() >= state.held + BLOCK {
                break;
            }
            state = self.ready.wait_timeout(state, LOOK).unwrap().0;
        }
        let mut frames: Vec<Frame> = state.frames.drain(..BLOCK).collect();
        let falling = state.skip + state.pause > 0;
        fade(&mut frames, state.rising, falling);
        state.rising = falling;
        state.cutting = falling;
        Some(Block {
            frames,
            ratio: state.ratio,
        })
    }

    pub fn sent(&self, frames: usize) {
        let mut state = self.state();
        state.sent += frames as u64;
        state.fed = Instant::now();
    }

    pub fn lost(&self) -> bool {
        let state = self.state();
        state.fed.elapsed() > if state.joined { STUCK } else { LOST }
    }

    pub fn part(&self) {
        self.state().joined = false;
    }

    pub fn rewind(&self) {
        let mut state = self.state();
        state.frames.clear();
        state.sent = 0;
        state.skip = 0;
        state.held = state.lead;
        state.pause = state.lead;
        state.cutting = state.lead > 0;
        state.rising = true;
        state.ratio = 1.0;
        state.lag = None;
        state.joined = true;
        state.fed = Instant::now();
        state.poured = state.fill;
        state.hold = (state.fill > 0).then(|| state.fed + HOLD);
    }

    pub fn head(&self) -> f64 {
        let state = self.state();
        let waiting = match state.hold {
            Some(_) => state.poured as f64,
            None => (state.frames.len() + state.pause) as f64 - state.skip as f64,
        };
        state.sent as f64 / self.format.rate as f64 + waiting / SOURCE as f64
    }

    pub fn fill(&self, seconds: f64) {
        self.state().fill = frames(seconds).next_multiple_of(BLOCK);
    }

    pub fn holding(&self) -> bool {
        self.state().hold.is_some()
    }

    pub fn open(&self, seconds: f64) {
        let mut state = self.state();
        if state.hold.is_some() {
            state.hold = Some(Instant::now() + Duration::from_secs_f64(seconds.max(0.0)));
        }
    }

    pub fn lead(&self, seconds: f64) {
        self.state().lead = frames(seconds).next_multiple_of(BLOCK);
    }

    pub fn release(&self) {
        self.state().held = 0;
        self.ready.notify_one();
    }

    pub fn shift(&self, seconds: f64) {
        let frames = frames(seconds.abs());
        let mut state = self.state();
        if seconds > 0.0 {
            state.skip += frames;
        } else {
            state.pause += frames.next_multiple_of(BLOCK);
        }
    }

    pub fn steer(&self, ratio: f64) {
        self.state().ratio = ratio;
    }

    pub fn close(&self) {
        self.state().closed = true;
        self.ready.notify_all();
    }

    pub fn closed(&self) -> bool {
        self.state().closed
    }
}

fn frames(seconds: f64) -> usize {
    (seconds * SOURCE as f64) as usize
}

fn fade(frames: &mut [Frame], rising: bool, falling: bool) {
    let len = frames.len() as f32;
    for (index, frame) in frames.iter_mut().enumerate() {
        let at = index as f32 / len;
        let gain = if rising { at } else { 1.0 } * if falling { 1.0 - at } else { 1.0 };
        frame.iter_mut().for_each(|sample| *sample *= gain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::{scope, sleep};

    const FORMAT: Format = Format::new(192_000, 24);

    #[test]
    fn cut_shortens_head_at_once_and_drops_exactly_its_frames() {
        let tape = Tape::new(FORMAT);
        let ramp: Vec<Frame> = (0..BLOCK * 6).map(|index| [index as f32; 2]).collect();
        tape.record(&ramp);
        let whole = tape.head();
        tape.take().unwrap();
        tape.sent(BLOCK * (FORMAT.rate / SOURCE) as usize);
        let head = tape.head();
        assert!((head - whole).abs() < 1e-9);
        let seconds = 2.0 * BLOCK as f64 / SOURCE as f64;
        tape.shift(seconds);
        assert!((head - tape.head() - seconds).abs() < 1e-9);
        let falling = tape.take().unwrap().frames;
        assert!(falling[BLOCK - 1][0] < falling[0][0]);
        let rising = tape.take().unwrap().frames;
        assert_eq!(rising[0][0], 0.0);
        let plain = tape.take().unwrap().frames;
        assert_eq!(plain[0][0], (BLOCK * 5) as f32);
    }

    #[test]
    fn longer_lag_is_a_faded_pause_without_lost_sound() {
        let tape = Tape::new(FORMAT);
        tape.record(&[[1.0; 2]; BLOCK * 3]);
        tape.take().unwrap();
        let head = tape.head();
        let seconds = 2.0 * BLOCK as f64 / SOURCE as f64;
        tape.shift(-seconds);
        assert!((tape.head() - head - seconds).abs() < 1e-9);
        let levels: Vec<[f32; 2]> = (0..4)
            .map(|_| {
                let frames = tape.take().unwrap().frames;
                [frames[0][0], frames[BLOCK - 1][0]]
            })
            .collect();
        assert!(levels[0][0] == 1.0 && levels[0][1] < 0.01);
        assert_eq!(levels[1..3], [[0.0; 2]; 2]);
        assert!(levels[3][0] == 0.0 && levels[3][1] > 0.99);
    }

    #[test]
    fn lead_is_silence_at_pace_of_sound_which_is_held_whole_until_release() {
        let tape = Tape::new(FORMAT);
        let seconds = 2.0 * BLOCK as f64 / SOURCE as f64;
        tape.lead(seconds);
        tape.rewind();
        assert!((tape.head() - seconds).abs() < 1e-9);
        let level = |block: Block| [block.frames[0][0], block.frames[BLOCK - 1][0]];
        for expected in [[0.0, 0.0], [0.0, 0.0]] {
            tape.record(&[[1.0; 2]; BLOCK]);
            assert_eq!(level(tape.take().unwrap()), expected);
        }
        scope(|scope| {
            let next = scope.spawn(|| level(tape.take().unwrap()));
            sleep(Duration::from_millis(200));
            assert!(!next.is_finished());
            tape.release();
            let [first, last] = next.join().unwrap();
            assert!(first == 0.0 && last > 0.99);
        });
        assert_eq!(level(tape.take().unwrap()), [1.0, 1.0]);
    }

    #[test]
    fn fill_goes_at_once_and_sound_is_left_out_until_open() {
        let tape = Tape::new(FORMAT);
        let seconds = 2.0 * BLOCK as f64 / SOURCE as f64;
        tape.fill(seconds);
        tape.rewind();
        assert!((tape.head() - seconds).abs() < 1e-9);
        for _ in 0..2 {
            assert_eq!(tape.take().unwrap().frames, [[0.0; 2]; BLOCK]);
        }
        tape.record(&[[1.0; 2]; BLOCK]);
        assert!(tape.take().unwrap().frames.is_empty());
        assert!(tape.holding());
        tape.open(0.0);
        scope(|scope| {
            let next = scope.spawn(|| tape.take().unwrap().frames);
            sleep(LOOK / 2);
            tape.record(&[[0.5; 2]; BLOCK]);
            let sound = next.join().unwrap();
            assert!(sound[0][0] == 0.0 && (0.49..=0.5).contains(&sound[BLOCK - 1][0]));
        });
        assert!(!tape.holding());
    }

    #[test]
    fn silent_renderer_is_lost_later_while_joined_and_never_during_cut() {
        let tape = Tape::new(FORMAT);
        tape.rewind();
        let past = |passed: Duration| tape.state().fed = Instant::now() - passed;
        past(LOST * 2);
        assert!(!tape.lost());
        tape.part();
        assert!(tape.lost());
        tape.rewind();
        past(STUCK * 2);
        assert!(tape.lost());
        tape.record(&[[0.5; 2]; BLOCK]);
        tape.shift(STUCK.as_secs_f64() * 2.0);
        tape.take().unwrap();
        scope(|scope| {
            scope.spawn(|| tape.take());
            sleep(Duration::from_millis(200));
            assert!(!tape.lost());
            tape.close();
        });
    }

    #[test]
    fn sound_lasts_only_from_end_of_pause_until_next_one() {
        let start = Instant::now();
        let packet = Duration::from_millis(10);
        let play = |before: Option<Stretch>, from: Instant| {
            let packets = (0..200).map(|index| from + packet * index);
            packets.fold(before, |before, now| Some(Stretch::grown(before, now)))
        };
        let length = Duration::from_secs(1);
        let first = play(None, start).unwrap();
        for (pause, lasts, resumed) in [(GAP / 2, true, true), (GAP * 2, false, false)] {
            let again = first.last + pause;
            assert_eq!(first.lasts(length, again), lasts);
            assert_eq!(
                Stretch::grown(Some(first), again).lasts(length, again),
                resumed
            );
            let later = play(Some(first), again).unwrap();
            assert!(later.lasts(length, again + packet * 200));
        }
    }

    #[test]
    fn closed_tape_ends_reading() {
        let tape = Tape::new(FORMAT);
        tape.close();
        assert!(tape.take().is_none());
    }
}
