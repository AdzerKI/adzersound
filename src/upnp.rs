use crate::format::{Codec, Format, Head};
use crate::receivers::{Adapter, adapter};
use crate::{Result, flac, parameters};
use roxmltree::{Document, Node};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};
use ureq::Agent;

pub const PATIENCE: Duration = Duration::from_secs(3);
const PLACES: usize = 4;
const HTTP: u16 = 80;
const AGENT: &str = env!("CARGO_PKG_NAME");
const RENDERER: &str = "urn:schemas-upnp-org:device:MediaRenderer:";
const TRANSPORT: &str = "urn:schemas-upnp-org:service:AVTransport:";
const RENDERING: &str = "urn:schemas-upnp-org:service:RenderingControl:";
const CONNECTION: &str = "urn:schemas-upnp-org:service:ConnectionManager:";
const INSTANCE: &str = "<InstanceID>0</InstanceID>";
const WAVES: [&str; 4] = ["audio/wav", "audio/x-wav", "audio/wave", "audio/vnd.wave"];
const MASTER: &str = "<Channel>Master</Channel>";

pub struct Renderer {
    pub id: String,
    pub name: String,
    pub location: String,
    pub adapter: &'static dyn Adapter,
    seen: Instant,
    address: SocketAddr,
    transport: Service,
    rendering: Service,
    connection: Option<Service>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Receiver {
    pub id: String,
    pub name: String,
    pub places: Vec<String>,
}

struct Service {
    kind: String,
    url: String,
}

#[derive(Debug, PartialEq)]
pub struct Position {
    pub uri: String,
    pub seconds: Option<u64>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Volume {
    pub level: u8,
    pub muted: bool,
}

impl Renderer {
    pub fn read(location: &str) -> Result<Self> {
        Self::parse(
            location,
            &agent().get(location).call()?.body_mut().read_to_string()?,
        )
    }

    fn parse(location: &str, page: &str) -> Result<Self> {
        let document = Document::parse(page)?;
        let base = text(document.root_element(), "URLBase").unwrap_or(location);
        let device = typed(document.root(), "deviceType", RENDERER)?;
        let service = |kind| -> Result<Service> {
            let node = typed(device, "serviceType", kind)?;
            Ok(Service {
                kind: need(node, "serviceType")?.to_owned(),
                url: join(base, need(node, "controlURL")?),
            })
        };
        let maker = text(device, "manufacturer").unwrap_or_default();
        let address = address(authority(location))?;
        let name = need(device, "friendlyName")?;
        let plain = name.strip_suffix(&format!("({})", address.ip()));
        let plain = plain.map(str::trim_end).filter(|plain| !plain.is_empty());
        Ok(Self {
            id: need(device, "UDN")?.to_owned(),
            name: plain.unwrap_or(name).to_owned(),
            location: location.to_owned(),
            adapter: adapter(maker),
            seen: Instant::now(),
            address,
            transport: service(TRANSPORT)?,
            rendering: service(RENDERING)?,
            connection: service(CONNECTION).ok(),
        })
    }

    pub fn head(&self, format: Format, codec: Codec) -> Result<Head> {
        let own = || self.adapter.head(format);
        match codec {
            Codec::Wav => Ok(own().unwrap_or_else(|| format.riff())),
            Codec::Flac => flac::head(format, self.flac().unwrap_or(flac::MIMES[0])),
        }
    }

    pub fn codecs(&self, format: Format) -> Vec<Codec> {
        if let Some(own) = self.adapter.head(format) {
            return vec![own.codec];
        }
        let wave = self.named(&WAVES).is_some();
        match self.flac() {
            Some(_) if wave => vec![Codec::Wav, Codec::Flac],
            Some(_) => vec![Codec::Flac, Codec::Wav],
            None => vec![Codec::Wav],
        }
    }

    fn flac(&self) -> Option<&'static str> {
        self.named(&flac::MIMES)
    }

    fn named(&self, mimes: &[&'static str]) -> Option<&'static str> {
        let known = self.kinds().ok()?;
        let known = |mime: &&str| known.iter().any(|kind| kind == mime);
        mimes.iter().copied().find(known)
    }

    pub fn stopped(&self) -> bool {
        self.idle(None).unwrap_or(false)
    }

    fn kinds(&self) -> Result<Vec<String>> {
        let connection = self.connection.as_ref().ok_or("no ConnectionManager")?;
        let sink = value(&connection.ask("GetProtocolInfo", "")?, "Sink")?;
        let kinds = sink.split(',').filter_map(|it| it.split(':').nth(2));
        Ok(kinds.map(str::to_owned).collect())
    }

    pub fn remembered(&self, memory: &[Receiver]) -> Receiver {
        let known = memory.iter().filter(|known| known.id == self.id);
        let known = known.flat_map(|known| &known.places);
        let earlier = known.filter(|place| **place != self.location);
        let places = [&self.location].into_iter().chain(earlier);
        Receiver {
            id: self.id.clone(),
            name: self.name.clone(),
            places: places.take(PLACES).cloned().collect(),
        }
    }

    pub fn link(&self, codec: Codec) -> String {
        let link = format!("{} {}", self.id, self.address.ip());
        match codec {
            Codec::Wav => link,
            Codec::Flac => format!("{link} {}", codec.name()),
        }
    }

    pub fn local(&self) -> Result<IpAddr> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        socket.connect(self.address)?;
        Ok(socket.local_addr()?.ip())
    }

    pub fn play(&self, uri: &str, mime: &str, title: &str) -> Result<()> {
        let title = escape(title);
        let item = format!(
            "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
             xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\"><item id=\"1\" parentID=\"0\" restricted=\"0\">\
             <dc:title>{title}</dc:title><upnp:class>object.item.audioItem.musicTrack</upnp:class>\
             <res protocolInfo=\"http-get:*:{mime}:*\">{uri}</res></item></DIDL-Lite>"
        );
        let item = escape(&item);
        self.transport.call(
            "SetAVTransportURI",
            &format!(
                "<CurrentURI>{uri}</CurrentURI><CurrentURIMetaData>{item}</CurrentURIMetaData>"
            ),
        )?;
        self.transport.call("Play", "<Speed>1</Speed>").map(drop)
    }

    pub fn stop(&self) -> Result<()> {
        self.transport.call("Stop", "").map(drop)
    }

    pub fn position(&self) -> Result<Position> {
        place(&self.transport.call("GetPositionInfo", "")?)
    }

    pub fn volume(&self) -> Result<Volume> {
        let level = self.rendering.call("GetVolume", MASTER)?;
        let muted = self.rendering.call("GetMute", MASTER)?;
        Ok(Volume {
            level: value(&level, "CurrentVolume")?.parse()?,
            muted: value(&muted, "CurrentMute")? == "1",
        })
    }

    pub fn set_volume(&self, volume: Volume) -> Result<()> {
        let level = format!("{MASTER}<DesiredVolume>{}</DesiredVolume>", volume.level);
        let muted = format!("{MASTER}<DesiredMute>{}</DesiredMute>", volume.muted as u8);
        self.rendering.call("SetVolume", &level)?;
        self.rendering.call("SetMute", &muted).map(drop)
    }

    pub fn sounding(&self) -> Result<bool> {
        self.adapter.sounding(self.address.ip())
    }

    pub fn free(&self, own: Option<&str>) -> Result<bool> {
        Ok(self.adapter.on_network(self.address.ip())? && self.idle(own)?)
    }

    fn idle(&self, own: Option<&str>) -> Result<bool> {
        let state = self.transport.call("GetTransportInfo", "")?;
        let state = value(&state, "CurrentTransportState")?;
        let playing = matches!(state.as_str(), "PLAYING" | "TRANSITIONING");
        Ok(!playing || own == Some(self.position()?.uri.as_str()))
    }
}

pub fn settle(
    mut fresh: Vec<Arc<Renderer>>,
    known: &[Arc<Renderer>],
    memory: &[Receiver],
) -> Vec<Arc<Renderer>> {
    let offline = parameters::current().common.offline;
    let late = known.iter().filter(|old| old.seen.elapsed() < offline);
    let late = late.filter(|old| fresh.iter().all(|it| it.id != old.id));
    fresh.extend(late.cloned().collect::<Vec<_>>());
    let away = |it: &Renderer| {
        let own = memory.iter().find(|known| known.id == it.id);
        own.is_none_or(|own| own.places.first() != Some(&it.location))
    };
    fresh.sort_by(|one, other| {
        (&one.name, &one.id, away(one)).cmp(&(&other.name, &other.id, away(other)))
    });
    fresh.dedup_by(|one, other| one.id == other.id);
    fresh
}

impl Service {
    fn call(&self, action: &str, arguments: &str) -> Result<String> {
        self.ask(action, &format!("{INSTANCE}{arguments}"))
    }

    fn ask(&self, action: &str, arguments: &str) -> Result<String> {
        let kind = &self.kind;
        let body = format!(
            "<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
             s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{kind}\">\
             {arguments}</u:{action}></s:Body></s:Envelope>"
        );
        let mut answer = agent()
            .post(&self.url)
            .header("Content-Type", "text/xml; charset=\"utf-8\"")
            .header("SOAPACTION", format!("\"{kind}#{action}\""))
            .send(body)?;
        Ok(answer.body_mut().read_to_string()?)
    }
}

fn agent() -> Agent {
    Agent::config_builder()
        .timeout_global(Some(PATIENCE))
        .proxy(None)
        .user_agent(AGENT)
        .build()
        .into()
}

fn text<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.children()
        .find(|child| child.tag_name().name() == name)
        .and_then(|child| child.text())
        .map(str::trim)
}

fn need<'a>(node: Node<'a, '_>, name: &str) -> Result<&'a str> {
    text(node, name).ok_or_else(|| format!("receiver description without {name}").into())
}

fn typed<'a, 'b>(root: Node<'a, 'b>, name: &str, kind: &str) -> Result<Node<'a, 'b>> {
    root.descendants()
        .find(|node| text(*node, name).is_some_and(|value| value.starts_with(kind)))
        .ok_or_else(|| format!("receiver description without {kind}").into())
}

fn value(answer: &str, name: &str) -> Result<String> {
    Document::parse(answer)?
        .descendants()
        .find(|node| node.tag_name().name() == name)
        .map(|node| node.text().unwrap_or_default().to_owned())
        .ok_or_else(|| format!("receiver answer without {name}").into())
}

fn place(answer: &str) -> Result<Position> {
    let time = value(answer, "RelTime")?;
    let whole = time.split('.').next().unwrap_or_default();
    Ok(Position {
        uri: value(answer, "TrackURI")?,
        seconds: whole.split(':').try_fold(0, |total, part| {
            part.parse::<u64>().ok().map(|value| total * 60 + value)
        }),
    })
}

fn authority(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest)
}

fn address(authority: &str) -> Result<SocketAddr> {
    let mut found = if authority.contains(':') {
        authority.to_socket_addrs()?
    } else {
        (authority, HTTP).to_socket_addrs()?
    };
    Ok(found.next().ok_or("no receiver address")?)
}

fn join(base: &str, path: &str) -> String {
    if path.contains("://") {
        return path.to_owned();
    }
    let host = authority(base);
    let folder = match base.split_once(host) {
        Some((_, place)) if !path.starts_with('/') => {
            place.rsplit_once('/').map_or("", |(folder, _)| folder)
        }
        _ => "",
    };
    format!("http://{host}{folder}/{}", path.trim_start_matches('/'))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::spawn;

    fn renderer(location: &str) -> Renderer {
        Renderer::parse(location, &description("", "/")).unwrap()
    }

    fn answer(listener: TcpListener, page: String) {
        for stream in listener.incoming() {
            let (mut stream, mut asked, mut part) = (stream.unwrap(), Vec::new(), [0; 1024]);
            while !asked.ends_with(b"</s:Envelope>") {
                let size = stream.read(&mut part).unwrap();
                assert!(size > 0, "request is cut");
                asked.extend_from_slice(&part[..size]);
            }
            let size = page.len();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n{page}"
            )
            .unwrap();
        }
    }

    #[test]
    fn only_stream_of_another_sender_makes_receiver_busy() {
        let own = "http://10.0.0.1:5000/windows.wav";
        for (state, uri, free) in [
            ("STOPPED", "http://10.0.0.9/song", true),
            ("PLAYING", "http://10.0.0.9/song", false),
            ("PLAYING", own, true),
        ] {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let location = format!("http://{}/all.xml", listener.local_addr().unwrap());
            let page = format!(
                "<a><CurrentTransportState>{state}</CurrentTransportState>\
                 <TrackURI>{uri}</TrackURI><RelTime>0:00:07</RelTime></a>"
            );
            spawn(move || answer(listener, page));
            assert_eq!(renderer(&location).idle(Some(own)).unwrap(), free);
        }
    }

    #[test]
    fn wave_goes_first_unless_equipment_names_only_flac() {
        let format = Format::new(96_000, 24);
        for (sink, codecs, mime) in [
            (
                "http-get:*:audio/wav:*,http-get:*:audio/flac:*",
                &[Codec::Wav, Codec::Flac][..],
                "audio/flac",
            ),
            (
                "http-get:*:audio/x-flac:DLNA.ORG_OP=01",
                &[Codec::Flac, Codec::Wav],
                "audio/x-flac",
            ),
            ("http-get:*:audio/wav:*", &[Codec::Wav], "audio/flac"),
        ] {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let location = format!("http://{}/all.xml", listener.local_addr().unwrap());
            let page = format!("<a><Source/><Sink>{sink}</Sink></a>");
            spawn(move || answer(listener, page));
            let renderer = renderer(&location);
            assert_eq!(renderer.codecs(format), codecs);
            assert_eq!(renderer.head(format, Codec::Flac).unwrap().mime, mime);
        }
    }

    #[test]
    fn receiver_answering_at_two_addresses_stays_at_its_own() {
        let (cable, wireless) = ("http://10.0.0.2/all.xml", "http://10.0.0.3/all.xml");
        for own in [cable, wireless] {
            let fresh = [cable, wireless].map(|place| Arc::new(renderer(place)));
            let known = settle(fresh.into(), &[], &[renderer(own).remembered(&[])]);
            assert_eq!(known.len(), 1);
            assert_eq!(known[0].location, own);
        }
    }

    #[test]
    fn receiver_is_remembered_with_its_latest_places() {
        let place = |number: usize| format!("http://10.0.0.{number}/all.xml");
        let mut memory = Vec::new();
        for (number, expected) in [
            (1, vec![1]),
            (2, vec![2, 1]),
            (1, vec![1, 2]),
            (3, vec![3, 1, 2]),
            (4, vec![4, 3, 1, 2]),
            (5, vec![5, 4, 3, 1]),
        ] {
            memory = vec![renderer(&place(number)).remembered(&memory)];
            let expected: Vec<_> = expected.into_iter().map(place).collect();
            assert_eq!(memory[0].places, expected);
        }
    }

    #[test]
    fn receiver_missing_one_answer_stays_until_it_moves_or_is_gone() {
        let (cable, wireless) = ("http://10.0.0.2/all.xml", "http://10.0.0.3/all.xml");
        let gone = Renderer {
            seen: Instant::now() - parameters::current().common.offline,
            ..renderer(cable)
        };
        for (known, fresh, expected) in [
            (renderer(cable), None, Some(cable)),
            (renderer(cable), Some(wireless), Some(wireless)),
            (gone, None, None),
        ] {
            let fresh = fresh.map(|place| Arc::new(renderer(place)));
            let memory = [known.remembered(&[])];
            let settled = settle(Vec::from_iter(fresh), &[Arc::new(known)], &memory);
            let places: Vec<_> = settled.iter().map(|it| it.location.as_str()).collect();
            assert_eq!(places, Vec::from_iter(expected));
        }
    }

    fn description(base: &str, folder: &str) -> String {
        format!(
            "<root xmlns=\"urn:schemas-upnp-org:device-1-0\">{base}<device>\
             <deviceType>urn:example:device:Box:1</deviceType><UDN>uuid:box</UDN><deviceList><device>\
             <deviceType>{RENDERER}1</deviceType><friendlyName>Зал &amp; кухня</friendlyName><UDN>uuid:sound</UDN><serviceList>\
             <service><serviceType>{TRANSPORT}1</serviceType><controlURL>{folder}move</controlURL></service>\
             <service><serviceType>{RENDERING}2</serviceType><controlURL>{folder}loud</controlURL></service>\
             <service><serviceType>{CONNECTION}1</serviceType><controlURL>{folder}join</controlURL></service>\
             </serviceList></device></deviceList></device></root>"
        )
    }

    #[test]
    fn nested_renderer_is_read_with_its_control_addresses() {
        let base = "<URLBase>http://10.0.0.3:90</URLBase>";
        for (base, folder, expected) in [
            ("", "/control/", "http://10.0.0.2:80/control/move"),
            ("", "control/", "http://10.0.0.2:80/desc/control/move"),
            (base, "control/", "http://10.0.0.3:90/control/move"),
            ("", "http://10.0.0.4/", "http://10.0.0.4/move"),
        ] {
            let page = description(base, folder);
            let found = Renderer::parse("http://10.0.0.2:80/desc/all.xml", &page).unwrap();
            assert_eq!(
                (found.id.as_str(), found.name.as_str()),
                ("uuid:sound", "Зал & кухня")
            );
            assert_eq!(found.transport.url, expected);
            assert_eq!(found.rendering.kind, format!("{RENDERING}2"));
        }
    }

    #[test]
    fn name_goes_without_own_address_at_its_end() {
        for (named, shown) in [
            ("Зал (телевизор)(10.0.0.2)", "Зал (телевизор)"),
            ("Зал (10.0.0.2)", "Зал"),
            ("Зал (10.0.0.3)", "Зал (10.0.0.3)"),
            ("(10.0.0.2)", "(10.0.0.2)"),
        ] {
            let page = description("", "/").replace("Зал &amp; кухня", named);
            let found = Renderer::parse("http://10.0.0.2/all.xml", &page).unwrap();
            assert_eq!(found.name, shown);
        }
    }

    #[test]
    fn position_survives_renderer_without_time() {
        for (time, seconds) in [
            ("01:02:03", Some(3723)),
            ("0:00:07.250", Some(7)),
            ("NOT_IMPLEMENTED", None),
        ] {
            let answer =
                format!("<a><TrackURI>http://a/?b&amp;c</TrackURI><RelTime>{time}</RelTime></a>");
            let uri = "http://a/?b&c".to_owned();
            assert_eq!(place(&answer).unwrap(), Position { uri, seconds });
        }
    }
}
