use crate::discovery::Found;
use crate::endpoint::{self, Knob};
use crate::format::{Codec, Format, SOURCE};
use crate::lag::{Control, Lesson, Step, usual};
use crate::tape::{LOST, Tape};
use crate::upnp::Renderer;
use crate::{Result, capture, parameters, route, settings, stream};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

const WATCH: Duration = Duration::from_millis(500);
const WAIT: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(40);
const SHARP: Duration = Duration::from_millis(150);
const REST: Duration = Duration::from_millis(750);
const TOUCH: Duration = Duration::from_millis(100);
const LOOK: u32 = 20;
const CHANGE: f64 = 0.06;
const ECHO: Duration = Duration::from_secs(3);
const HUSH: Duration = Duration::from_secs(5);
const NOTICE: f64 = 1.3;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Status {
    #[default]
    Quiet,
    Unset,
    Missing,
    Busy,
    Refused,
    Joining,
    Playing(Option<f64>),
}

#[derive(Default)]
pub struct Shared {
    status: Mutex<Status>,
    player: Mutex<Option<String>>,
    codec: Mutex<Option<Codec>>,
    claim: Mutex<Option<(String, Instant)>>,
    broken: Mutex<Option<Instant>>,
    chosen: AtomicBool,
    released: Mutex<Option<bool>>,
    anew: AtomicBool,
    leaving: AtomicBool,
    steps: AtomicI32,
    spare: AtomicBool,
}

impl Shared {
    pub fn choose(&self) {
        self.chosen.store(true, Ordering::Relaxed);
    }

    pub fn release(&self) {
        self.choose();
        *self.claim.lock().unwrap() = None;
        *self.released.lock().unwrap() = Some(true);
    }

    pub fn on_cable(&self) -> bool {
        let mut released = self.released.lock().unwrap();
        let on = endpoint::on_cable();
        *released = released.filter(|was| *was || !on).map(|_| on);
        on && released.is_none()
    }

    fn directed(&self) -> bool {
        let free = || self.released.lock().unwrap().is_none();
        self.on_cable() || free() && capture::sounding().unwrap_or(false)
    }

    pub fn retune(&self) {
        self.steps.store(0, Ordering::Relaxed);
        self.anew.store(true, Ordering::Relaxed);
    }

    pub fn nudge(&self, steps: i32) {
        self.steps.fetch_add(steps, Ordering::Relaxed);
    }

    pub fn nudgeable(&self, steps: i32) -> bool {
        let playing = matches!(self.status(), Status::Playing(Some(_)));
        playing && (steps > 0 || self.spare.load(Ordering::Relaxed))
    }

    pub fn leave(&self) {
        self.leaving.store(true, Ordering::Relaxed);
        let limit = Instant::now() + LOST;
        while self.engaged() && Instant::now() < limit {
            sleep(POLL);
        }
    }

    pub fn engaged(&self) -> bool {
        matches!(self.status(), Status::Joining | Status::Playing(_))
    }

    pub fn status(&self) -> Status {
        *self.status.lock().unwrap()
    }

    pub fn codec(&self) -> Codec {
        self.codec.lock().unwrap().unwrap_or(Codec::Wav)
    }

    pub fn status_of(&self, receiver: Option<&str>) -> Status {
        match self.status() {
            Status::Playing(_) if self.player.lock().unwrap().as_deref() != receiver => {
                Status::Joining
            }
            status => status,
        }
    }

    pub fn claim(&self, receiver: &str) {
        *self.released.lock().unwrap() = None;
        *self.claim.lock().unwrap() = Some((receiver.to_owned(), Instant::now()));
    }

    fn claimed(&self, receiver: &str) -> bool {
        let mut claim = self.claim.lock().unwrap();
        let claim = claim.take_if(|(wanted, _)| wanted == receiver);
        claim.is_some_and(|(_, since)| since.elapsed() < parameters::current().common.wait)
    }

    fn awaits(&self, receiver: &str) -> bool {
        let claim = self.claim.lock().unwrap();
        claim.as_ref().is_some_and(|(wanted, _)| wanted == receiver)
    }

    fn show(&self, status: Status) {
        *self.status.lock().unwrap() = status;
    }
}

pub fn run(shared: &Shared, found: &Found) -> Result<()> {
    windows_core::init_mta()?;
    let mut label = None;
    let wait = parameters::current().common.wait;
    let left = settings::take_left().filter(|left| *left < wait);
    let mut back = left.map(|_| Instant::now() + wait);
    loop {
        back = back.filter(|limit| Instant::now() < *limit);
        if back.is_some()
            && shared.directed()
            && let Some(receiver) = settings::receiver()
            && found.pick(&receiver.id).is_some()
        {
            shared.claim(&receiver.id);
            back = None;
        }
        if let Some(receiver) = settings::receiver()
            && label.as_ref() != Some(&receiver.name)
            && endpoint::label(&receiver.name).is_ok()
        {
            label = Some(receiver.name);
        }
        let status = step(shared, found);
        shared.show(status);
        if status == Status::Missing {
            found.seek();
        }
        sleep(match status {
            Status::Refused => LOST,
            Status::Busy => WAIT,
            _ => WATCH,
        });
    }
}

fn step(shared: &Shared, found: &Found) -> Status {
    if shared.leaving.load(Ordering::Relaxed) {
        return Status::Quiet;
    }
    let Some(receiver) = settings::receiver() else {
        return Status::Unset;
    };
    let Some(renderer) = found.pick(&receiver.id) else {
        return Status::Missing;
    };
    if !shared.claimed(&receiver.id) {
        shared.anew.store(false, Ordering::Relaxed);
        let directed = shared.directed();
        if !directed && (shared.chosen.load(Ordering::Relaxed) || !settings::connect()) {
            return Status::Quiet;
        }
        match renderer.free(settings::stream().as_deref()) {
            Ok(true) => {}
            Ok(false) if shared.status() == Status::Refused => return Status::Refused,
            Ok(false) => return Status::Busy,
            Err(_) => return Status::Missing,
        }
        if !directed && route::to_receiver().is_err() {
            return Status::Quiet;
        }
    }
    shared.choose();
    let format = settings::format();
    let codec = settings::codec().unwrap_or_else(|| fitting(&renderer, format));
    let outcome = play(&renderer, format, codec, shared, found);
    let same = settings::receiver().is_some_and(|it| it.id == receiver.id);
    let untouched = same && shared.directed();
    let heard = shared.status() != Status::Joining;
    let unheard = !heard && untouched && !shared.awaits(&receiver.id);
    let status = match outcome {
        Err(_) if renderer.position().is_err() => Status::Missing,
        Err(_) => Status::Refused,
        Ok(()) if unheard && !renderer.free(None).unwrap_or(true) => Status::Refused,
        Ok(()) => Status::Quiet,
    };
    let refused = status == Status::Refused && !heard && renderer.stopped();
    if refused || heard {
        let _ = settings::set_refused(&renderer.link(codec), format, refused);
    }
    if refused && settings::codec().is_none() {
        let next = renderer.link(fitting(&renderer, format));
        if !settings::refused(&next, format) {
            shared.claim(&receiver.id);
        }
    }
    status
}

fn fitting(renderer: &Renderer, format: Format) -> Codec {
    let known = renderer.codecs(format);
    let taken = |codec: &&Codec| !settings::refused(&renderer.link(**codec), format);
    let fit = known.iter().find(taken).or(known.first());
    fit.copied().unwrap_or(Codec::Wav)
}

fn play(
    renderer: &Arc<Renderer>,
    format: Format,
    codec: Codec,
    shared: &Shared,
    found: &Found,
) -> Result<()> {
    let tape = Arc::new(Tape::new(format));
    endpoint::tune(SOURCE)?;
    capture::start(tape.clone())?;
    let outcome = follow(renderer, codec, &tape, shared, found);
    tape.close();
    outcome
}

fn follow(
    renderer: &Arc<Renderer>,
    codec: Codec,
    tape: &Arc<Tape>,
    shared: &Shared,
    found: &Found,
) -> Result<()> {
    let wish = settings::codec();
    let head = renderer.head(tape.format, codec)?;
    let (mime, path, opening) = (head.mime, head.path, head.opening);
    let link = renderer.link(codec);
    let end = head.seconds - LOST.as_secs_f64();
    let port = stream::start(tape.clone(), head)?;
    let uri = format!("http://{}:{port}{path}", renderer.local()?);
    let (knob, turned) = (renderer.clone(), tape.clone());
    spawn(move || {
        while !turned.closed() && turn(&knob, &turned).is_err() {
            sleep(WATCH);
        }
    });
    let (played, recorded) = (renderer.clone(), tape.clone());
    spawn(move || guard(&played, &recorded));
    shared.show(Status::Joining);
    *shared.player.lock().unwrap() = Some(renderer.id.clone());
    *shared.codec.lock().unwrap() = Some(codec);
    let anew = shared.anew.swap(false, Ordering::Relaxed);
    if anew {
        *shared.broken.lock().unwrap() = None;
    }
    let title = settings::title();
    let measured = settings::START.all(&link);
    let start = renderer.adapter.reserve(tape.format, &measured);
    let start = start.map(seconds);
    let extra = settings::EXTRA.own(&link, tape.format).map(seconds);
    let expected = start.filter(|_| !anew);
    let broken = *shared.broken.lock().unwrap();
    let tuning = parameters::current();
    let rules = tuning.rules(renderer.adapter, tape.format);
    let mut control = Control::new(rules, expected, extra, broken);
    let ahead = control.ahead();
    tape.lead(ahead);
    if let Some(goal) = control.goal() {
        tape.fill(tuning.common.silence.max(goal + NOTICE).max(opening));
    }
    settings::set_stream(&uri)?;
    renderer.play(&uri, mime, &title)?;
    let (mut trusted, mut shown) = (anew || rules.early.is_zero(), None);
    let (mut second, mut heard, mut asked) = (None, Instant::now(), Instant::now());
    let keep = |control: &mut Control| {
        *shared.broken.lock().unwrap() = control.broken();
        match control.learned() {
            Some(Lesson::Start(lag)) if anew || start.is_none_or(|start| lag < start) => {
                settings::START.keep(&link, tape.format, lag)
            }
            Some(Lesson::Extra(extra)) => settings::EXTRA.keep(&link, tape.format, extra),
            _ => Ok(()),
        }
    };
    let again = || {
        let _ = renderer.stop();
        shared.claim(&renderer.id);
        Ok(())
    };
    while !tape.closed() && !tape.lost() {
        if tape.faltered() {
            if let Some(rise) = control.fail(Instant::now()) {
                tape.shift(-rise);
            }
            keep(&mut control)?;
        }
        if tape.deaf() || tape.head() > end {
            return again();
        }
        if asked.elapsed() > WATCH {
            let chosen = settings::receiver().filter(|receiver| receiver.id == renderer.id);
            let wanted = !shared.leaving.load(Ordering::Relaxed) && shared.directed();
            let Some(chosen) = chosen.filter(|_| wanted) else {
                return renderer.stop();
            };
            if chosen.places.first() != Some(&renderer.location) {
                shared.claim(&renderer.id);
                return Ok(());
            }
            let changed = settings::format() != tape.format
                || settings::codec() != wish
                || settings::title() != title
                || parameters::current() != tuning;
            if changed || shared.anew.load(Ordering::Relaxed) {
                return again();
            }
            shared.claimed(&renderer.id);
            asked = Instant::now();
        }
        let steps = shared.steps.load(Ordering::Relaxed);
        if steps != 0
            && !tape.holding()
            && let Some(change) = control.nudge(steps, Instant::now())
        {
            shared.steps.fetch_sub(steps, Ordering::Relaxed);
            tape.shift(-change);
            keep(&mut control)?;
            shared.spare.store(control.spare(), Ordering::Relaxed);
            shown = control.goal();
            shared.show(Status::Playing(shown));
        }
        let before = heard;
        let Ok(position) = renderer.position() else {
            found.seek();
            sleep(POLL);
            continue;
        };
        heard = Instant::now();
        if position.uri == uri
            && let Some(at) = position.seconds
            && second.replace(at).is_some_and(|last| last < at)
        {
            tape.release();
            if before.elapsed() < SHARP {
                let lag = tape.head() - at as f64;
                tape.trail(lag);
                trusted |= start.is_some_and(|start| usual(lag - ahead, start));
                if !trusted {
                    shared.retune();
                    return again();
                }
                if tape.holding() {
                    tape.open(control.goal().map_or(0.0, |goal| lag - goal));
                } else {
                    match control.observe(lag, heard) {
                        Step::Hold => {}
                        Step::Ratio(ratio) => tape.steer(ratio),
                        Step::Shift(excess) => tape.shift(excess),
                    }
                }
                keep(&mut control)?;
                shared.spare.store(control.spare(), Ordering::Relaxed);
                if let Some(lag) = control.lag()
                    && shown.is_none_or(|shown: f64| (shown - lag).abs() > CHANGE)
                {
                    shown = Some(lag);
                }
                shared.show(Status::Playing(shown));
            } else if shared.status() == Status::Joining {
                shared.show(Status::Playing(None));
            }
            sleep(REST);
            heard = Instant::now();
        }
        sleep(POLL);
    }
    Ok(())
}

fn guard(renderer: &Renderer, tape: &Tape) {
    let (mut proved, mut silent) = (false, None);
    while !tape.closed() {
        sleep(WATCH);
        if !tape.heard(ECHO) {
            silent = None;
            continue;
        }
        let asked = Instant::now();
        let answer = renderer.sounding();
        if !tape.heard(ECHO + asked.elapsed()) {
            silent = None;
            continue;
        }
        match answer {
            Ok(true) => (proved, silent) = (true, None),
            Ok(false) if proved && silent.is_none() => {
                silent = Some(Instant::now());
                tape.falter();
            }
            _ => {}
        }
        if silent.is_some_and(|since| since.elapsed() > HUSH) {
            return tape.deafen();
        }
    }
}

fn seconds(milliseconds: u32) -> f64 {
    milliseconds as f64 / 1000.0
}

fn turn(renderer: &Renderer, tape: &Tape) -> Result<()> {
    windows_core::init_mta()?;
    let knob = Knob::open()?;
    let mut known = renderer.volume()?;
    knob.set(known)?;
    let mut beat = 0;
    while !tape.closed() {
        sleep(TOUCH);
        beat += 1;
        let wanted = knob.volume()?;
        if wanted != known {
            beat = 0;
            if renderer.set_volume(wanted).is_ok() {
                known = wanted;
            }
        } else if beat % LOOK == 0
            && let Ok(actual) = renderer.volume()
            && actual != known
        {
            knob.set(actual)?;
            known = actual;
        }
    }
    Ok(())
}
