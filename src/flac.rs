use crate::Result;
use crate::format::{CHANNELS, Codec, Format, Head, SOURCE, SPAN};
use crate::tape::BLOCK;
use flac_codec::metadata::{Block, SeekPoint, SeekTable, Streaminfo, write_blocks};
use flac_codec::stream::{
    ChannelAssignment, Frame, FrameHeader, FrameNumber, Independent, Subframe, SubframeWidth,
};
use std::num::NonZero;

pub const MIMES: [&str; 2] = ["audio/flac", "audio/x-flac"];
const PATH: &str = "/windows.flac";
const SNIFF: u32 = 5 * 65_536;

pub fn head(format: Format, mime: &'static str) -> Result<Head> {
    let form = form(format)?;
    let length = form.total_samples.map_or(0, NonZero::get);
    let start = SeekPoint::Defined {
        sample_offset: 0,
        byte_offset: 0,
        frame_samples: form.maximum_block_size,
    };
    let table = SeekTable {
        points: vec![start].try_into()?,
    };
    let mut header = Vec::new();
    write_blocks(&mut header, [Block::from(form), Block::from(table)])?;
    Ok(Head {
        codec: Codec::Flac,
        mime,
        path: PATH,
        length: None,
        seconds: length as f64 / format.rate as f64,
        opening: SNIFF as f64 / format.bytes() as f64,
        header,
    })
}

fn form(format: Format) -> Result<Streaminfo> {
    let block = (format.rate as usize * BLOCK / SOURCE as usize) as u16;
    let bits = (format.bits as u32).try_into();
    let span = NonZero::new(SPAN * format.rate as u64);
    Ok(Streaminfo {
        minimum_block_size: block,
        maximum_block_size: block,
        minimum_frame_size: None,
        maximum_frame_size: None,
        sample_rate: format.rate,
        channels: (CHANNELS as u8).try_into()?,
        bits_per_sample: bits.map_err(|_| "FLAC does not take these bits")?,
        total_samples: span.map(|span| span.min(Streaminfo::MAX_TOTAL_SAMPLES)),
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

    const DAYS: f64 = 4.0 * 24.0 * 3600.0;

    #[test]
    fn every_quality_is_the_same_sound_in_whole_blocks_which_lasts_days_and_winds() {
        for format in STEPS {
            let head = head(format, MIMES[0]).unwrap();
            assert!(head.length.is_none() && head.seconds > DAYS);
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
            let mut reader = FlacSampleReader::new(stream.as_slice()).unwrap();
            let blocks = reader.metadata();
            assert_eq!(blocks.get::<SeekTable>().unwrap().points.len(), 1);
            let length = blocks.streaminfo().total_samples.unwrap().get();
            assert_eq!(length as f64 / format.rate as f64, head.seconds);
            let mut heard = Vec::new();
            assert!(reader.read_to_end(&mut heard).is_err());
            assert_eq!(heard, sound[..block * 6]);
        }
    }

    #[test]
    fn opening_silence_holds_all_that_television_reads_before_playing() {
        for format in STEPS {
            let head = head(format, MIMES[0]).unwrap();
            let mut flac = Flac::new(format).unwrap();
            let frames = (head.opening * format.rate as f64).ceil() as usize;
            let frames = frames.next_multiple_of(flac.form.maximum_block_size as usize);
            let silence = vec![0; frames * CHANNELS as usize];
            let bytes = flac.encode(silence.into_iter()).unwrap();
            assert!(bytes.len() > SNIFF as usize, "{format:?}");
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
