use crate::flac::Flac;
use crate::format::{Codec, Head, SOURCE};
use crate::hum::Hum;
use crate::tape::{BLOCK, Frame, LOST, STUCK, Tape};
use crate::{Result, lag};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Adjustable, Async, FixedAsync, Resampler, SincInterpolationParameters};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(20);
const REACH: f64 = 1.0 + 2.0 * lag::LIMIT;

pub fn start(tape: Arc<Tape>, head: Head) -> Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    thread::spawn(move || {
        #[cfg(windows)]
        let _urgent = crate::urgent::Urgent::enter();
        while !tape.closed() {
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = answer(stream, &tape, &head);
                    tape.part();
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => thread::sleep(POLL),
                Err(_) => tape.close(),
            }
        }
    });
    Ok(port)
}

fn answer(mut stream: TcpStream, tape: &Tape, head: &Head) -> Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(LOST))?;
    stream.set_write_timeout(Some(STUCK))?;
    let mut request = String::new();
    let mut lines = BufReader::new(stream.try_clone()?);
    while lines.read_line(&mut request)? > 2 {}
    let size = match head.length {
        Some(length) => format!("Content-Length: {length}"),
        None => "Connection: close".to_owned(),
    };
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nTransferMode.dlna.org: Streaming\r\n{size}\r\n\r\n",
        head.mime
    )?;
    if !request.starts_with("GET ") {
        return Ok(());
    }
    stream.write_all(&head.header)?;
    tape.rewind();
    let mut resampler = resampler(tape.format.rate)?;
    let mut shaped = vec![0.0; resampler.output_frames_max() * 2];
    let mut hum = Hum::new(tape.format.bits);
    let mut flac = match head.codec {
        Codec::Wav => None,
        Codec::Flac => Some(Flac::new(tape.format)?),
    };
    while let Some(mut block) = tape.take() {
        if block.frames.is_empty() {
            if gone(&stream)? {
                tape.open(0.0);
            }
            continue;
        }
        hum.fill(&mut block.frames);
        resampler.set_resample_ratio_relative(block.ratio, true)?;
        let count = shape(&mut resampler, &block.frames, &mut shaped)?;
        let sound = &shaped[..count * 2];
        let bytes = match &mut flac {
            Some(flac) => flac.encode(tape.format.whole(sound))?,
            None => tape.format.encode(sound),
        };
        stream.write_all(&bytes)?;
        tape.sent(count);
    }
    Ok(())
}

fn gone(stream: &TcpStream) -> Result<bool> {
    stream.set_nonblocking(true)?;
    let heard = stream.peek(&mut [0]);
    stream.set_nonblocking(false)?;
    Ok(match heard {
        Ok(size) => size == 0,
        Err(error) => error.kind() != ErrorKind::WouldBlock,
    })
}

fn resampler(rate: u32) -> Result<Async<f32>> {
    let sinc = SincInterpolationParameters::default();
    Ok(Async::new_sinc(
        rate as f64 / SOURCE as f64,
        REACH,
        &sinc,
        BLOCK,
        2,
        FixedAsync::Input,
    )?)
}

fn shape(resampler: &mut Async<f32>, frames: &[Frame], shaped: &mut [f32]) -> Result<usize> {
    let room = shaped.len() / 2;
    let input = InterleavedSlice::new(frames.as_flattened(), 2, frames.len())?;
    let mut output = InterleavedSlice::new_mut(shaped, 2, room)?;
    Ok(resampler.process_into_buffer(&input, &mut output, None)?.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{Format, RATES};
    use crate::spectrum::Spectrum;
    use std::f64::consts::TAU;
    use std::io::Read;

    const FINEST: Format = Format::new(192_000, 24);

    #[test]
    fn renderer_gets_header_and_recorded_sound() {
        let tape = Arc::new(Tape::new(FINEST));
        let sent = FINEST.rf64();
        let (mime, length) = (sent.mime, sent.length.unwrap());
        let port = start(tape.clone(), sent).unwrap();
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        write!(stream, "GET / HTTP/1.1\r\nHost: test\r\n\r\n").unwrap();
        let mut lines = BufReader::new(stream);
        let mut head = String::new();
        while lines.read_line(&mut head).unwrap() > 2 {}
        assert!(head.contains(mime) && head.contains(&length.to_string()));
        let mut wave = [0; 80];
        lines.read_exact(&mut wave).unwrap();
        assert_eq!(wave[28..36], (length - 80).to_le_bytes());
        assert_eq!(wave[60..64], FINEST.rate.to_le_bytes());
        let source = tape.clone();
        thread::spawn(move || {
            while !source.closed() {
                source.record(&[[0.5, -0.25]; BLOCK]);
                thread::sleep(POLL);
            }
        });
        let mut sound = vec![0; BLOCK * 4 * 2 * 6];
        lines.read_exact(&mut sound).unwrap();
        for (sample, level) in sound[sound.len() - 6..].chunks(3).zip([0.5, -0.25]) {
            let value = i32::from_le_bytes([0, sample[0], sample[1], sample[2]]) >> 8;
            assert!((value as f32 / 8_388_607.0 - level).abs() < 1e-3);
        }
        tape.close();
    }

    #[test]
    fn renderer_that_left_during_hold_gives_way_to_next_request() {
        let tape = Arc::new(Tape::new(FINEST));
        tape.fill(BLOCK as f64 / 48_000.0);
        let port = start(tape.clone(), FINEST.riff()).unwrap();
        for _ in 0..2 {
            let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            write!(stream, "GET / HTTP/1.1\r\nHost: test\r\n\r\n").unwrap();
            stream.read_exact(&mut [0; 4096]).unwrap();
            let source = tape.clone();
            thread::spawn(move || {
                for _ in 0..50 {
                    source.record(&[[0.5; 2]; BLOCK]);
                    thread::sleep(POLL);
                }
            });
        }
        tape.close();
    }

    #[test]
    fn steered_tone_reaches_every_rate_at_its_level_without_mirrors() {
        const TONE: f64 = 15_000.0;
        for rate in RATES {
            for ratio in [1.0 - lag::LIMIT, 1.0, 1.0 + lag::LIMIT] {
                let mut resampler = resampler(rate).unwrap();
                resampler.set_resample_ratio_relative(ratio, false).unwrap();
                let mut shaped = vec![0.0; resampler.output_frames_max() * 2];
                let mut spectrum = Spectrum::new(rate);
                for start in 0..40 {
                    let frames: Vec<Frame> = (start * BLOCK..(start + 1) * BLOCK)
                        .map(|at| at as f64 * TONE * ratio / SOURCE as f64)
                        .map(|turns| [(TAU * turns).sin() as f32; 2])
                        .collect();
                    let count = shape(&mut resampler, &frames, &mut shaped).unwrap();
                    if start > 0 {
                        let sound = shaped[..count * 2].iter().step_by(2);
                        sound.for_each(|&sample| spectrum.feed(sample as f64));
                    }
                }
                for (from, to, level) in spectrum.bands() {
                    if (from..to).contains(&15) {
                        assert!(level.abs() < 0.2, "{rate}: {level}");
                    } else if from >= SOURCE / 2000 {
                        assert!(level < -100.0, "{rate}: {from}–{to} {level}");
                    }
                }
            }
        }
    }
}
