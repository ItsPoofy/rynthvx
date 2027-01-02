use std::{f32::consts::{FRAC_PI_2, TAU}, sync::atomic::{AtomicU8, AtomicUsize, Ordering}};

const KEYS: usize = 16;
const STOP: u8 = u8::MAX;
const HARMONICS: usize = 12;

#[derive(Default)]
pub(super) struct Queue {
    next: AtomicUsize,
    slots: [AtomicU8; KEYS],
}

impl Queue {
    pub(super) fn push(&self, key: u8) {
        let index = self.next.fetch_add(1, Ordering::Relaxed) % KEYS;
        self.slots[index].store(key.min(127) + 1, Ordering::Release);
    }

    pub(super) fn stop(&self) {
        for slot in &self.slots {
            slot.store(STOP, Ordering::Release);
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Partial {
    previous: f32,
    current: f32,
    coefficient: f32,
    level: f32,
}

#[derive(Clone, Copy, Default)]
struct Strike {
    partials: [Partial; HARMONICS],
    age: u32,
}

impl Strike {
    fn new(key: u8, rate: f32) -> Self {
        let frequency = (440. * 2_f64.powf((f64::from(key) - 69.) / 12.)) as f32;
        let step = TAU * frequency / rate;
        let mut strike = Self::default();
        for (index, partial) in strike.partials.iter_mut().enumerate() {
            let harmonic = (index + 1) as f32;
            let angle = step * harmonic;
            if angle >= std::f32::consts::PI { break; }
            let phase = FRAC_PI_2 * harmonic;
            *partial = Partial {
                previous: phase.sin(),
                current: (phase + angle).sin(),
                coefficient: 2. * angle.cos(),
                level: (-(index as f32) * frequency / 440.).exp(),
            };
        }
        strike
    }

    fn advance(&mut self) -> f32 {
        let mut sample = 0.;
        for p in &mut self.partials {
            let next = p.current * p.coefficient - p.previous;
            p.previous = p.current;
            p.current = next;
            sample += next * p.level;
        }
        self.age += 1;
        sample
    }
}

pub(super) struct Keys {
    sounds: Box<[Strike]>,
    envelope: Box<[f32]>,
    voices: [Strike; KEYS],
    active: u16,
}

impl Keys {
    pub(super) fn new(sample_rate: f64) -> Self {
        let rate = sample_rate as f32;
        let gain = 0.2 * 10_f32.powf(-3. / 20.);
        let envelope = (0..(rate * 0.5).round() as usize)
            .map(|i| {
                let t = i as f32 / rate;
                let attack = (t / 0.01).min(1.);
                let release = ((0.5 - t) / 0.1).min(1.);
                gain * attack * 10_f32.powf(-4. * t) * release
            })
            .collect();
        Self {
            sounds: (0..=127).map(|note| Strike::new(note, rate)).collect(),
            envelope,
            voices: [Strike::default(); KEYS],
            active: 0,
        }
    }

    pub(super) fn begin_buffer(&mut self, queue: &Queue) {
        for (i, slot) in queue.slots.iter().enumerate() {
            if slot.load(Ordering::Acquire) == 0 { continue; }
            match slot.swap(0, Ordering::AcqRel) {
                0 => {}
                STOP => self.active &= !(1 << i),
                note => {
                    self.voices[i] = self.sounds[usize::from(note - 1)];
                    self.active |= 1 << i;
                }
            }
        }
    }

    pub(super) fn sample(&mut self) -> f32 {
        let mut sum = 0.;
        let mut active = self.active;
        while active != 0 {
            let i = active.trailing_zeros() as usize;
            active &= active - 1;
            let key = &mut self.voices[i];
            sum += self.envelope[key.age as usize] * key.advance();
            if key.age as usize == self.envelope.len() {self.active &= !(1 << i);}
        }
        sum
    }
}
