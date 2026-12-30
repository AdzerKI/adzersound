use super::{Adapter, known};
use crate::Result;
use crate::format::{Format, Head};
use crate::lag::STEP;
use crate::upnp::PATIENCE;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::time::Duration;

const MAKERS: [&str; 2] = ["denon", "marantz"];
const PORT: u16 = 23;
const CHANNELS: &str = "OPINFINS";
const ACTIVE: char = '2';
const ANSWER: Duration = Duration::from_millis(400);
const SHALLOW: u16 = 16;
const LEAST: f64 = 0.3;
const EARLY: Duration = Duration::from_secs(25);

pub struct Denon;

impl Adapter for Denon {
    fn serves(&self, maker: &str) -> bool {
        MAKERS.iter().any(|known| maker.contains(known))
    }

    fn on_network(&self, address: IpAddr) -> Result<bool> {
        Ok(shows(address, "PW?", "PWON")? && shows(address, "SI?", "SINET")?)
    }

    fn sounding(&self, address: IpAddr) -> Result<bool> {
        Ok(signal(&ask(address, &format!("{CHANNELS} ?"))?))
    }

    fn head(&self, format: Format) -> Head {
        format.rf64()
    }

    fn reserve(&self, format: Format, measured: &[(Format, u32)]) -> Option<u32> {
        let scaled = |(other, reserve): &(Format, u32)| {
            (*reserve as f64 * other.bytes() as f64 / format.bytes() as f64) as u32
        };
        known(format, measured).or_else(|| measured.iter().map(scaled).max())
    }

    fn least(&self, format: Format) -> Option<f64> {
        (format.bits <= SHALLOW).then_some(LEAST)
    }

    fn early(&self) -> Option<Duration> {
        Some(EARLY)
    }

    fn rise(&self, format: Format) -> f64 {
        if format.bits > SHALLOW {
            2.0 * STEP
        } else {
            STEP
        }
    }
}

fn signal(answer: &str) -> bool {
    let mut lines = answer.split('\r');
    let channels = lines.find_map(|line| line.strip_prefix(CHANNELS));
    channels.is_none_or(|channels| channels.contains(ACTIVE))
}

fn shows(address: IpAddr, question: &str, expected: &str) -> Result<bool> {
    let answer = ask(address, question)?;
    Ok(answer.split('\r').any(|line| line == expected))
}

fn ask(address: IpAddr, question: &str) -> Result<String> {
    let mut stream = TcpStream::connect_timeout(&SocketAddr::new(address, PORT), PATIENCE)?;
    stream.set_read_timeout(Some(ANSWER))?;
    stream.write_all(format!("{question}\r").as_bytes())?;
    let mut answer = Vec::new();
    let mut part = [0; 512];
    loop {
        match stream.read(&mut part) {
            Ok(0) => break,
            Ok(size) => answer.extend(&part[..size]),
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                break;
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(String::from_utf8_lossy(&answer).into_owned())
}

#[cfg(test)]
mod tests {
    use super::signal;
    use crate::format::Format;
    use crate::receivers::adapter;

    #[test]
    fn receiver_without_active_input_channels_is_silent() {
        for (answer, expected) in [
            ("SYSDA PCM\rOPINFINS 22111111111111000000\r", true),
            ("SYSDA PCM\rOPINFINS 11111111111111000000\r", false),
            ("", true),
        ] {
            assert_eq!(signal(answer), expected);
        }
    }

    #[test]
    fn unmeasured_quality_takes_largest_reserve_in_bytes() {
        let (finest, usual) = (Format::new(192_000, 24), Format::new(48_000, 24));
        let middle = Format::new(96_000, 24);
        let measured = [(finest, 500), (usual, 2400)];
        for (maker, format, known, expected) in [
            ("denon", finest, &measured[..], Some(500)),
            ("marantz", middle, &measured[..], Some(1200)),
            ("denon", usual, &measured[..1], Some(2000)),
            ("denon", usual, &[], None),
        ] {
            assert_eq!(adapter(maker).reserve(format, known), expected);
        }
    }
}
