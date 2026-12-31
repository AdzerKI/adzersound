use crate::format::{Codec, DEPTHS, Format, RATES, STEPS};
use crate::palette::COLOURS;
use crate::text::{LANGUAGES, Text};
use crate::upnp::{Receiver, Renderer};
use crate::{Result, parameters};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

const HOME: &str = "Software\\AdzerSound";
const RECEIVERS: &str = "Software\\AdzerSound\\Receivers";
pub const START: Measures = Measures("Software\\AdzerSound\\Start");
pub const EXTRA: Measures = Measures("Software\\AdzerSound\\Extra");
const REFUSED: Measures = Measures("Software\\AdzerSound\\Refused");
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const THEME: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
const LIGHT: &str = "SystemUsesLightTheme";
pub const NAME: &str = "AdzerSound";
const CABLE: &str = "Cable";
const LABEL: &str = "Label";
const HIDDEN: &str = "Hidden";
const TITLE: &str = "Title";
const COLOUR: &str = "Color";
const LANGUAGE: &str = "Language";
const CONNECT: &str = "Connect";
const RATE: &str = "Rate";
const BITS: &str = "Bits";
const CODEC: &str = "Codec";
const OUTPUT: &str = "Output";
const RECEIVER: &str = "Receiver";
const RECEIVER_NAME: &str = "Name";
const PLACES: &str = "Places";
const SEEN: &str = "Seen";
const STREAM: &str = "Stream";
const LEFT: &str = "Left";
const DAY: Duration = Duration::from_secs(24 * 3600);

pub fn begin() -> Result<()> {
    if CURRENT_USER.open(HOME).is_err() {
        CURRENT_USER.create(HOME)?;
        return set_autostart(true);
    }
    let limit = parameters::current().common.forget;
    for receiver in receivers() {
        let place = place(&receiver.id);
        if since(&CURRENT_USER.open(&place)?, SEEN).is_some_and(|gone| gone > limit) {
            CURRENT_USER.remove_tree(&place)?;
            forget_delay(&receiver.id)?;
        }
    }
    Ok(())
}

pub fn forget() -> Result<()> {
    if autostart() {
        set_autostart(false)?;
    }
    for root in [CURRENT_USER, LOCAL_MACHINE] {
        if root.open(HOME).is_ok() {
            root.remove_tree(HOME)?;
        }
    }
    parameters::forget()
}

pub fn own_cable() -> bool {
    LOCAL_MACHINE
        .open(HOME)
        .and_then(|home| home.get_u32(CABLE))
        .is_ok()
}

pub fn set_own_cable() -> Result<()> {
    Ok(LOCAL_MACHINE.create(HOME)?.set_u32(CABLE, 1)?)
}

pub fn fresh() -> bool {
    let homes = [CURRENT_USER, LOCAL_MACHINE].map(|root| root.open(HOME));
    homes.iter().all(|home| home.is_err())
}

pub fn former_cable() -> Option<(String, Vec<String>)> {
    let home = LOCAL_MACHINE.open(HOME).ok()?;
    let label = home.get_string(LABEL).ok()?;
    Some((label, home.get_multi_string(HIDDEN).ok()?))
}

pub fn set_former_cable(label: &str, hidden: &[String]) -> Result<()> {
    let home = LOCAL_MACHINE.create(HOME)?;
    home.set_string(LABEL, label)?;
    Ok(home.set_multi_string(HIDDEN.to_owned(), hidden)?)
}

pub fn text() -> &'static Text {
    let chosen = CURRENT_USER
        .open(HOME)
        .and_then(|home| home.get_string(LANGUAGE));
    let chosen = chosen.unwrap_or_default();
    let known = LANGUAGES.iter().find(|text| text.code == chosen);
    known.unwrap_or(&LANGUAGES[0])
}

pub fn set_language(code: &str) -> Result<()> {
    Ok(CURRENT_USER.create(HOME)?.set_string(LANGUAGE, code)?)
}

pub fn title() -> String {
    CURRENT_USER
        .open(HOME)
        .and_then(|home| home.get_string(TITLE))
        .unwrap_or_else(|_| NAME.to_owned())
}

pub fn set_title(title: &str) -> Result<()> {
    Ok(CURRENT_USER.create(HOME)?.set_string(TITLE, title)?)
}

pub fn colour() -> usize {
    let chosen = CURRENT_USER
        .open(HOME)
        .and_then(|home| home.get_string(COLOUR));
    let chosen = chosen.unwrap_or_default();
    let known = COLOURS.iter().position(|(code, _)| *code == chosen);
    known.unwrap_or(0)
}

pub fn set_colour(colour: usize) -> Result<()> {
    let (code, _) = COLOURS[colour];
    Ok(CURRENT_USER.create(HOME)?.set_string(COLOUR, code)?)
}

pub fn light() -> bool {
    CURRENT_USER
        .open(THEME)
        .and_then(|theme| theme.get_u32(LIGHT))
        .is_ok_and(|light| light != 0)
}

pub struct Measures(&'static str);

impl Measures {
    pub fn all(&self, link: &str) -> Vec<(Format, u32)> {
        let Ok(known) = CURRENT_USER.open(self.0) else {
            return Vec::new();
        };
        RATES
            .into_iter()
            .flat_map(|rate| DEPTHS.map(|bits| Format::new(rate, bits)))
            .filter_map(|format| Some((format, known.get_u32(pair(link, format)).ok()?)))
            .collect()
    }

    pub fn own(&self, link: &str, format: Format) -> Option<u32> {
        CURRENT_USER
            .open(self.0)
            .and_then(|known| known.get_u32(pair(link, format)))
            .ok()
    }

    pub fn keep(&self, link: &str, format: Format, seconds: f64) -> Result<()> {
        let milliseconds = (seconds * 1000.0).round() as u32;
        Ok(CURRENT_USER
            .create(self.0)?
            .set_u32(pair(link, format), milliseconds)?)
    }

    fn forget(&self, receiver: &str) -> Result<()> {
        let known = CURRENT_USER.create(self.0)?;
        let names: Vec<_> = known.values()?.map(|(name, _)| name).collect();
        for name in names.iter().filter(|name| name.starts_with(receiver)) {
            known.remove_value(name)?;
        }
        Ok(())
    }
}

pub fn refused(link: &str, format: Format) -> bool {
    REFUSED.own(link, format).is_some_and(|since| since > 0)
}

pub fn set_refused(link: &str, format: Format, refused: bool) -> Result<()> {
    if refused == self::refused(link, format) {
        return Ok(());
    }
    REFUSED.keep(link, format, refused as u8 as f64)
}

pub fn forget_delay(receiver: &str) -> Result<()> {
    START.forget(receiver)?;
    EXTRA.forget(receiver)?;
    REFUSED.forget(receiver)
}

fn pair(link: &str, format: Format) -> String {
    format!("{link} {}/{}", format.rate, format.bits)
}

pub fn format() -> Format {
    let stored = CURRENT_USER.open(HOME).and_then(|home| {
        let (rate, bits) = (home.get_u32(RATE)?, home.get_u32(BITS)?);
        Ok(Format::new(rate, bits as u16))
    });
    stored
        .ok()
        .filter(|format| RATES.contains(&format.rate) && DEPTHS.contains(&format.bits))
        .unwrap_or(STEPS[0])
}

pub fn set_format(format: Format) -> Result<()> {
    let home = CURRENT_USER.create(HOME)?;
    home.set_u32(RATE, format.rate)?;
    Ok(home.set_u32(BITS, format.bits as u32)?)
}

pub fn codec() -> Option<Codec> {
    let chosen = CURRENT_USER.open(HOME).ok()?.get_string(CODEC).ok()?;
    Codec::ALL.into_iter().find(|codec| codec.name() == chosen)
}

pub fn set_codec(codec: Option<Codec>) -> Result<()> {
    let name = codec.map_or("", Codec::name);
    Ok(CURRENT_USER.create(HOME)?.set_string(CODEC, name)?)
}

pub fn output() -> Result<String> {
    Ok(CURRENT_USER.open(HOME)?.get_string(OUTPUT)?)
}

pub fn set_output(id: &str) -> Result<()> {
    Ok(CURRENT_USER.create(HOME)?.set_string(OUTPUT, id)?)
}

pub fn receiver() -> Option<Receiver> {
    recall(&CURRENT_USER.open(HOME).ok()?.get_string(RECEIVER).ok()?)
}

pub fn set_receiver(id: &str) -> Result<()> {
    Ok(CURRENT_USER.create(HOME)?.set_string(RECEIVER, id)?)
}

pub fn receivers() -> Vec<Receiver> {
    let memory = CURRENT_USER.open(RECEIVERS);
    let ids = memory.and_then(|memory| Ok(memory.keys()?.collect::<Vec<_>>()));
    let ids = ids.unwrap_or_default();
    let mut known: Vec<_> = ids.iter().filter_map(|id| recall(id)).collect();
    known.sort_by(|one, other| (&one.name, &one.id).cmp(&(&other.name, &other.id)));
    known
}

pub fn remember(renderer: &Renderer, memory: &[Receiver]) -> Result<()> {
    let receiver = renderer.remembered(memory);
    let known = CURRENT_USER.create(place(&receiver.id))?;
    if memory.contains(&receiver) && since(&known, SEEN).is_some_and(|gone| gone < DAY) {
        return Ok(());
    }
    known.set_string(RECEIVER_NAME, &receiver.name)?;
    known.set_multi_string(PLACES.to_owned(), &receiver.places)?;
    stamp(&known, SEEN)
}

fn recall(id: &str) -> Option<Receiver> {
    let known = CURRENT_USER.open(place(id)).ok()?;
    Some(Receiver {
        id: id.to_owned(),
        name: known.get_string(RECEIVER_NAME).ok()?,
        places: known.get_multi_string(PLACES).ok()?,
    })
}

fn place(id: &str) -> String {
    format!("{RECEIVERS}\\{id}")
}

fn since(key: &Key, name: &str) -> Option<Duration> {
    let then = UNIX_EPOCH + Duration::from_secs(key.get_u64(name).ok()?);
    SystemTime::now().duration_since(then).ok()
}

fn stamp(key: &Key, name: &str) -> Result<()> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
    Ok(key.set_u64(name, now.as_secs())?)
}

pub fn stream() -> Option<String> {
    CURRENT_USER.open(HOME).ok()?.get_string(STREAM).ok()
}

pub fn set_stream(uri: &str) -> Result<()> {
    Ok(CURRENT_USER.create(HOME)?.set_string(STREAM, uri)?)
}

pub fn take_left() -> Option<Duration> {
    let home = CURRENT_USER.create(HOME).ok()?;
    let left = since(&home, LEFT);
    home.remove_value(LEFT).ok()?;
    left
}

pub fn set_left() -> Result<()> {
    stamp(&CURRENT_USER.create(HOME)?, LEFT)
}

pub fn connect() -> bool {
    CURRENT_USER
        .open(HOME)
        .and_then(|home| home.get_u32(CONNECT))
        .unwrap_or(1)
        != 0
}

pub fn set_connect(enabled: bool) -> Result<()> {
    Ok(CURRENT_USER
        .create(HOME)?
        .set_u32(CONNECT, enabled as u32)?)
}

pub fn autostart() -> bool {
    CURRENT_USER
        .open(RUN)
        .and_then(|run| run.get_string(NAME))
        .is_ok()
}

pub fn set_autostart(enabled: bool) -> Result<()> {
    let run = CURRENT_USER.create(RUN)?;
    if enabled {
        let program = std::env::current_exe()?;
        return Ok(run.set_string(NAME, format!("\"{}\"", program.display()))?);
    }
    Ok(run.remove_value(NAME)?)
}
