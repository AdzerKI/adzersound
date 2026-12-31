use crate::Result;
use crate::format::Format;
use crate::lag::Rules;
use crate::receivers::{ADAPTERS, Adapter};
use crate::text::Text;
use serde::{Deserialize, Deserializer};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, SystemTime};
use std::{env, fs};
use toml::{Table, Value};

pub const COMMON: &str = "common";
pub const LIMITS: [(&str, Unit, RangeInclusive<f64>); 10] = [
    ("delay", Unit::Second, 0.1..=5.0),
    ("rise", Unit::Second, 0.0..=2.0),
    ("settle", Unit::Second, 1.0..=120.0),
    ("repeat", Unit::Second, 0.0..=86_400.0),
    ("same", Unit::Second, 1.0..=60.0),
    ("step", Unit::Second, 0.05..=1.0),
    ("silence", Unit::Second, 1.0..=10.0),
    ("wait", Unit::Second, 10.0..=3600.0),
    ("offline", Unit::Second, 90.0..=3600.0),
    ("forget", Unit::Day, 1.0..=3650.0),
];
const PROFILE: &str = "APPDATA";
const FOLDER: &str = "AdzerSound";
const FILE: &str = "AdzerSound.toml";
const EDITOR: &str = "notepad.exe";
const REMARK: &str = "  # ";
const DAY: f64 = 24.0 * 3600.0;

static USUAL: LazyLock<Value> = LazyLock::new(|| {
    let brands = ADAPTERS.iter().map(|adapter| adapter.usual());
    let pages = [include_str!("parameters.toml")].into_iter().chain(brands);
    Value::Table(pages.flat_map(read).collect())
});

type Stamp = (SystemTime, u64);

#[derive(Clone, Copy)]
pub enum Unit {
    Second,
    Day,
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct Parameters {
    pub common: Common,
    #[serde(flatten)]
    brands: BTreeMap<String, Sound>,
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct Common {
    #[serde(flatten)]
    sound: Sound,
    #[serde(deserialize_with = "seconds")]
    repeat: Duration,
    #[serde(deserialize_with = "seconds")]
    same: Duration,
    pub step: f64,
    pub silence: f64,
    #[serde(deserialize_with = "seconds")]
    pub wait: Duration,
    #[serde(deserialize_with = "seconds")]
    pub offline: Duration,
    #[serde(deserialize_with = "days")]
    pub forget: Duration,
}

#[derive(Debug, Deserialize, PartialEq)]
struct Sound {
    delay: BTreeMap<String, f64>,
    rise: BTreeMap<String, f64>,
    settle: Option<f64>,
}

impl Parameters {
    fn new(own: &str) -> Self {
        let (own, nothing) = (Value::Table(read(own)), 0.0..=0.0);
        blend(&USUAL, Some(&own), &nothing).try_into().unwrap()
    }

    pub fn rules(&self, adapter: &dyn Adapter, format: Format) -> Rules {
        let brand = self.brands.get(adapter.section());
        let sound = brand.unwrap_or(&self.common.sound);
        let bits = format.bits.to_string();
        Rules {
            least: sound.delay.get(&bits).copied(),
            early: Duration::from_secs_f64(sound.settle.unwrap_or_default()),
            rise: sound.rise.get(&bits).copied().unwrap_or_default(),
            step: self.common.step,
            steady: self.common.repeat,
            same: self.common.same,
        }
    }
}

pub fn current() -> Arc<Parameters> {
    static KNOWN: Mutex<Option<(Option<Stamp>, Arc<Parameters>)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap();
    let stamp = stamp();
    if let Some((old, parameters)) = &*known
        && *old == stamp
    {
        return parameters.clone();
    }
    let Ok(own) = stamp.map_or(Ok(Vec::new()), |_| fs::read(file())) else {
        let latest = known.as_ref().map(|(_, parameters)| parameters.clone());
        return latest.unwrap_or_else(|| Arc::new(Parameters::new("")));
    };
    let parameters = Arc::new(Parameters::new(&String::from_utf8_lossy(&own)));
    *known = Some((stamp, parameters.clone()));
    parameters
}

pub fn edit(text: &Text) -> Result<()> {
    let file = file();
    if !file.exists() {
        fs::create_dir_all(folder())?;
        fs::write(&file, page(text))?;
    }
    Command::new(EDITOR).arg(file).spawn()?;
    Ok(())
}

pub fn forget() -> Result<()> {
    let file = file();
    if file.exists() {
        fs::remove_file(file)?;
        let _ = fs::remove_dir(folder());
    }
    Ok(())
}

fn folder() -> PathBuf {
    PathBuf::from(env::var_os(PROFILE).unwrap_or_default()).join(FOLDER)
}

fn file() -> PathBuf {
    folder().join(FILE)
}

fn stamp() -> Option<Stamp> {
    let data = fs::metadata(file()).ok()?;
    Some((data.modified().ok()?, data.len()))
}

fn page(text: &Text) -> String {
    let remark = |text: &'static str| text.lines().map(|line| format!("# {line}"));
    let mut lines: Vec<String> = remark(text.preface).collect();
    let mut told = BTreeSet::new();
    for (name, section) in USUAL.as_table().into_iter().flatten() {
        let adapter = ADAPTERS.iter().find(|adapter| adapter.section() == name);
        let owner = adapter.map_or(text.common.to_owned(), |it| {
            format!("{}: {}", it.makers().join(", "), text.own)
        });
        lines.extend([String::new(), format!("# {owner}"), format!("[{name}]")]);
        for (key, value) in section.as_table().into_iter().flatten() {
            let mut known = LIMITS.iter().zip(text.about);
            let Some(((_, unit, range), about)) = known.find(|((name, ..), _)| name == key) else {
                continue;
            };
            lines.push(String::new());
            if told.insert(key) {
                lines.extend(remark(about));
            }
            let limits = text.limits(*unit, range);
            lines.extend(leaves(key, value).map(|(key, value)| {
                let bits = key.split_once('.').and_then(|(_, bits)| bits.parse().ok());
                let bits = bits.map(|bits| text.bits(bits) + ", ").unwrap_or_default();
                format!("# {key} = {value}{REMARK}{bits}{limits}")
            }));
        }
    }
    lines.join("\r\n") + "\r\n"
}

fn leaves(key: &str, value: &Value) -> impl Iterator<Item = (String, f64)> {
    let parts = value.as_table().into_iter().flatten();
    let parts =
        parts.filter_map(move |(part, value)| Some((format!("{key}.{part}"), number(value)?)));
    number(value)
        .map(|value| (key.to_owned(), value))
        .into_iter()
        .chain(parts)
}

fn read(text: &str) -> Table {
    let header = |line: &str| line.trim_start().starts_with('[');
    let text = text.trim_start_matches('\u{feff}');
    let mut lines: Vec<&str> = text.lines().collect();
    loop {
        let text = lines.join("\n");
        let error = match text.parse::<Table>() {
            Ok(table) => return table,
            Err(error) => error,
        };
        let start = error.span().map_or(0, |span| span.start);
        let at = text[..start].matches('\n').count();
        let Some(wrong) = lines[..=at].iter().rposition(|line| !line.is_empty()) else {
            return Table::new();
        };
        let below = lines[wrong + 1..].iter().take_while(|line| !header(line));
        let below = if header(lines[wrong]) {
            below.count()
        } else {
            0
        };
        lines[wrong..=wrong + below].fill("");
    }
}

fn blend(usual: &Value, own: Option<&Value>, range: &RangeInclusive<f64>) -> Value {
    let Some(parts) = usual.as_table() else {
        let own = own.filter(|own| number(own).is_some_and(|own| range.contains(&own)));
        return own.unwrap_or(usual).clone();
    };
    let parts = parts.iter().map(|(key, usual)| {
        let known = LIMITS.iter().find(|(name, ..)| name == key);
        let range = known.map_or(range, |(.., range)| range);
        let own = own.and_then(|own| own.get(key));
        (key.clone(), blend(usual, own, range))
    });
    Value::Table(parts.collect())
}

fn number(value: &Value) -> Option<f64> {
    let whole = || value.as_integer().map(|value| value as f64);
    value.as_float().or_else(whole)
}

fn seconds<'de, D: Deserializer<'de>>(source: D) -> std::result::Result<Duration, D::Error> {
    f64::deserialize(source).map(Duration::from_secs_f64)
}

fn days<'de, D: Deserializer<'de>>(source: D) -> std::result::Result<Duration, D::Error> {
    f64::deserialize(source).map(|days| Duration::from_secs_f64(days * DAY))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receivers::adapter;
    use crate::text::LANGUAGES;

    fn delays(parameters: &Parameters, maker: &str) -> [Option<f64>; 3] {
        let least = |bits| {
            parameters
                .rules(adapter(maker), Format::new(48_000, bits))
                .least
        };
        [24, 16, 8].map(least)
    }

    #[test]
    fn own_values_replace_usual_ones_and_wrong_ones_do_not() {
        let usual = Parameters::new("");
        let [common, denon] = ["", "denon"].map(|maker| delays(&usual, maker));
        assert!(common.iter().all(Option::is_some));
        assert_eq!(denon[0], None);
        for (own, expected) in [
            (
                "[common]\ndelay.24 = 1.6",
                [Some(1.6), common[1], common[2]],
            ),
            (
                "\u{feff}[common]\r\ndelay.24 = 2\r\n",
                [Some(2.0), common[1], common[2]],
            ),
            (
                "[common]\ndelay = { 24 = 2, 8 = 3 }",
                [Some(2.0), common[1], Some(3.0)],
            ),
            (
                "[common]\ndelay.24 = 1,6\ndelay.16 = 2",
                [common[0], Some(2.0), common[2]],
            ),
            (
                "[common]\ndelay 24 = 2\ndelay.16 = 2",
                [common[0], Some(2.0), common[2]],
            ),
            (
                "[common]\ndelay.24 = -1\ndelay.16 = nan\ndelay.8 = '2'",
                common,
            ),
            ("[common]\ndelay = 2\nstep = [1]\nother = 1", common),
            (
                "[denon\ndelay.24 = 2\n[common]\ndelay.8 = 2",
                [common[0], common[1], Some(2.0)],
            ),
            (
                "[common]\ndelay.8 = 2\n[common]\ndelay.24 = 2",
                [common[0], common[1], Some(2.0)],
            ),
            ("[denon]\ndelay.24 = 2\ndelay.16 = 2", common),
        ] {
            assert_eq!(delays(&Parameters::new(own), ""), expected, "{own}");
        }
        let own = Parameters::new("[denon]\ndelay.24 = 2\ndelay.16 = 2");
        assert_eq!(delays(&own, "denon"), [None, Some(2.0), denon[2]]);
    }

    #[test]
    fn page_names_every_parameter_once_and_changes_nothing_until_edited() {
        let usual = Parameters::new("");
        for text in &LANGUAGES {
            let page = page(text);
            assert_eq!(Parameters::new(&page), usual);
            let shown = page.lines().filter_map(|line| line.strip_prefix("# "));
            let shown: Vec<_> = shown.filter(|line| line.parse::<Table>().is_ok()).collect();
            let known = USUAL.as_table().into_iter().flatten();
            let known = known.flat_map(|(_, section)| section.as_table().into_iter().flatten());
            let known: Vec<_> = known.flat_map(|(key, value)| leaves(key, value)).collect();
            assert_eq!(shown.len(), known.len());
            for (line, (key, value)) in shown.iter().zip(known) {
                let (line, _) = line.split_once(REMARK).unwrap();
                assert_eq!(line, format!("{key} = {value}"));
            }
        }
    }

    #[test]
    fn usual_values_are_within_limits() {
        for (key, value) in USUAL
            .as_table()
            .unwrap()
            .values()
            .flat_map(|section| section.as_table().unwrap())
        {
            let (.., range) = LIMITS.iter().find(|(name, ..)| name == key).unwrap();
            assert!(
                leaves(key, value).all(|(_, value)| range.contains(&value)),
                "{key}"
            );
        }
    }
}
