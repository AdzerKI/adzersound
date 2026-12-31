use crate::discovery::Found;
use crate::engine::{Shared, Status};
use crate::format::{Codec, DEPTHS, Format, RATES, STEPS};
use crate::palette::COLOURS;
use crate::text::LANGUAGES;
use crate::{Result, endpoint, parameters, prompt, route, settings, window};
use std::cell::RefCell;
use std::sync::Arc;
use std::thread::spawn;
use tray_icon::menu::{
    CheckMenuItem, ContextMenu, IsMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem,
    Submenu,
};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EnumThreadWindows, GetClassNameW, GetMessageW, GetSubMenu,
    HMENU, MSG, MSGF_MENU, MenuItemFromPoint, SetTimer, SetWindowTextW, SetWindowsHookExW,
    TranslateMessage, WH_MSGFILTER, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_TIMER,
};
use windows_core::{BOOL, HSTRING};

const REFRESH: u32 = 500;
const SURVEY: u32 = 6;
const STILL: u16 = 2 * COLOURS.len() as u16 + 1;
const NAME: &str = "{name}";
const NUDGES: [i32; 2] = [1, -1];
const ABOVE: i32 = 2;
const POPUP: &str = "#32768";

thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

#[derive(Clone, PartialEq)]
enum Choice {
    Output(String),
    Receiver(String),
    Quality(Format),
    Rate(u32),
    Bits(u16),
    Codec(Option<Codec>),
    Nudge(i32),
    Retune,
    Title(String),
    OwnTitle,
    Colour(usize),
    Language(&'static str),
    Autostart,
    Connect,
    Parameters,
    Exit,
}

#[derive(PartialEq)]
struct Places {
    step: f64,
    language: &'static str,
    outputs: Vec<(String, String)>,
    receivers: Vec<(String, String)>,
    titles: Vec<String>,
}

struct Panel {
    shared: Arc<Shared>,
    found: Found,
    icon: TrayIcon,
    places: Places,
    status: MenuItem,
    ladder: HMENU,
    items: Vec<(CheckMenuItem, Choice)>,
    shown: Option<(String, u16)>,
    beat: u32,
}

pub fn run(shared: Arc<Shared>, found: Found) -> Result<()> {
    window::open(&shared)?;
    let search = found.clone();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Enter { .. } | TrayIconEvent::Click { .. } = event {
            search.seek();
        }
    }));
    PANEL.set(Some(Panel::new(shared.clone(), found)?));
    let outcome = pump(&shared);
    PANEL.take();
    outcome
}

fn pump(shared: &Shared) -> Result<()> {
    unsafe {
        SetWindowsHookExW(WH_MSGFILTER, Some(sift), None, GetCurrentThreadId())?;
        SetTimer(None, 0, REFRESH, None);
    }
    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        let mut stale = message.message == WM_TIMER;
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            stale = true;
            match with(|panel| panel.choice(event.id())).flatten() {
                Some(Choice::Exit) if prompt::leave(settings::text())? => {
                    let outcome = route::to_computer();
                    shared.leave();
                    return outcome;
                }
                Some(choice) => {
                    let survey = |panel: &mut Panel| {
                        let _ = panel.act(&choice);
                        panel.survey()
                    };
                    with(survey).transpose()?;
                }
                None => {}
            }
        }
        if stale {
            with(Panel::show).transpose()?;
        }
    }
    Ok(())
}

fn with<T>(act: impl FnOnce(&mut Panel) -> T) -> Option<T> {
    PANEL.with(|panel| Some(act(panel.try_borrow_mut().ok()?.as_mut()?)))
}

unsafe extern "system" fn sift(code: i32, word: WPARAM, long: LPARAM) -> LRESULT {
    if code == MSGF_MENU as i32 {
        let message = unsafe { &*(long.0 as *const MSG) };
        let taken = match message.message {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => with(|panel| panel.press(message.pt, true)),
            WM_LBUTTONUP => with(|panel| panel.press(message.pt, false)),
            WM_TIMER => with(|panel| panel.refresh().is_err()),
            _ => None,
        };
        if taken == Some(true) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, word, long) }
}

fn repaint() {
    unsafe extern "system" fn draw(window: HWND, _: LPARAM) -> BOOL {
        let mut class = [0; 16];
        let length = unsafe { GetClassNameW(window, &mut class) } as usize;
        if String::from_utf16_lossy(&class[..length]) == POPUP {
            let _ = unsafe { InvalidateRect(Some(window), None, true) };
        }
        true.into()
    }
    let _ = unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(draw), LPARAM(0)) };
}

fn places(found: &Found) -> Places {
    let text = settings::text();
    let receivers = settings::receivers().into_iter();
    let receivers = receivers.map(|known| match found.pick(&known.id) {
        Some(_) => (known.id, known.name),
        None => (known.id, text.missing.replace(NAME, &known.name)),
    });
    Places {
        step: parameters::current().common.step,
        language: text.code,
        outputs: endpoint::own().unwrap_or_default(),
        receivers: receivers.collect(),
        titles: titles(),
    }
}

fn titles() -> Vec<String> {
    let own = Some(settings::title()).filter(|title| title != settings::NAME);
    [settings::NAME.to_owned()].into_iter().chain(own).collect()
}

fn check(text: &str, choice: Choice) -> (CheckMenuItem, Choice) {
    let text = text.replace('&', "&&");
    (CheckMenuItem::new(text, true, false, None), choice)
}

impl Panel {
    fn new(shared: Arc<Shared>, found: Found) -> Result<Self> {
        let icon = Icon::from_resource(STILL, None)?;
        let icon = TrayIconBuilder::new().with_icon(icon).build()?;
        let mut panel = Self {
            shared,
            icon,
            places: places(&found),
            found,
            status: MenuItem::new("", false, None),
            ladder: HMENU::default(),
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
        let autostart = check(text.autostart, Choice::Autostart);
        let connect = check(text.connect, Choice::Connect);
        let own = check(text.parameters, Choice::Parameters);
        let exit = check(text.exit, Choice::Exit);
        let steps = text.steps.into_iter().zip(STEPS);
        let steps: Vec<_> = steps
            .map(|(name, step)| {
                let label = format!("{name} — {}", text.sound(step));
                check(&label, Choice::Quality(step))
            })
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
        let codecs = Codec::ALL.into_iter();
        let codecs = codecs.map(|codec| check(codec.name(), Choice::Codec(Some(codec))));
        let auto = check(text.auto, Choice::Codec(None));
        let codecs: Vec<_> = [auto].into_iter().chain(codecs).collect();
        let codec = Submenu::new(text.codec, true);
        codec.append_items(&entries(&codecs))?;
        let nudges = NUDGES.map(|steps| {
            let label = text.step(steps as f64 * self.places.step);
            check(&label, Choice::Nudge(steps))
        });
        let retune = check(text.retune, Choice::Retune);
        let advice = MenuItem::new(text.advice, false, None);
        let delay = Submenu::new(text.delay, true);
        delay.append_items(&[&advice, &PredefinedMenuItem::separator()])?;
        delay.append_items(&entries(&nudges))?;
        delay.append_items(&[&PredefinedMenuItem::separator(), &retune.0])?;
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
            &codec,
            &delay,
            &naming,
            &colour,
            &language,
            &autostart.0,
            &connect.0,
            &own.0,
            &PredefinedMenuItem::separator(),
            &exit.0,
        ])?;
        let row = menu.items().iter().position(|item| item.id() == delay.id());
        let row = row.ok_or("no delay in the menu")? as i32;
        self.ladder = unsafe { GetSubMenu(HMENU(menu.hpopupmenu() as _), row) };
        self.icon.set_menu(Some(Box::new(menu)));
        self.items = [
            outputs,
            receivers,
            steps,
            rates,
            depths,
            codecs,
            nudges.to_vec(),
            titles,
            colours,
            languages,
            vec![retune, own_title, autostart, connect, own, exit],
        ]
        .concat();
        Ok(())
    }

    fn choice(&self, id: &MenuId) -> Option<Choice> {
        let picked = self.items.iter().find(|(item, _)| item.id() == id);
        picked.map(|(_, choice)| choice.clone())
    }

    fn press(&self, point: POINT, down: bool) -> bool {
        let row = unsafe { MenuItemFromPoint(None, self.ladder, point) } - ABOVE;
        let Some(&steps) = usize::try_from(row).ok().and_then(|row| NUDGES.get(row)) else {
            return false;
        };
        if down && self.shared.nudgeable(steps) {
            self.shared.nudge(steps);
        }
        true
    }

    fn marked(&self, receiver: &str) -> bool {
        self.shared.on_cable() && settings::receiver().is_some_and(|it| it.id == receiver)
    }

    fn act(&self, choice: &Choice) -> Result<()> {
        match choice {
            Choice::Output(id) => {
                self.shared.choose();
                endpoint::select(id)?;
                settings::set_output(id)
            }
            Choice::Receiver(id) if self.shared.engaged() && self.marked(id) => {
                self.shared.release();
                route::to_computer()
            }
            Choice::Receiver(id) => {
                settings::set_receiver(id)?;
                route::to_receiver()?;
                self.shared.claim(id);
                Ok(())
            }
            Choice::Quality(format) => settings::set_format(*format),
            Choice::Rate(rate) => settings::set_format(Format::new(*rate, settings::format().bits)),
            Choice::Bits(bits) => settings::set_format(Format::new(settings::format().rate, *bits)),
            Choice::Codec(codec) => settings::set_codec(*codec),
            Choice::Nudge(steps) => {
                self.shared.nudge(*steps);
                Ok(())
            }
            Choice::Retune => {
                let receiver = settings::receiver().ok_or("no receiver")?;
                settings::forget_delay(&receiver.id)?;
                self.shared.retune();
                Ok(())
            }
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
            Choice::Connect => settings::set_connect(!settings::connect()),
            Choice::Parameters => parameters::edit(settings::text()),
            Choice::Exit => Ok(()),
        }
    }

    fn survey(&mut self) -> Result<()> {
        let places = places(&self.found);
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
        self.refresh()
    }

    fn refresh(&mut self) -> Result<()> {
        let text = settings::text();
        let mut stale = false;
        let on = self.shared.on_cable();
        let receiver = settings::receiver();
        let chosen = receiver.as_ref().map(|it| it.id.as_str());
        let status = self.shared.status_of(chosen);
        let format = settings::format();
        let output = endpoint::current().unwrap_or_default();
        for (item, choice) in &self.items {
            if let Choice::Nudge(steps) = choice {
                let enabled = self.shared.nudgeable(*steps);
                stale |= item.is_enabled() != enabled;
                item.set_enabled(enabled);
            }
            item.set_checked(match choice {
                Choice::Output(id) => *id == output,
                Choice::Receiver(id) => on && receiver.as_ref().is_some_and(|it| it.id == *id),
                Choice::Quality(step) => *step == format,
                Choice::Rate(rate) => *rate == format.rate,
                Choice::Bits(bits) => *bits == format.bits,
                Choice::Codec(codec) => *codec == settings::codec(),
                Choice::Title(title) => *title == settings::title(),
                Choice::Colour(colour) => *colour == settings::colour(),
                Choice::Language(code) => *code == text.code,
                Choice::Autostart => settings::autostart(),
                Choice::Connect => settings::connect(),
                Choice::Nudge(_)
                | Choice::Retune
                | Choice::OwnTitle
                | Choice::Parameters
                | Choice::Exit => false,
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
            Status::Playing(lag) => {
                let stream = text.stream(self.shared.codec(), format, lag);
                format!("{name}: {stream}")
            }
            _ if !on => text.local.to_owned(),
            Status::Quiet => text.joining.replace(NAME, &name),
            Status::Unset => text.choose.to_owned(),
            Status::Missing => text.missing.replace(NAME, &name),
            Status::Busy => text.busy.replace(NAME, &name),
            Status::Refused => text.refused.replace(NAME, &name),
        };
        let shown = (text, icon);
        if self.shown.as_ref() != Some(&shown) {
            stale = true;
            self.status.set_text(shown.0.replace('&', "&&"));
            let window = HWND(self.icon.window_handle());
            unsafe { SetWindowTextW(window, &HSTRING::from(&shown.0)) }?;
            let icon = Icon::from_resource(icon, None)?;
            let taken = self.icon.set_tooltip(Some(&shown.0));
            let taken = taken.and_then(|()| self.icon.set_icon(Some(icon)));
            self.shown = taken.is_ok().then_some(shown);
        }
        if stale {
            repaint();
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
