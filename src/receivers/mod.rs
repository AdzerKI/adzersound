mod denon;

use crate::Result;
use crate::format::{Format, Head};
use crate::parameters::COMMON;
use std::net::IpAddr;

pub static ADAPTERS: [&dyn Adapter; 1] = [&denon::Denon];

pub trait Adapter: Send + Sync {
    fn makers(&self) -> &'static [&'static str];

    fn section(&self) -> &'static str;

    fn usual(&self) -> &'static str;

    fn on_network(&self, _address: IpAddr) -> Result<bool> {
        Ok(false)
    }

    fn sounding(&self, _address: IpAddr) -> Result<bool> {
        Ok(true)
    }

    fn head(&self, _format: Format) -> Option<Head> {
        None
    }

    fn reserve(&self, format: Format, measured: &[(Format, u32)]) -> Option<u32> {
        known(format, measured)
    }
}

struct Standard;

impl Adapter for Standard {
    fn makers(&self) -> &'static [&'static str] {
        &[]
    }

    fn section(&self) -> &'static str {
        COMMON
    }

    fn usual(&self) -> &'static str {
        ""
    }
}

pub fn adapter(maker: &str) -> &'static dyn Adapter {
    let maker = maker.to_lowercase();
    let made = |known: &&str| maker.contains(&known.to_lowercase());
    let own = ADAPTERS.iter().find(|it| it.makers().iter().any(made));
    own.map_or(&Standard, |own| *own)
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
    fn maker_without_adapter_is_never_taken_by_itself_and_keeps_only_own_measures() {
        let (finest, usual) = (Format::new(192_000, 24), Format::new(48_000, 24));
        let other = adapter("other");
        assert!(!other.on_network(Ipv4Addr::LOCALHOST.into()).unwrap());
        assert_eq!(other.reserve(finest, &[(finest, 500)]), Some(500));
        assert_eq!(other.reserve(usual, &[(finest, 500)]), None);
    }
}
