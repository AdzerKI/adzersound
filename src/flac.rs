use crate::Result;
use crate::format::{CHANNELS, Codec, Format, Head, SOURCE, SPAN};
use crate::tape::BLOCK;
use flac_codec::metadata::{Block, Streaminfo, write_blocks};
use flac_codec::stream::{
    ChannelAssignment, Frame, FrameHeader, FrameNumber, Independent, Subframe, SubframeWidth,
};

pub const MIMES: [&str; 2] = ["audio/flac", "audio/x-flac"];
const PATH: &str = "/windows.flac";

pub fn head(format: Format, mime: &'static str) -> Result<Head> {
    let mut header = Vec::new();
    write_blocks(&mut header, [Block::from(form(format)?)])?;
    Ok(Head {
        codec: Codec::Flac,
        mime,
        path: PATH,
        length: None,
        seconds: SPAN as f64,
        header,
    })
}

fn form(format: Format) -> Result<Streaminfo> {
    let block = (format.rate as usize * BLOCK / SOURCE as usize) as u16;
    let bits = (format.bits as u32).try_into();
    Ok(Streaminfo {
        minimum_block_size: block,
        maximum_block_size: block,
        minimum_frame_size: None,
        maximum_frame_size: None,
        sample_rate: format.rate,
        channels: (CHANNELS as u8).try_into()?,
        bits_per_sample: bits.map_err(|_| "FLAC does not take these bits")?,
        total_samples: None,
        md5: None,
    })
}

pub struct Flac {
    form: Streaminfo,
    number: u64,
    samples: Vec<i32>,
}

impl Flac {
    pub fn new(format: Format) -> Result<Self> {
        Ok(Self {
            form: form(format)?,
            number: 0,
            samples: Vec::new(),
        })
    }

    pub fn encode(&mut self, sound: impl Iterator<Item = i32>) -> Result<Vec<u8>> {
        self.samples.extend(sound);
        let block = self.form.maximum_block_size;
        let length = block as usize * CHANNELS as usize;
        let whole = self.samples.len() - self.samples.len() % length;
        let mut bytes = Vec::new();
        for sound in self.samples[..whole].chunks(length) {
            let channel = |channel: u16| {
                let samples = sound.iter().skip(channel as usize);
                SubframeWidth::Common(Subframe::Verbatim {
                    samples: samples.step_by(CHANNELS as usize).copied().collect(),
                    wasted_bps: 0,
                })
            };
            let header = FrameHeader {
                blocking_strategy: false,
                block_size: block.try_into()?,
                sample_rate: self.form.sample_rate.try_into()?,
                channel_assignment: ChannelAssignment::Independent(Independent::Stereo),
                bits_per_sample: self.form.bits_per_sample.into(),
                frame_number: FrameNumber(self.number),
            };
            let subframes = (0..CHANNELS).map(channel).collect();
            Frame { header, subframes }.write_subset(&mut bytes)?;
            self.number += 1;
        }
        self.samples.drain(..whole);
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::STEPS;
    use flac_codec::decode::FlacSampleReader;

    #[test]
    fn every_quality_is_the_same_sound_in_whole_blocks_without_end() {
        for format in STEPS {
            let head = head(format, MIMES[0]).unwrap();
            assert!(head.length.is_none() && head.header[21] & 0x0F == 0);
            assert_eq!(head.header[22..26], [0; 4]);
            let (mut flac, mut stream) = (Flac::new(format).unwrap(), head.header);
            let block = flac.form.maximum_block_size as usize;
            let loud = (1 << (format.bits - 1)) - 1;
            let (mut sound, mut size) = (Vec::new(), 0);
            for portion in [block * 2 - 6, 10, block * 4, 2] {
                let end = size + portion;
                let part: Vec<i32> = (size..end)
                    .map(|at| ((at as f64 / 9.0).sin() * loud as f64) as i32)
                    .collect();
                size = end;
                stream.extend(flac.encode(part.iter().copied()).unwrap());
                sound.extend(part);
            }
            let mut heard = Vec::new();
            let mut reader = FlacSampleReader::new(stream.as_slice()).unwrap();
            reader.read_to_end(&mut heard).unwrap();
            assert_eq!(heard, sound[..block * 6]);
        }
    }

    #[test]
    fn silence_takes_as_many_bytes_as_sound() {
        for format in STEPS {
            let seconds = 2;
            let samples = vec![0; (format.rate * seconds) as usize * CHANNELS as usize];
            let bytes = Flac::new(format).unwrap().encode(samples.into_iter());
            let part = bytes.unwrap().len() as f64 / (format.bytes() * seconds) as f64;
            assert!((0.99..1.05).contains(&part), "{format:?}: {part}");
        }
    }
}
