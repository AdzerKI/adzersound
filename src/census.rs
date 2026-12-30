use crate::spectrum::Spectrum;
use crate::tape::Frame;
use std::time::Duration;

pub struct Census {
    rate: f64,
    hole: f64,
    first: Option<f64>,
    last: f64,
    longest: f64,
    frames: usize,
    begun: Option<Duration>,
    span: (f64, usize),
    still: usize,
    spectrum: Spectrum,
    events: Vec<String>,
}

impl Census {
    pub fn new(rate: u32, hole: Duration) -> Self {
        Self {
            rate: rate as f64,
            hole: hole.as_secs_f64(),
            first: None,
            last: 0.0,
            longest: 0.0,
            frames: 0,
            begun: None,
            span: (0.0, 0),
            still: 0,
            spectrum: Spectrum::new(rate),
            events: Vec::new(),
        }
    }

    pub fn packet(&mut self, at: Duration, stamp: Duration, frames: &[Frame], broken: bool) {
        let at = at.as_secs_f64();
        let begun = *self.begun.get_or_insert(stamp);
        self.span = (stamp.saturating_sub(begun).as_secs_f64(), self.frames);
        if self.first.is_some() {
            let gap = at - self.last;
            self.longest = self.longest.max(gap);
            if gap > self.hole {
                self.note(at, "capture was silent for", gap);
            }
            if broken {
                self.tell(at, "Windows reported a gap in the sound");
            }
        }
        self.first.get_or_insert(at);
        self.last = at;
        self.frames += frames.len();
        for frame in frames {
            self.spectrum
                .feed((frame[0] as f64 + frame[1] as f64) / 2.0);
            if *frame == [0.0; 2] {
                self.still += 1;
            } else {
                self.wake(at);
            }
        }
    }

    pub fn event(&mut self, at: Duration, event: &str) {
        self.tell(at.as_secs_f64(), event);
    }

    pub fn report(mut self) -> String {
        self.wake(self.last);
        let (heard, passed) = (
            self.frames as f64 / self.rate,
            self.last - self.first.unwrap_or_default(),
        );
        let (clock, frames) = self.span;
        self.events.push(format!(
            "capture: {heard:.2} s of sound in {passed:.2} s, longest interval {:.0} ms, sound clock {:+.0} ppm to Windows",
            self.longest * 1000.0,
            (frames as f64 / self.rate / clock - 1.0) * 1e6
        ));
        self.events.join("\n")
    }

    pub fn spectrum(&self) -> String {
        let bands = self.spectrum.bands().into_iter();
        let bands: Vec<_> = bands
            .map(|(from, to, level)| format!("{from}–{to} kHz {level:.0}"))
            .collect();
        format!("spectrum, dB: {}", bands.join(", "))
    }

    fn wake(&mut self, at: f64) {
        let silence = std::mem::take(&mut self.still) as f64 / self.rate;
        if silence > self.hole {
            self.note(at, "silence ended after", silence);
        }
    }

    fn note(&mut self, at: f64, event: &str, length: f64) {
        self.tell(at, &format!("{event} {:.0} ms", length * 1000.0));
    }

    fn tell(&mut self, at: f64, event: &str) {
        self.events.push(format!("{at:.1} s: {event}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holes_breaks_and_silence_are_named_with_their_time() {
        let mut census = Census::new(1000, Duration::from_millis(60));
        let sound = [[0.5; 2]; 10];
        for (at, frames, broken) in [
            (10, &sound[..], true),
            (20, &sound[..], false),
            (120, &sound[..], false),
            (130, &sound[..], true),
            (140, &[[0.0; 2]; 80][..], false),
            (150, &sound[..], false),
        ] {
            let at = Duration::from_millis(at);
            census.packet(at, at, frames, broken);
        }
        assert_eq!(
            census.report(),
            "0.1 s: capture was silent for 100 ms\n\
             0.1 s: Windows reported a gap in the sound\n\
             0.1 s: silence ended after 80 ms\n\
             capture: 0.13 s of sound in 0.14 s, longest interval 100 ms, sound clock -142857 ppm to Windows"
        );
    }
}
