mod audition;
mod cache;
mod edit;
pub(crate) mod preset;
pub(crate) mod voice;
pub(crate) mod score;

use preset::NotePreset;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use voice::Voice;

const HELD: u64 = 0x80;
const SERIAL_MASK: u64 = !0xff;
const VOICES: usize = 4;

#[derive(Clone, Default)]
pub struct PianoControl {
    state: Arc<ControlState>,
}

#[derive(Default)]
struct ControlState {
    keyboard: crate::midi::tuning::Keyboard,
    cents: AtomicU64,
    bend: AtomicU64,
    event: AtomicU64,
    consumed: AtomicU64,
    strikes: audition::Queue,
    edit: AtomicU64,
}

impl PianoControl {
    pub(crate) fn strike(&self, note: u8) { self.state.strikes.push(note); }

    pub(crate) fn preview_note(&self, note: f64) {
        self.state
            .edit
            .store((note + 1.).to_bits(), Ordering::Release);
    }

    pub(crate) fn stop_strikes(&self) {
        self.state.strikes.stop();
        self.state.edit.store(u64::MAX, Ordering::Release);
    }

    pub(crate) fn set_tuning(&self, t: Option<&crate::model::tuning::Tuning>) {
        self.state.keyboard.update(t)
    }
    pub fn set_note(&self, note: Option<u8>) {
        self.set_bent_note(note, 0.)
    }
    pub(crate) fn bend(&self, cents: f64) {
        self.state.bend.store(cents.to_bits(), Ordering::Release);
    }
    pub(crate) fn set_bent_note(&self, note: Option<u8>, cents: f64) {
        self.bend(cents);
        self.state.cents.store(cents.to_bits(), Ordering::Release);
        if let Some(note) = note {
            let _ = self
                .state
                .event
                .try_update(Ordering::AcqRel, Ordering::Acquire, |previous| {
                    Some(
                        (previous.wrapping_add(0x100) & SERIAL_MASK)
                            | HELD
                            | u64::from(note.min(127)),
                    )
                });
        } else {
            self.state.event.fetch_and(!HELD, Ordering::AcqRel);
        }
    }
}

pub(super) struct PianoSynth {
    control: PianoControl,
    presets: Box<[NotePreset]>,
    keys: audition::Keys,
    edit: edit::EditTone,
    voices: [Voice; VOICES],
    sample_rate: f64,
    current_bend: f64,
    serial: u64,
    pressed: Option<usize>,
    attack_frames: u32,
    minimum_frames: u32,
    release_decay: f32,
}

impl PianoSynth {

    pub fn new(sample_rate: u32, control: PianoControl) -> Self {
        let sample_rate = f64::from(sample_rate);

        let serial = control.state.consumed.load(Ordering::Acquire);
        Self {
            control,
            sample_rate,
            keys: audition::Keys::new(sample_rate),
            edit: edit::EditTone::new(sample_rate),
            presets: (0..=127)
                .map(|note| NotePreset::new(note, sample_rate))
                .collect(),
            voices: std::array::from_fn(|_| Voice::default()),
            current_bend: 0.,
            serial,
            pressed: None,
            attack_frames: (sample_rate * 0.002).round().max(1.0) as u32,
            minimum_frames: (sample_rate * 0.055).round().max(1.0) as u32,
            release_decay: (-6.907_755 / (sample_rate * 0.12)).exp() as f32,
        }
    }

    pub fn begin_buffer(&mut self) {
        self.keys.begin_buffer(&self.control.state.strikes);
        if self.control.state.edit.load(Ordering::Acquire) != 0 {
            match self.control.state.edit.swap(0, Ordering::AcqRel) {
                0 => {}
                u64::MAX => self.edit.stop(),
                key => self.edit.start(f64::from_bits(key) - 1.),
            }
        }
        for voice in &mut self.voices {
            voice.prune_partials();
        }
        let event = self.control.state.event.load(Ordering::Acquire);
        let serial = event & SERIAL_MASK;
        if serial != self.serial {
            self.serial = serial;
            if let Some(pressed) = self.pressed.take() {
                self.voices[pressed].release();
            }
            let index = self
                .voices
                .iter()
                .position(|voice| !voice.active())
                .unwrap_or_else(|| {

                    self.voices
                        .iter()
                        .enumerate()
                        .max_by_key(|(_, voice)| voice.age())
                        .map_or(0, |(index, _)| index)
                });
            let key = (event & 127) as u8;
            if let Some(base) = self.control.state.keyboard.pitch(key) {
                self.current_bend =
                    f64::from_bits(self.control.state.cents.load(Ordering::Acquire));
                let pitch = base + self.current_bend / 100.;
                let tuned;
                let preset = if pitch == f64::from(key) {
                    &self.presets[key as usize]
                } else {
                    tuned = NotePreset::tuned(pitch.clamp(0., 127.), self.sample_rate);
                    &tuned
                };
                self.voices[index] = Voice::strike(preset, event as u32);
                self.pressed = Some(index);
            }
            self.control.state.consumed.store(serial, Ordering::Release);
        }
        if let Some(i) = self.pressed {
            let cents = f64::from_bits(self.control.state.bend.load(Ordering::Acquire));
            self.voices[i].bend((cents - self.current_bend) / 100.);
            self.current_bend = cents;
        }
        if event & HELD == 0
            && let Some(pressed) = self.pressed.take()
        {
            self.voices[pressed].release();
        }
    }

    pub fn sample(&mut self) -> f32 {
        self.voices
            .iter_mut()
            .map(|voice| voice.sample(self.attack_frames, self.minimum_frames, self.release_decay))
            .sum::<f32>() + self.keys.sample() + self.edit.sample()
    }
}
