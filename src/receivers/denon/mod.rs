use super::{Adapter, known};
use crate::Result;
use crate::format::Format;
use crate::upnp::PATIENCE;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::time::Duration;

const MAKERS: [&str; 2] = ["denon", "marantz"];
const PORT: u16 = 23;
const ANSWER: Duration = Duration::from_millis(400);

pub struct Denon;

impl Adapter for Denon {
    fn serves(&self, maker: &str) -> bool {
        MAKERS.iter().any(|known| maker.contains(known))
    }

    fn on_network(&self, address: IpAddr) -> Result<bool> {
        Ok(shows(address, "PW?", "PWON")? && shows(address, "SI?", "SINET")?)
    }

    fn reserve(&self, format: Format, measured: &[(Format, u32)]) -> Option<u32> {
        let scaled = |(other, reserve): &(Format, u32)| {
            (*reserve as f64 * other.bytes() as f64 / format.bytes() as f64) as u32
        };
        known(format, measured).or_else(|| measured.iter().map(scaled).max())
    }
}

fn shows(address: IpAddr, question: &str, expected: &str) -> Result<bool> {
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
    Ok(String::from_utf8_lossy(&answer)
        .split('\r')
        .any(|line| line == expected))
}

#[cfg(test)]
mod tests {
    use crate::format::Format;
    use crate::receivers::adapter;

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
