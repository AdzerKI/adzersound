use std::f64::consts::TAU;

const SIZE: usize = 2048;
const EDGES: [u32; 12] = [1, 4, 8, 12, 14, 16, 18, 20, 22, 24, 48, 96];

pub struct Spectrum {
    rate: u32,
    window: Vec<f64>,
    block: Vec<f64>,
    power: Vec<f64>,
    blocks: usize,
}

impl Spectrum {
    pub fn new(rate: u32) -> Self {
        let turn = TAU / SIZE as f64;
        Self {
            rate,
            window: (0..SIZE)
                .map(|at| 0.5 - 0.5 * (turn * at as f64).cos())
                .collect(),
            block: Vec::with_capacity(SIZE),
            power: vec![0.0; (rate / 2000) as usize],
            blocks: 0,
        }
    }

    pub fn feed(&mut self, sample: f64) {
        self.block.push(sample * self.window[self.block.len()]);
        if self.block.len() == SIZE {
            for (index, power) in self.power.iter_mut().enumerate() {
                let tone = (index + 1) as f64 * 1000.0 / self.rate as f64;
                *power += strength(&self.block, tone);
            }
            self.block.clear();
            self.blocks += 1;
        }
    }

    pub fn bands(&self) -> Vec<(u32, u32, f64)> {
        EDGES
            .windows(2)
            .filter(|edges| edges[0] as usize <= self.power.len())
            .map(|edges| {
                let end = (edges[1] as usize - 1).min(self.power.len());
                let points = &self.power[edges[0] as usize - 1..end];
                let peak = points.iter().copied().fold(0.0, f64::max);
                let level = 10.0 * (peak / self.blocks.max(1) as f64).log10();
                (edges[0], edges[1], level)
            })
            .collect()
    }
}

fn strength(block: &[f64], tone: f64) -> f64 {
    let turn = 2.0 * (TAU * tone).cos();
    let (near, far) = block.iter().fold((0.0, 0.0), |(near, far), sample| {
        (sample + turn * near - far, near)
    });
    let full = SIZE as f64 / 4.0;
    (near * near + far * far - turn * near * far) / (full * full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tone_is_seen_at_its_level_only_in_its_band() {
        for rate in [44_100, 192_000] {
            let mut spectrum = Spectrum::new(rate);
            for at in 0..SIZE * 4 {
                spectrum.feed(0.1 * (TAU * 10_000.0 * at as f64 / rate as f64).sin());
            }
            for (from, to, level) in spectrum.bands() {
                if (from..to).contains(&10) {
                    assert!((level + 20.0).abs() < 0.1);
                } else {
                    assert!(level < -90.0, "{from}–{to}: {level}");
                }
            }
        }
    }
}
