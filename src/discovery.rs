use crate::upnp::{Renderer, settle};
use crate::{Result, settings};
use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{scope, sleep};
use std::time::{Duration, Instant};

const GROUP: (Ipv4Addr, u16) = (Ipv4Addr::new(239, 255, 255, 250), 1900);
const KIND: &str = "urn:schemas-upnp-org:device:MediaRenderer:1";
const TRIES: usize = 3;
const ANSWERS: Duration = Duration::from_millis(1500);
const ROUND: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_secs(3);

#[derive(Clone, Default)]
pub struct Found(Arc<Search>);

#[derive(Default)]
struct Search {
    known: Mutex<Vec<Arc<Renderer>>>,
    sought: Mutex<bool>,
    call: Condvar,
}

impl Found {
    pub fn all(&self) -> Vec<Arc<Renderer>> {
        self.0.known.lock().unwrap().clone()
    }

    pub fn seek(&self) {
        *self.0.sought.lock().unwrap() = true;
        self.0.call.notify_one();
    }

    fn rest(&self) {
        let sought = self.0.sought.lock().unwrap();
        let waited = self.0.call.wait_timeout_while(sought, ROUND, |it| !*it);
        *waited.unwrap().0 = false;
    }

    pub fn pick(&self, id: &str) -> Option<Arc<Renderer>> {
        self.all().into_iter().find(|known| known.id == id)
    }

    pub fn run(&self) {
        loop {
            let known = self.all();
            let mut places: HashSet<String> =
                known.iter().map(|known| known.location.clone()).collect();
            places.extend(settings::receiver().map(|receiver| receiver.location));
            if known.is_empty() {
                self.refresh(&places);
            }
            for _ in 0..TRIES {
                places.extend(search());
                self.refresh(&places);
            }
            sleep(RETRY);
            if settings::receiver().is_some_and(|it| self.pick(&it.id).is_some()) {
                self.rest();
            }
        }
    }

    fn refresh(&self, places: &HashSet<String>) {
        let fresh: Vec<Arc<Renderer>> = scope(|scope| {
            let reads: Vec<_> = places
                .iter()
                .map(|place| scope.spawn(|| Renderer::read(place)))
                .collect();
            reads
                .into_iter()
                .filter_map(|read| read.join().ok()?.ok().map(Arc::new))
                .collect()
        });
        let chosen = settings::receiver();
        let place = chosen.as_ref().map(|chosen| chosen.location.as_str());
        let known = settle(fresh, &self.all(), place);
        *self.0.known.lock().unwrap() = known;
        if let Some(chosen) = &chosen
            && let Some(moved) = self.pick(&chosen.id)
            && moved.location != chosen.location
        {
            let _ = settings::set_location(&moved);
        }
    }
}

fn search() -> HashSet<String> {
    let addresses = if_addrs::get_if_addrs().unwrap_or_default();
    scope(|scope| {
        let asks: Vec<_> = addresses
            .iter()
            .filter(|interface| !interface.is_loopback())
            .filter_map(|interface| match interface.ip() {
                IpAddr::V4(address) => Some(scope.spawn(move || ask(address))),
                IpAddr::V6(_) => None,
            })
            .collect();
        asks.into_iter()
            .filter_map(|ask| ask.join().ok()?.ok())
            .flatten()
            .collect()
    })
}

fn ask(address: Ipv4Addr) -> Result<HashSet<String>> {
    let socket = UdpSocket::bind((address, 0))?;
    let question = format!(
        "M-SEARCH * HTTP/1.1\r\nHOST: {}:{}\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: {KIND}\r\n\r\n",
        GROUP.0, GROUP.1
    );
    let mut found = HashSet::new();
    let mut answer = [0; 2048];
    socket.send_to(question.as_bytes(), GROUP)?;
    let end = Instant::now() + ANSWERS;
    while let Some(rest) = end
        .checked_duration_since(Instant::now())
        .filter(|rest| !rest.is_zero())
    {
        socket.set_read_timeout(Some(rest))?;
        if let Ok((size, _)) = socket.recv_from(&mut answer) {
            found.extend(location(&String::from_utf8_lossy(&answer[..size])));
        }
    }
    Ok(found)
}

fn location(answer: &str) -> Option<String> {
    answer
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("location"))
        .map(|(_, value)| value.trim().to_owned())
}
