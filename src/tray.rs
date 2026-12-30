use crate::discovery::Found;
use crate::engine::{Shared, Status};
use crate::format::{DEPTHS, Format, RATES, STEPS};
use crate::palette::COLOURS;
use crate::text::LANGUAGES;
use crate::{Result, endpoint, prompt, settings};
use std::thread::spawn;
use tray_icon::menu::{
    CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, SetTimer, SetWindowTextW, TranslateMessage, WM_TIMER,
};
use windows_core::HSTRING;

const REFRESH: u32 = 500;
const SURVEY: u32 = 6;
const STILL: u16 = 2 * COLOURS.len() as u16 + 1;
const NAME: &str = "{name}";

#[derive(Clone, PartialEq)]
enum Choice {
    Output(String),
    Receiver(String),
    Quality(Format),
    Rate(u32),
    Bits(u16),
    Lag(u32),
    Title(String),
    OwnTitle,
    Colour(usize),
    Language(&'static str),
    Autostart,
    Exit,
}

#[derive(PartialEq)]
struct Places {
    language: &'static str,
    outputs: Vec<(String, String)>,
    receivers: Vec<(String, String)>,
    qualities: Vec<(String, Format)>,
    titles: Vec<String>,
}

struct Panel<'a> {
    shared: &'a Shared,
    found: &'a Found,
    icon: TrayIcon,
    places: Places,
    status: MenuItem,
    items: Vec<(CheckMenuItem, Choice)>,
    shown: Option<(String, u16)>,
    beat: u32,
}

pub fn run(shared: &Shared, found: &Found) -> Result<()> {
    let mut panel = Panel::new(shared, found)?;
    unsafe { SetTimer(None, 0, REFRESH, None) };
    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        let mut stale = message.message == WM_TIMER;
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            stale = true;
            let choice = panel.items.iter().find(|(item, _)| event.id() == item.id());
            match choice.map(|(_, choice)| choice.clone()) {
                Some(Choice::Exit) => return leave(),
                Some(choice) => {
                    let _ = panel.act(&choice);
                    panel.survey()?;
                }
                None => {}
            }
        }
        if stale {
            panel.show()?;
        }
    }
    Ok(())
}

fn leave() -> Result<()> {
    if !endpoint::on_cable() {
        return Ok(());
    }
    settings::output()
        .and_then(|id| endpoint::select(&id))
        .or_else(|_| {
            let outputs = endpoint::own()?;
            let (id, _) = outputs.first().ok_or("no other output device")?;
            endpoint::select(id)
        })
}

fn places(found: &Found) -> Places {
    let mut receivers: Vec<_> = found
        .all()
        .iter()
        .map(|known| (known.id.clone(), known.name.clone()))
        .collect();
    if let Some(chosen) = settings::receiver()
        && receivers.iter().all(|(id, _)| *id != chosen.id)
    {
        receivers.push((chosen.id, chosen.name));
    }
    Places {
        language: settings::text().code,
        outputs: endpoint::own().unwrap_or_default(),
        receivers,
        qualities: qualities(found),
        titles: titles(),
    }
}

fn titles() -> Vec<String> {
    let own = Some(settings::title()).filter(|title| title != settings::NAME);
    [settings::NAME.to_owned()].into_iter().chain(own).collect()
}

fn qualities(found: &Found) -> Vec<(String, Format)> {
    let renderer = settings::receiver().and_then(|receiver| found.pick(&receiver.id));
    let measured = renderer.as_ref().map(|it| settings::measured(&it.id));
    let measured = measured.unwrap_or_default();
    let text = settings::text();
    let label = |(name, step): (&str, Format)| {
        let held = renderer
            .as_ref()
            .and_then(|renderer| renderer.adapter.reserve(step, &measured))
            .map(|held| held.max(settings::lag()) as f64 / 1000.0);
        (format!("{name} — {}", text.sound(step, held)), step)
    };
    text.steps.into_iter().zip(STEPS).map(label).collect()
}

fn check(text: &str, choice: Choice) -> (CheckMenuItem, Choice) {
    let text = text.replace('&', "&&");
    (CheckMenuItem::new(text, true, false, None), choice)
}

impl<'a> Panel<'a> {
    fn new(shared: &'a Shared, found: &'a Found) -> Result<Self> {
        let icon = Icon::from_resource(STILL, None)?;
        let icon = TrayIconBuilder::new().with_icon(icon).build()?;
        let mut panel = Self {
            shared,
            found,
            icon,
            places: places(found),
            status: MenuItem::new("", false, None),
            items: Vec::new(),
            shown: None,
            beat: 0,
        };
        panel.build()?;
        Ok(panel)
    }

    fn build(&mut self) -> Result<()> {
        let text = settings::text();
        let outputs = self.places.outputs.iter();
        let outputs: Vec<_> = outputs
            .map(|(id, name)| check(name, Choice::Output(id.clone())))
            .collect();
        let receivers = self.places.receivers.iter();
        let receivers: Vec<_> = receivers
            .map(|(id, name)| check(name, Choice::Receiver(id.clone())))
            .collect();
        let lag = |lag| check(&text.seconds(lag as f64 / 1000.0), Choice::Lag(lag));
        let lags: Vec<_> = settings::LAGS.into_iter().map(lag).collect();
        let own: Vec<_> = settings::own_lags().map(lag).collect();
        let autostart = check(text.autostart, Choice::Autostart);
        let exit = check(text.exit, Choice::Exit);
        let chosen = Submenu::new(text.own_delay, true);
        chosen.append_items(&entries(&own))?;
        let delay = Submenu::new(text.delay, true);
        delay.append_items(&entries(&lags))?;
        delay.append_items(&[&PredefinedMenuItem::separator(), &chosen])?;
        let steps = self.places.qualities.iter();
        let steps: Vec<_> = steps
            .map(|(label, step)| check(label, Choice::Quality(*step)))
            .collect();
        let rates: Vec<_> = RATES
            .into_iter()
            .map(|rate| check(&text.hertz(rate), Choice::Rate(rate)))
            .collect();
        let depths: Vec<_> = DEPTHS
            .into_iter()
            .map(|bits| check(&text.bits(bits), Choice::Bits(bits)))
            .collect();
        let custom = Submenu::new(text.own_quality, true);
        custom.append_items(&entries(&rates))?;
        custom.append(&PredefinedMenuItem::separator())?;
        custom.append_items(&entries(&depths))?;
        let quality = Submenu::new(text.quality, true);
        quality.append_items(&entries(&steps))?;
        quality.append_items(&[&PredefinedMenuItem::separator(), &custom])?;
        let titles = self.places.titles.iter();
        let titles: Vec<_> = titles
            .map(|title| check(title, Choice::Title(title.clone())))
            .collect();
        let own_title = check(text.own_title, Choice::OwnTitle);
        let naming = Submenu::new(text.title, true);
        naming.append_items(&entries(&titles))?;
        naming.append_items(&[&PredefinedMenuItem::separator(), &own_title.0])?;
        let colours = text.colours.iter().enumerate();
        let colours: Vec<_> = colours
            .map(|(colour, name)| check(name, Choice::Colour(colour)))
            .collect();
        let colour = Submenu::new(text.colour, true);
        colour.append_items(&entries(&colours))?;
        let languages = LANGUAGES.iter();
        let languages: Vec<_> = languages
            .map(|text| check(text.name, Choice::Language(text.code)))
            .collect();
        let language = Submenu::new(text.language, true);
        language.append_items(&entries(&languages))?;
        let menu = Menu::new();
        menu.append_items(&[&self.status, &PredefinedMenuItem::separator()])?;
        menu.append_items(&entries(&outputs))?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append_items(&entries(&receivers))?;
        menu.append_items(&[
            &PredefinedMenuItem::separator(),
            &quality,
            &delay,
            &naming,
            &colour,
            &language,
            &autostart.0,
            &PredefinedMenuItem::separator(),
            &exit.0,
        ])?;
        self.icon.set_menu(Some(Box::new(menu)));
        self.items = [
            outputs,
            receivers,
            steps,
            rates,
            depths,
            lags,
            own,
            titles,
            colours,
            languages,
            vec![own_title, autostart, exit],
        ]
        .concat();
        Ok(())
    }

    fn act(&self, choice: &Choice) -> Result<()> {
        match choice {
            Choice::Output(id) => {
                endpoint::select(id)?;
                settings::set_output(id)
            }
            Choice::Receiver(id) => {
                let receiver = self.found.pick(id).ok_or("receiver not found")?;
                settings::set_receiver(&receiver)?;
                if !endpoint::on_cable() {
                    settings::set_output(&endpoint::current()?)?;
                    endpoint::select(&endpoint::cable()?.get_id()?)?;
                }
                self.shared.claim(id);
                Ok(())
            }
            Choice::Quality(format) => settings::set_format(*format),
            Choice::Rate(rate) => settings::set_format(Format::new(*rate, settings::format().bits)),
            Choice::Bits(bits) => settings::set_format(Format::new(settings::format().rate, *bits)),
            Choice::Lag(lag) => settings::set_lag(*lag),
            Choice::Title(title) => settings::set_title(title),
            Choice::OwnTitle => {
                spawn(|| {
                    if let Some(title) = prompt::title(settings::text(), settings::title()) {
                        let _ = settings::set_title(&title);
                    }
                });
                Ok(())
            }
            Choice::Colour(colour) => settings::set_colour(*colour),
            Choice::Language(code) => settings::set_language(code),
            Choice::Autostart => settings::set_autostart(!settings::autostart()),
            Choice::Exit => Ok(()),
        }
    }

    fn survey(&mut self) -> Result<()> {
        let places = places(self.found);
        if self.places != places {
            self.places = places;
            self.build()?;
        }
        Ok(())
    }

    fn show(&mut self) -> Result<()> {
        self.beat += 1;
        if self.beat.is_multiple_of(SURVEY) {
            self.survey()?;
        }
        let text = settings::text();
        let on = endpoint::on_cable();
        let status = self.shared.status();
        let receiver = settings::receiver();
        let format = settings::format();
        let output = endpoint::current().unwrap_or_default();
        for (item, choice) in &self.items {
            item.set_checked(match choice {
                Choice::Output(id) => *id == output,
                Choice::Receiver(id) => on && receiver.as_ref().is_some_and(|it| it.id == *id),
                Choice::Quality(step) => *step == format,
                Choice::Rate(rate) => *rate == format.rate,
                Choice::Bits(bits) => *bits == format.bits,
                Choice::Lag(lag) => *lag == settings::lag(),
                Choice::Title(title) => *title == settings::title(),
                Choice::Colour(colour) => *colour == settings::colour(),
                Choice::Language(code) => *code == text.code,
                Choice::Autostart => settings::autostart(),
                Choice::OwnTitle | Choice::Exit => false,
            });
        }
        let icon = if matches!(status, Status::Playing(_)) {
            2 * settings::colour() as u16 + settings::light() as u16 + 1
        } else {
            STILL
        };
        let name = receiver.map(|receiver| receiver.name).unwrap_or_default();
        let text = match status {
            Status::Joining => text.joining.replace(NAME, &name),
            Status::Playing(lag) => format!("{name}: {}", text.sound(format, lag)),
            _ if !on => text.local.to_owned(),
            Status::Quiet => text.joining.replace(NAME, &name),
            Status::Unset => text.choose.to_owned(),
            Status::Missing => text.missing.replace(NAME, &name),
            Status::Busy => text.busy.replace(NAME, &name),
            Status::Refused => text.refused.replace(NAME, &name),
        };
        let shown = Some((text, icon));
        if self.shown != shown {
            self.shown = shown;
            if let Some((text, icon)) = &self.shown {
                self.status.set_text(text.replace('&', "&&"));
                self.icon.set_tooltip(Some(text))?;
                let window = HWND(self.icon.window_handle());
                unsafe { SetWindowTextW(window, &HSTRING::from(text)) }?;
                let icon = Icon::from_resource(*icon, None)?;
                self.icon.set_icon(Some(icon))?;
            }
        }
        Ok(())
    }
}

fn entries(items: &[(CheckMenuItem, Choice)]) -> Vec<&dyn IsMenuItem> {
    items
        .iter()
        .map(|(item, _)| item as &dyn IsMenuItem)
        .collect()
}
