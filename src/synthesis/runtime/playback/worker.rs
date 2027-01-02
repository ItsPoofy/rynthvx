use super::{Command, Snapshot, Transport};
use crate::synthesis::audio::{
    AudioError, LoopControl, PianoControl, PlaybackSource, Player, output::OutputSettings,
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::Duration,
};

// While connected, the live control owns the cursor and play intent. While
// disconnected, transport commands update these values without opening hardware.
struct Project {
    audio: Arc<PlaybackSource>,
    seconds: f64,
    playing: bool,
}

enum Recovery {
    Keep,
    Reopen,
    Wait(AudioError),
}

impl Recovery {
    fn stream_failed(self, error: AudioError, pinned: bool, started: bool) -> Self {
        // A device removal takes precedence over a generic stream error.
        if matches!(self, Self::Wait(_)) {
            self
        } else if pinned && matches!(error, AudioError::OutputDisconnected) {
            Self::Wait(error)
        } else if started || matches!(self, Self::Reopen) {
            Self::Reopen
        } else {
            // A replacement failed before its first buffer. Wait for a real
            // device change or manual reconnect instead of retrying in a loop.
            Self::Wait(error)
        }
    }
}

#[derive(Default)]
struct Output {
    settings: OutputSettings,
    player: Option<Player>,
    project: Option<Project>,
    waiting: bool,
    error: Option<AudioError>,
    serial: u64,
}

impl Output {
    fn needs_default(&self) -> bool {
        !self.settings.device.is_empty()
            && matches!(self.error, Some(AudioError::OutputDisconnected))
    }

    fn detach(&mut self, published: &Mutex<Snapshot>) {
        // Synchronize with Playback::control's fast path. Do not hold the UI
        // lock while dropping a stream (which can join a driver thread).
        if let Ok(mut state) = published.lock() {
            if let Some(control) = state.control.take()
                && let Some(project) = &mut self.project
            {
                project.playing = control.is_playing();
                control.pause();
                project.seconds = control.position_seconds();
                if state.serial == self.serial {
                    state.position_seconds = Some(project.seconds);
                }
            }
            state.ready = false;
            state.playing = false;
            state.buffering = false;
            state.waiting_for_output = true;
        }
        self.waiting = true;
        self.player = None;
    }

    fn open(&mut self, piano: &PianoControl, looping: &LoopControl) -> Result<(), AudioError> {
        if self.player.is_none() {
            self.player = Some(Player::new(&self.settings, piano.clone(), looping.clone())?);
        }
        let player = self.player.as_mut().expect("created player");
        if let Some(project) = &self.project {
            player.pause();
            player.load_project(Arc::clone(&project.audio))?;
            player.seek(project.seconds)?;
        } else {
            player.start_output()?;
        }
        Ok(())
    }

    fn connect(&mut self, piano: &PianoControl, looping: &LoopControl) {
        self.error = self.open(piano, looping).err();
        self.waiting = self.error.is_some();
        if self.waiting {
            self.player = None;
        }
    }

    fn publish(&mut self, state: &mut Snapshot, latest: &AtomicU64) {
        if self.serial != latest.load(Ordering::Acquire) {
            return;
        }
        let control = self.player.as_ref().and_then(Player::control);
        // A load or reconnect prepares a paused stream. Start it only if a
        // newer pause, seek, project change or shutdown hasn't superseded it.
        if let (Some(control), Some(project)) = (&control, &self.project)
            && (state.control.is_none() || state.serial != self.serial)
            && let Err(error) = control.request(project.playing, None)
        {
            self.error = Some(error);
        }
        state.serial = self.serial;
        state.waiting_for_output = self.waiting;
        state.ready = control.is_some();
        state.playing = control.as_ref().is_some_and(|c| c.is_playing());
        state.buffering = control.as_ref().is_some_and(|c| c.buffering());
        state.position_seconds = control
            .as_ref()
            .map(|c| c.position_seconds())
            .or_else(|| self.project.as_ref().map(|p| p.seconds));
        state.control = control;
        state.error = self.error.as_ref().map(ToString::to_string);
    }
}

pub(super) fn run(
    rx: Receiver<Command>,
    #[cfg(windows)] notifications: std::sync::mpsc::Sender<Command>,
    published: Arc<Mutex<Snapshot>>,
    pending: Arc<AtomicU64>,
    piano: PianoControl,
    looping: LoopControl,
    repaint: eframe::egui::Context,
) {
    #[cfg(windows)]
    let mut monitor = None;
    let mut output = Output::default();
    loop {
        // Only live streams need periodic retirement of real-time mixer buffers.
        // With no device, sleep until a transport command or OS notification.
        let command = if output.player.is_some() {
            rx.recv_timeout(Duration::from_millis(10))
        } else {
            rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        #[cfg(windows)]
        if monitor.is_none()
            && matches!(
                &command,
                Ok(Command::Configure(_)
                    | Command::Audition
                    | Command::Transport(_, Transport::Load(..)))
            )
        {
            let registration = super::endpoints::Monitor::new(notifications.clone());
            if let Ok(mut state) = published.lock() {
                state.monitor_error = registration.as_ref().err().map(ToString::to_string);
            }
            monitor = registration.ok();
        }

        let mut recovery = Recovery::Keep;
        let mut refresh_devices = false;
        let was_waiting = output.waiting;
        let needed_default = output.needs_default();
        match command {
            Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(Command::Configure(next)) => {
                if output.settings.reopens(&next) {
                    // Playback::configure clears the old project before reopening.
                    output.player = None;
                    output.waiting = false;
                    output.error = None;
                } else if let Some(player) = &mut output.player
                    && let Err(error) = player.set_gain(next.linear_gain())
                {
                    output.error = Some(error);
                }
                output.settings = next;
            }
            Ok(Command::Audition) => {
                if output.waiting {
                    piano.stop_strikes();
                    piano.set_note(None);
                } else if output.player.is_none() {
                    output.connect(&piano, &looping);
                }
            }
            Ok(Command::UpdateSource(audio)) => {
                if let Some(project) = &mut output.project {
                    project.audio = Arc::clone(&audio);
                    if let Some(player) = &mut output.player {
                        output.error = player.update_project(audio).err();
                    }
                }
            }
            Ok(Command::Transport(serial, command)) => {
                output.serial = serial;
                match command {
                    Transport::Load(audio, seconds, playing) => {
                        output.project = Some(Project {
                            audio,
                            seconds,
                            playing,
                        });
                        if !output.waiting {
                            output.connect(&piano, &looping);
                        }
                    }
                    Transport::Control { playing, seek } => {
                        if let Some(project) = &mut output.project {
                            project.playing = playing;
                            if let Some(seconds) = seek {
                                project.seconds = seconds;
                            }
                            if let Some(player) = &output.player {
                                if !playing {
                                    player.pause();
                                }
                                if let Some(seconds) = seek {
                                    output.error = player.seek(seconds).err();
                                }
                            }
                        }
                    }
                    Transport::Clear => {
                        output.project = None;
                        if let Some(player) = &mut output.player {
                            player.clear();
                        }
                        output.waiting = false;
                        output.error = None;
                    }
                }
            }
            #[cfg(windows)]
            Ok(Command::Endpoint(change)) => {
                refresh_devices = true;
                if change.disconnected(&output.settings.device) {
                    recovery = Recovery::Wait(AudioError::OutputDisconnected);
                } else if output.settings.device.is_empty()
                    && (output.waiting || output.player.is_some())
                {
                    let current = output.player.as_ref().and_then(Player::endpoint_id);
                    if change.affects_default(current.as_ref().map(|id| id.id())) {
                        recovery = Recovery::Reopen;
                    }
                }
            }
            Ok(Command::Reconnect) => {
                refresh_devices = true;
                if output.waiting && !needed_default {
                    recovery = Recovery::Reopen;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
        }

        if let Some(player) = &output.player {
            player.drain_retired();
            if let Some(error) = player.error() {
                recovery = recovery.stream_failed(
                    error,
                    !output.settings.device.is_empty(),
                    player.stream_started(),
                );
            }
        }
        if !matches!(recovery, Recovery::Keep) {
            refresh_devices = true;
            output.detach(&published);
            if let Recovery::Wait(error) = recovery {
                output.error = Some(error);
            } else {
                output.connect(&piano, &looping);
            }
        }
        // Keep the replacement silent until the editor has paused transport
        // and explicitly configured the system default. Includes cold starts.
        let fallback = output.needs_default();
        if output.waiting && !was_waiting {
            piano.stop_strikes();
            piano.set_note(None);
        }
        let changed =
            refresh_devices || was_waiting != output.waiting || needed_default != fallback;
        if let Ok(mut state) = published.lock() {
            if changed {
                state.device_revision = state.device_revision.wrapping_add(1);
            }
            if needed_default != fallback {
                state.disconnected_device = fallback.then(|| output.settings.device.clone());
            }
            output.publish(&mut state, &pending);
        }
        if changed {
            repaint.request_repaint();
        }
    }
    piano.set_note(None);
}
