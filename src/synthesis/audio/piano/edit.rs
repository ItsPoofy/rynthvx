use std::f64::consts::TAU;

const PEAK: f64 = 0.1375;
const LEVEL: f64 = 0.0708;

pub(super) struct EditTone {
    radians: f64,
    attack_end: u32,
    release_start: u32,
    rise: f64,
    decay: f64,
    phase: f64,
    step: f64,
    age: u32,
    level: f64,
    attack: f64,
    velocity: f64,
    sustain: f64,
}

impl EditTone {
    pub(super) fn new(rate: f64) -> Self {
        Self {
            radians: TAU * 440. / rate,
            attack_end: (rate * 0.01).round() as u32,
            release_start: (rate * 0.5).round() as u32,
            rise: (-246. / rate).exp(),
            decay: (-14.402 / rate).exp(),
            phase: 0.,
            step: 0.,
            age: 0,
            level: 0.,
            attack: 0.,
            velocity: 0.,
            sustain: 0.,
        }
    }

    pub(super) fn start(&mut self, note: u8) {
        self.step = self.radians * 2_f64.powf((f64::from(note) - 69.) / 12.);
        if self.level > 0. && self.age < self.release_start {
            self.velocity = (self.level / (PEAK * self.attack)).min(1.);
        } else {
            self.velocity = 0.505;
            self.attack = (self.level / (PEAK * self.velocity)).clamp(0.01, 1.);
        }
        self.age = 0;
    }

    pub(super) fn stop(&mut self) {
        self.step = 0.;
        self.level = 0.;
    }

    pub(super) fn sample(&mut self) -> f32 {
        if self.step == 0. {
            return 0.;
        }
        if self.age < self.attack_end {
            self.attack = 1. - (1. - self.attack) * self.rise;
            self.velocity = 1. - (1. - self.velocity) * self.rise;
            self.level = PEAK * self.attack * self.velocity;
            self.sustain = (0.5348 * self.level).min(LEVEL);
        } else if self.age < self.release_start {
            self.level = self.sustain + (self.level - self.sustain) * self.decay;
        } else {
            self.level *= self.decay;
            if self.level < LEVEL * 0.01 {
                self.stop();
                return 0.;
            }
        }
        self.phase += self.step;
        if self.phase >= TAU {
            self.phase -= TAU;
        }
        self.age += 1;
        (self.phase.cos() * self.level) as f32
    }
}
