const CHANNELS: u16 = 2;
const HEADER: u64 = 80;
const SPAN: u64 = 7 * 24 * 3600;
pub const SOURCE: u32 = 48_000;
pub const RATES: [u32; 4] = [192_000, 96_000, 48_000, 44_100];
pub const DEPTHS: [u16; 3] = [24, 16, 8];
pub const STEPS: [Format; 5] = [
    Format::new(192_000, 24),
    Format::new(96_000, 24),
    Format::new(48_000, 24),
    Format::new(44_100, 16),
    Format::new(44_100, 8),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Format {
    pub rate: u32,
    pub bits: u16,
}

pub struct Head {
    pub mime: &'static str,
    pub length: u64,
    pub header: Vec<u8>,
}

impl Format {
    pub const fn new(rate: u32, bits: u16) -> Self {
        Self { rate, bits }
    }

    fn frame(self) -> u16 {
        CHANNELS * self.bits / 8
    }

    pub fn bytes(self) -> u32 {
        self.rate * self.frame() as u32
    }

    fn sound(self) -> u64 {
        SPAN * self.bytes() as u64
    }

    pub fn rf64(self) -> Head {
        let length = HEADER + self.sound();
        let mut header = Vec::with_capacity(HEADER as usize);
        header.extend(b"RF64");
        header.extend(u32::MAX.to_le_bytes());
        header.extend(b"WAVEds64");
        header.extend(28u32.to_le_bytes());
        header.extend((length - 8).to_le_bytes());
        header.extend(self.sound().to_le_bytes());
        header.extend((SPAN * self.rate as u64).to_le_bytes());
        header.extend(0u32.to_le_bytes());
        header.extend(b"fmt ");
        header.extend(16u32.to_le_bytes());
        header.extend(1u16.to_le_bytes());
        header.extend(CHANNELS.to_le_bytes());
        header.extend(self.rate.to_le_bytes());
        header.extend(self.bytes().to_le_bytes());
        header.extend(self.frame().to_le_bytes());
        header.extend(self.bits.to_le_bytes());
        header.extend(b"data");
        header.extend(u32::MAX.to_le_bytes());
        Head {
            mime: "audio/wav",
            length,
            header,
        }
    }

    pub fn encode(self, samples: &[f32]) -> Vec<u8> {
        let full = ((1u32 << (self.bits - 1)) - 1) as f32;
        let middle = if self.bits == 8 { 128 } else { 0 };
        let depth = self.bits as usize / 8;
        samples
            .iter()
            .flat_map(|&sample| {
                let dither = if self.bits < 24 && sample != 0.0 {
                    fastrand::f32() - fastrand::f32()
                } else {
                    0.0
                };
                let value = (sample * full + dither).round().clamp(-full, full) as i32 + middle;
                value.to_le_bytes().into_iter().take(depth)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_depth_keeps_silence_and_full_scale() {
        for (bits, expected) in [
            (24, vec![0, 0, 0, 0xff, 0xff, 0x7f, 0x01, 0, 0x80]),
            (16, vec![0, 0, 0xff, 0x7f, 0x01, 0x80]),
            (8, vec![128, 255, 1]),
        ] {
            assert_eq!(
                Format::new(44_100, bits).encode(&[0.0, 2.0, -2.0]),
                expected
            );
        }
    }

    #[test]
    fn dither_keeps_average_of_sound_below_one_step() {
        let quiet = vec![0.3 / 127.0; 40_000];
        let bytes = Format::new(44_100, 8).encode(&quiet);
        let sum: f64 = bytes.iter().map(|&byte| byte as f64 - 128.0).sum();
        assert!((sum / bytes.len() as f64 - 0.3).abs() < 0.03);
    }
}
