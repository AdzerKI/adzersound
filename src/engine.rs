use crate::discovery::Found;
use crate::endpoint::{self, Knob};
use crate::format::SOURCE;
use crate::lag::{Control, Step};
use crate::stream::{self, PATH};
use crate::tape::{LOST, Tape};
use crate::upnp::Renderer;
use crate::{Result, capture, route, settings};
use std::sync::atomic::{AtomicBool, Ordering};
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
const MISSES: u32 = 2;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Status {
    #[default]
    Quiet,
    Unset,
    Missing,
    Busy,
    Refused,
    Joining,
    Tuning,
    Playing(Option<f64>),
}

#[derive(Default)]
pub struct Shared {
    status: Mutex<Status>,
    claim: Mutex<Option<String>>,
    chosen: AtomicBool,
}

impl Shared {
    pub fn choose(&self) {
        self.chosen.store(true, Ordering::Relaxed);
    }

    pub fn status(&self) -> Status {
        *self.status.lock().unwrap()
    }

    pub fn claim(&self, receiver: &str) {
        *self.claim.lock().unwrap() = Some(receiver.to_owned());
    }

    fn claimed(&self, receiver: &str) -> bool {
        let mut claim = self.claim.lock().unwrap();
        claim.take_if(|wanted| wanted == receiver).is_some()
    }

    fn show(&self, status: Status) {
        *self.status.lock().unwrap() = status;
    }
}

pub fn run(shared: &Shared, found: &Found) -> Result<()> {
    windows_core::init_mta()?;
    let mut label = None;
    loop {
        if let Some(receiver) = settings::receiver()
            && label.as_ref() != Some(&receiver.name)
            && endpoint::label(&receiver.name).is_ok()
        {
            label = Some(receiver.name);
        }
        let status = step(shared, found);
        shared.show(status);
        sleep(match status {
            Status::Refused => LOST,
            Status::Busy => WAIT,
            _ => WATCH,
        });
    }
}

fn step(shared: &Shared, found: &Found) -> Status {
    let Some(receiver) = settings::receiver() else {
        return Status::Unset;
    };
    let claimed = shared.claimed(&receiver.id);
    let Some(renderer) = found.pick(&receiver.id) else {
        return Status::Missing;
    };
    if !claimed {
        let directed = directed();
        if !directed && (shared.chosen.load(Ordering::Relaxed) || !settings::connect()) {
            return Status::Quiet;
        }
        match renderer.free() {
            Ok(true) => {}
            Ok(false) => return Status::Busy,
            Err(_) => return Status::Missing,
        }
        if !directed && route::to_receiver().is_err() {
            return Status::Quiet;
        }
    }
    shared.choose();
    match play(&renderer, shared) {
        Ok(()) => Status::Quiet,
        Err(_) => Status::Refused,
    }
}

fn play(renderer: &Arc<Renderer>, shared: &Shared) -> Result<()> {
    let tape = Arc::new(Tape::new(settings::format()));
    endpoint::tune(SOURCE)?;
    capture::start(tape.clone())?;
    let outcome = follow(renderer, &tape, shared);
    tape.close();
    outcome
}

fn follow(renderer: &Arc<Renderer>, tape: &Arc<Tape>, shared: &Shared) -> Result<()> {
    let head = renderer.adapter.head(tape.format);
    let mime = head.mime;
    let port = stream::start(tape.clone(), head)?;
    let uri = format!("http://{}:{port}{PATH}", renderer.local()?);
    let (knob, turned) = (renderer.clone(), tape.clone());
    spawn(move || {
        while !turned.closed() && turn(&knob, &turned).is_err() {
            sleep(WATCH);
        }
    });
    let (played, recorded) = (renderer.clone(), tape.clone());
    spawn(move || guard(&played, &recorded));
    shared.show(Status::Joining);
    let title = settings::title();
    renderer.play(&uri, mime, &title)?;
    let mut target = settings::lag();
    let measured = settings::measured(&renderer.id);
    let held = renderer.adapter.reserve(tape.format, &measured);
    let mut control = Control::new(target.map(seconds), held.map(seconds));
    let (mut second, mut heard, mut asked) = (None, Instant::now(), Instant::now());
    let keep = |held: f64| settings::set_held(&renderer.id, tape.format, (held * 1000.0) as u32);
    while !tape.closed() && !tape.lost() {
        if tape.deaf() {
            if let Some(held) = control.fail() {
                keep(held)?;
            }
            shared.claim(&renderer.id);
            return Ok(());
        }
        if asked.elapsed() > WATCH {
            let chosen = settings::receiver().is_some_and(|receiver| receiver.id == renderer.id);
            if !chosen || !directed() {
                return renderer.stop();
            }
            if settings::format() != tape.format || settings::title() != title {
                shared.claim(&renderer.id);
                return Ok(());
            }
            shared.claimed(&renderer.id);
            asked = Instant::now();
        }
        let before = heard;
        let Ok(position) = renderer.position() else {
            sleep(POLL);
            continue;
        };
        heard = Instant::now();
        if position.uri == uri
            && let Some(at) = position.seconds
            && second.replace(at).is_some_and(|last| last < at)
        {
            if before.elapsed() < SHARP {
                if target != settings::lag() {
                    target = settings::lag();
                    control.choose(target.map(seconds));
                }
                let lag = tape.head() - at as f64;
                match control.observe(lag) {
                    Step::Hold => {}
                    Step::Ratio(ratio) => tape.steer(ratio),
                    Step::Shift(excess) => tape.shift(excess),
                }
                if let Some(held) = control.learned() {
                    keep(held)?;
                }
                shared.show(if control.tuning() {
                    Status::Tuning
                } else {
                    Status::Playing(Some(lag))
                });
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
    let (mut proved, mut misses) = (false, 0);
    while !tape.closed() {
        sleep(WAIT);
        if !tape.loud() {
            misses = 0;
            continue;
        }
        match renderer.sounding() {
            Ok(true) => (proved, misses) = (true, 0),
            Ok(false) if proved => misses += 1,
            _ => {}
        }
        if misses == MISSES {
            return tape.deafen();
        }
    }
}

fn directed() -> bool {
    endpoint::on_cable() || capture::sounding().unwrap_or(false)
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
