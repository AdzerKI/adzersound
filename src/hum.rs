use crate::format::SOURCE;
use crate::tape::{AUDIBLE, Frame};
use std::f32::consts::TAU;

const TONE: f32 = 10.0;
const LEVEL: f32 = 0.008;
const RISE: f32 = 0.25;
const DEPTH: u16 = 16;

pub struct Hum {
    used: bool,
    turn: f32,
    gain: f32,
}

impl Hum {
    pub fn new(bits: u16) -> Self {
        Self {
            used: bits >= DEPTH,
            turn: 0.0,
            gain: 0.0,
        }
    }

    pub fn fill(&mut self, frames: &mut [Frame]) {
        let still = |sample: &f32| sample.abs() <= AUDIBLE;
        let quiet = self.used && frames.iter().flatten().all(still);
        let step = 1.0 / (RISE * SOURCE as f32);
        for frame in frames {
            self.gain += (quiet as u8 as f32 - self.gain).clamp(-step, step);
            self.turn = (self.turn + TONE / SOURCE as f32).fract();
            let tone = LEVEL * self.gain * (TAU * self.turn).sin();
            frame.iter_mut().for_each(|sample| *sample += tone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tape::BLOCK;

    #[test]
    fn pause_carries_smooth_tone_and_music_stays_as_it_was() {
        for (bits, level) in [(24, LEVEL), (16, LEVEL), (8, 0.0)] {
            let mut hum = Hum::new(bits);
            let mut play = |sample: f32| {
                let mut frames = vec![[sample; 2]; SOURCE as usize];
                frames.chunks_mut(BLOCK).for_each(|frames| hum.fill(frames));
                frames
            };
            let pause = play(0.0);
            let peak = pause.iter().map(|frame| frame[0]).fold(0.0, f32::max);
            assert!((peak - level).abs() < level / 100.0 + f32::EPSILON);
            let jump = pause.windows(2).map(|pair| (pair[1][0] - pair[0][0]).abs());
            assert!(jump.fold(0.0, f32::max) < LEVEL / 100.0);
            assert_eq!(play(0.5).last(), Some(&[0.5; 2]));
        }
    }
}
