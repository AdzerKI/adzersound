mod denon;

use crate::Result;
use crate::format::{Format, Head};
use std::net::IpAddr;
use std::time::Duration;

const ADAPTERS: [&dyn Adapter; 1] = [&denon::Denon];
const LEAST: f64 = 1.4;
const RISE: f64 = 0.3;

pub trait Adapter: Send + Sync {
    fn serves(&self, maker: &str) -> bool;

    fn on_network(&self, _address: IpAddr) -> Result<bool> {
        Ok(false)
    }

    fn sounding(&self, _address: IpAddr) -> Result<bool> {
        Ok(true)
    }

    fn head(&self, format: Format) -> Head {
        format.riff()
    }

    fn reserve(&self, format: Format, measured: &[(Format, u32)]) -> Option<u32> {
        known(format, measured)
    }

    fn least(&self, _format: Format) -> Option<f64> {
        Some(LEAST)
    }

    fn early(&self) -> Option<Duration> {
        None
    }

    fn rise(&self, _format: Format) -> f64 {
        RISE
    }
}

struct Standard;

impl Adapter for Standard {
    fn serves(&self, _maker: &str) -> bool {
        true
    }
}

pub fn adapter(maker: &str) -> &'static dyn Adapter {
    let own = ADAPTERS.into_iter().find(|adapter| adapter.serves(maker));
    own.unwrap_or(&Standard)
}

fn known(format: Format, measured: &[(Format, u32)]) -> Option<u32> {
    let own = measured.iter().find(|(known, _)| *known == format);
    own.map(|(_, reserve)| *reserve)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn maker_without_adapter_is_never_taken_by_itself_keeps_only_own_measures_and_may_be_cut() {
        let (finest, usual) = (Format::new(192_000, 24), Format::new(48_000, 24));
        let other = adapter("other");
        assert!(!other.on_network(Ipv4Addr::LOCALHOST.into()).unwrap());
        assert_eq!(other.least(finest), Some(LEAST));
        assert_eq!(other.reserve(finest, &[(finest, 500)]), Some(500));
        assert_eq!(other.reserve(usual, &[(finest, 500)]), None);
    }
}
