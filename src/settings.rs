use crate::Result;
use crate::format::{DEPTHS, Format, RATES, STEPS};
use crate::palette::COLOURS;
use crate::text::{LANGUAGES, Text};
use crate::upnp::Renderer;
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

const HOME: &str = "Software\\AdzerSound";
const HELD: &str = "Software\\AdzerSound\\Held";
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const THEME: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
const LIGHT: &str = "SystemUsesLightTheme";
pub const NAME: &str = "AdzerSound";
const CABLE: &str = "Cable";
const TITLE: &str = "Title";
const COLOUR: &str = "Color";
const LANGUAGE: &str = "Language";
const CONNECT: &str = "Connect";
const LAG: &str = "Lag";
const RATE: &str = "Rate";
const BITS: &str = "Bits";
const OUTPUT: &str = "Output";
const RECEIVER: &str = "Receiver";
const RECEIVER_NAME: &str = "ReceiverName";
const LOCATION: &str = "ReceiverLocation";
pub const LAGS: [u32; 3] = [200, 500, 1000];
const LAG_STEP: u32 = 100;
const LAG_STEPS: u32 = 20;

pub struct Receiver {
    pub id: String,
    pub name: String,
    pub location: String,
}

pub fn begin() -> Result<()> {
    if CURRENT_USER.open(HOME).is_ok() {
        return Ok(());
    }
    CURRENT_USER.create(HOME)?;
    set_autostart(true)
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
    Ok(())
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

pub fn lag() -> Option<u32> {
    let chosen = CURRENT_USER.open(HOME).and_then(|home| home.get_u32(LAG));
    chosen.ok().filter(|lag| *lag > 0)
}

pub fn own_lags() -> impl Iterator<Item = u32> {
    (1..=LAG_STEPS).map(|step| step * LAG_STEP)
}

pub fn set_lag(milliseconds: Option<u32>) -> Result<()> {
    let milliseconds = milliseconds.unwrap_or(0);
    Ok(CURRENT_USER.create(HOME)?.set_u32(LAG, milliseconds)?)
}

pub fn measured(receiver: &str) -> Vec<(Format, u32)> {
    let Ok(held) = CURRENT_USER.open(HELD) else {
        return Vec::new();
    };
    RATES
        .into_iter()
        .flat_map(|rate| DEPTHS.map(|bits| Format::new(rate, bits)))
        .filter_map(|format| Some((format, held.get_u32(pair(receiver, format)).ok()?)))
        .collect()
}

pub fn set_held(receiver: &str, format: Format, milliseconds: u32) -> Result<()> {
    Ok(CURRENT_USER
        .create(HELD)?
        .set_u32(pair(receiver, format), milliseconds)?)
}

fn pair(receiver: &str, format: Format) -> String {
    format!("{receiver} {}/{}", format.rate, format.bits)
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

pub fn output() -> Result<String> {
    Ok(CURRENT_USER.open(HOME)?.get_string(OUTPUT)?)
}

pub fn set_output(id: &str) -> Result<()> {
    Ok(CURRENT_USER.create(HOME)?.set_string(OUTPUT, id)?)
}

pub fn receiver() -> Option<Receiver> {
    let home = CURRENT_USER.open(HOME).ok()?;
    Some(Receiver {
        id: home.get_string(RECEIVER).ok()?,
        name: home.get_string(RECEIVER_NAME).ok()?,
        location: home.get_string(LOCATION).ok()?,
    })
}

pub fn set_receiver(receiver: &Renderer) -> Result<()> {
    let home = CURRENT_USER.create(HOME)?;
    home.set_string(LOCATION, &receiver.location)?;
    home.set_string(RECEIVER_NAME, &receiver.name)?;
    Ok(home.set_string(RECEIVER, &receiver.id)?)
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
