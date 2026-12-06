pub mod midi;
mod worker;

use crate::synthesis::audio::{LoopControl, PianoControl, PlaybackControl, PlaybackSource, output::OutputSettings};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Sender},
    },
    thread,
};

#[derive(Clone, Default)]
pub(super) struct Snapshot {
    pub ready: bool,
    pub playing: bool,
    pub buffering: bool,
    pub position_seconds: Option<f64>,
    pub error: Option<String>,
    serial: u64,
    control: Option<PlaybackControl>,
    audition_error: Option<String>,
}

enum Command {
    Transport(u64, Transport),
    UpdateSource(Arc<PlaybackSource>),
    Configure(OutputSettings),
    Audition,
    Quit,
}

enum Transport {
    Load(Arc<PlaybackSource>, f64, bool),
    Control { playing: bool, seek: Option<f64> },
    Clear,
}

pub(super) struct Playback {
    tx: Sender<Command>,
    state: Arc<Mutex<Snapshot>>,
    latest: Arc<AtomicU64>,
    has_session: std::sync::atomic::AtomicBool,
    piano: PianoControl,
    looping: LoopControl,
    midi: Option<midi::Connection>,
    midi_recording: Arc<Mutex<bool>>,
    midi_tx: Sender<crate::midi::recording::Event>,
    midi_rx: mpsc::Receiver<crate::midi::recording::Event>,
    repaint: eframe::egui::Context,
}

impl Playback {
    pub fn new(repaint: eframe::egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let (midi_tx, midi_rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(Snapshot::default()));
        let latest = Arc::new(AtomicU64::new(0));
        let piano = PianoControl::default();
        let pending = Arc::clone(&latest);
        let published = Arc::clone(&state);
        let output_piano = piano.clone();
        let looping = LoopControl::default();
        let output_looping = looping.clone();
        let midi_repaint = repaint.clone();
        if let Err(error) = thread::Builder::new()
            .name("audio-control".into())
            .spawn(move || {
                worker::run(
                    rx,
                    published,
                    pending,
                    output_piano,
                    output_looping,
                    repaint,
                )
            })
        {
            state.lock().expect("new playback state").error =
                Some(format!("Could not start the audio thread: {error}"));
        }
        Self {
            tx,
            state,
            latest,
            has_session: std::sync::atomic::AtomicBool::new(false),
            piano,
            looping,
            midi: None,
            midi_recording: Arc::default(),
            midi_tx,
            midi_rx,
            repaint: midi_repaint,
        }
    }

    /// Applies output settings. When `reopens`, the stream is rebuilt and the
    /// caller must reload the project into it.
    pub fn configure(&self, settings: OutputSettings, reopens: bool) {
        if reopens {
            self.has_session.store(false, Ordering::Release);
            if let Ok(mut state) = self.state.lock() {
                if let Some(control) = &state.control {
                    control.pause();
                }
                state.ready = false;
                state.control = None;
            }
        }
        if self.tx.send(Command::Configure(settings)).is_err() {
            self.thread_stopped();
        }
    }

    /// Connects the named MIDI input, or disconnects when `name` is empty.
    pub fn set_midi_input(&mut self, name: &str) -> Result<(), String> {
        if self.midi.as_ref().is_some_and(|c| c.name == name) {
            return Ok(());
        }
        self.midi = None;
        self.piano.set_note(None);
        if name.is_empty() {
            return Ok(());
        }
        self.midi = Some(midi::connect(
            name,
            self.piano.clone(),
            self.tx.clone(),
            self.state.clone(),
            self.midi_recording.clone(),
            self.midi_tx.clone(),
            self.repaint.clone(),
        )?);
        Ok(())
    }

    pub fn start_midi_recording(&mut self) -> Result<(), String> {
        if self.midi.is_none() {
            return Err("Select a connected MIDI input device in Recording settings first.".into());
        }
        self.midi_rx.try_iter().for_each(drop);
        *self.midi_recording.lock().map_err(|_| "MIDI capture state is unavailable")? = true;
        Ok(())
    }

    pub fn stop_midi_recording(&self) {
        if let Ok(mut recording) = self.midi_recording.lock() {
            *recording = false;
        }
    }

    pub fn take_midi_events(&mut self) -> Vec<crate::midi::recording::Event> {
        self.midi_rx.try_iter().collect()
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut snapshot = self
            .state
            .lock()
            .map(|state| state.clone())
            .unwrap_or_default();
        if snapshot.serial != self.latest.load(Ordering::Acquire) {
            snapshot.ready = false;
            snapshot.playing = false;
            snapshot.buffering = false;
        } else if snapshot.ready
            && let Some(control) = &snapshot.control
        {
            snapshot.position_seconds = Some(control.position_seconds());
            snapshot.playing = snapshot.error.is_none() && control.is_playing();
            snapshot.buffering = snapshot.error.is_none() && control.buffering();
        }
        snapshot.error = snapshot.error.take().or(snapshot.audition_error.take());
        snapshot
    }

    pub fn sync_source(&self, audio: Arc<PlaybackSource>, seconds: f64, playing: bool) {
        let has_error = self
            .state
            .lock()
            .is_ok_and(|state| state.error.is_some());
        if self.has_session.load(Ordering::Acquire) && !has_error {
            if self.tx.send(Command::UpdateSource(audio)).is_err() {
                self.thread_stopped();
            }
        } else {
            self.has_session.store(true, Ordering::Release);
            self.send(Transport::Load(audio, seconds, playing));
        }
    }

    pub fn set_loop_range(&self, range: Option<(f64, f64)>) -> Result<(), String> {
        self.looping
            .set_range(range)
            .map_err(|error| error.to_string())
    }

    pub fn midi_note(&self) -> Option<u8> {
        self.midi.as_ref().and_then(midi::Connection::held_note)
    }

    pub fn midi_notes(&self) -> [u64; 2] {
        self.midi.as_ref().map_or([0; 2], midi::Connection::held_notes)
    }

    pub fn audition_key(&self, note: Option<u8>) {

        self.piano.set_note(note);
        if note.is_some() && self.tx.send(Command::Audition).is_err() {
            self.thread_stopped();
        }
    }

    pub fn control(&self, playing: bool, seek: Option<f64>) {

        if let Ok(mut state) = self.state.lock()
            && state.ready
            && state.serial == self.latest.load(Ordering::Acquire)
            && let Some(control) = &state.control
        {
            state.error = control
                .request(playing, seek)
                .err()
                .map(|error| error.to_string());
            return;
        }
        self.send(Transport::Control { playing, seek });
    }

    pub fn clear(&self) {
        self.has_session.store(false, Ordering::Release);
        if let Ok(mut state) = self.state.lock() {
            state.ready = false;
            state.playing = false;
            state.buffering = false;
            state.position_seconds = None;
        }
        self.send(Transport::Clear);
    }

    fn send(&self, command: Transport) {
        let serial = self.latest.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        if let Ok(mut state) = self.state.lock() {
            if matches!(&command, Transport::Clear | Transport::Load(..)) {
                if let Some(control) = &state.control {
                    control.pause();
                }
                state.ready = false;
                state.buffering = false;
            }
            match &command {
                Transport::Load(_, seconds, playing) => {
                    state.position_seconds = Some(*seconds);
                    state.playing = *playing;
                }
                Transport::Control { playing, seek } => {
                    if (!*playing || seek.is_some())
                        && let Some(control) = &state.control
                    {
                        control.pause();
                    }
                    state.playing = *playing;
                    if let Some(seconds) = seek {
                        state.position_seconds = Some(*seconds);
                    }
                }
                _ => {}
            }
        }
        if self.tx.send(Command::Transport(serial, command)).is_err() {
            self.thread_stopped();
        }
    }

    fn thread_stopped(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.error = Some("The audio output thread has stopped.".into());
            state.ready = false;
        }
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.midi = None;
        self.piano.set_note(None);
        self.latest.fetch_add(1, Ordering::AcqRel);
        if let Ok(state) = self.state.lock()
            && let Some(control) = &state.control
        {
            control.pause();
        }
        let _ = self.tx.send(Command::Quit);
    }
}
