use crate::Result;
use crate::census::Census;
use crate::endpoint::cable;
use crate::format::SOURCE;
use crate::tape::{Frame, Tape};
use crate::urgent::Urgent;
use std::collections::{BTreeSet, VecDeque};
use std::process;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};
use wasapi::{
    AudioCaptureClient, AudioClient, AudioRenderClient, BufferFlags, BufferInfo, Direction, Handle,
    SampleType, SessionState, StreamMode, WaveFormat,
};

const WAKE_MS: u32 = 50;
const LOOK: Duration = Duration::from_millis(100);
const HOLE: Duration = Duration::from_millis(60);
const BUFFER_HNS: i64 = 10_000_000;
const TICK_NS: u64 = 100;
const SILENT: BufferFlags = BufferFlags {
    data_discontinuity: false,
    silent: true,
    timestamp_error: false,
};

struct Tap {
    source: AudioCaptureClient,
    ready: Handle,
    silence: AudioRenderClient,
    room: AudioClient,
    _client: AudioClient,
    _urgent: Urgent,
}

impl Tap {
    fn open() -> Result<Self> {
        let format = WaveFormat::new(32, 32, SampleType::Float, SOURCE as usize, 2, None);
        let mut room = cable()?.get_iaudioclient()?;
        let mode = StreamMode::PollingShared {
            autoconvert: false,
            buffer_duration_hns: BUFFER_HNS,
        };
        room.initialize_client(&format, Direction::Render, mode, None)?;
        let silence = room.get_audiorenderclient()?;
        let mut client = cable()?.get_iaudioclient()?;
        let mode = StreamMode::EventsShared {
            autoconvert: false,
            buffer_duration_hns: BUFFER_HNS,
        };
        client.initialize_client(&format, Direction::Capture, mode, None)?;
        let ready = client.set_get_eventhandle()?;
        let source = client.get_audiocaptureclient()?;
        let tap = Self {
            source,
            ready,
            silence,
            room,
            _client: client,
            _urgent: Urgent::enter()?,
        };
        tap.hush()?;
        tap.room.start_stream()?;
        tap._client.start_stream()?;
        Ok(tap)
    }

    fn hush(&self) -> Result<()> {
        let room = self.room.get_available_space_in_frames()? as usize;
        if room > 0 {
            let silence = vec![0; room * size_of::<Frame>()];
            self.silence.write_to_device(&silence, Some(SILENT))?;
        }
        Ok(())
    }

    fn read(&self, mut packet: impl FnMut(&[Frame], &BufferInfo)) -> Result<()> {
        let _ = self.ready.wait_for_event(WAKE_MS);
        self.hush()?;
        let mut bytes = VecDeque::new();
        while self.source.get_next_packet_size()?.unwrap_or(0) > 0 {
            let about = self.source.read_from_device_to_deque(&mut bytes)?;
            packet(&frames(bytes.make_contiguous()), &about);
            bytes.clear();
        }
        Ok(())
    }
}

pub fn sounding() -> Result<bool> {
    Ok(players()?.iter().any(|&player| player != process::id()))
}

fn players() -> Result<BTreeSet<u32>> {
    let sessions = cable()?
        .get_iaudiosessionmanager()?
        .get_audiosessionenumerator()?;
    let mut active = BTreeSet::new();
    for index in 0..sessions.get_count()? {
        let session = sessions.get_session(index)?;
        if session.get_state()? == SessionState::Active {
            active.insert(session.get_process_id()?);
        }
    }
    Ok(active)
}

pub fn start(tape: Arc<Tape>) -> Result<()> {
    let (started, outcome) = channel();
    thread::spawn(move || {
        if let Err(error) = run(&tape, &started) {
            let _ = started.send(Err(error));
        }
        tape.close();
    });
    outcome.recv()?
}

pub fn listen(length: Duration) -> Result<String> {
    let tap = Tap::open()?;
    let mut census = Census::new(SOURCE, HOLE);
    let start = Instant::now();
    let (mut playing, mut looked) = (BTreeSet::new(), None);
    while start.elapsed() < length {
        if looked.is_none_or(|last: Instant| last.elapsed() > LOOK) {
            let active = players()?;
            if active != playing {
                census.event(start.elapsed(), &format!("playing processes {active:?}"));
                playing = active;
            }
            looked = Some(Instant::now());
        }
        tap.read(|frames, about| {
            let stamp = Duration::from_nanos(about.timestamp * TICK_NS);
            census.packet(
                start.elapsed(),
                stamp,
                frames,
                about.flags.data_discontinuity,
            );
        })?;
    }
    Ok(format!("{}\n{}", census.spectrum(), census.report()))
}

fn run(tape: &Tape, started: &Sender<Result<()>>) -> Result<()> {
    windows_core::init_mta()?;
    let tap = Tap::open()?;
    let _ = started.send(Ok(()));
    while !tape.closed() {
        tap.read(|frames, _| tape.record(frames))?;
    }
    Ok(())
}

fn frames(bytes: &[u8]) -> Vec<Frame> {
    let (samples, _) = bytes.as_chunks::<4>();
    let (frames, _) = samples.as_chunks::<2>();
    frames
        .iter()
        .map(|frame| frame.map(f32::from_le_bytes))
        .collect()
}
