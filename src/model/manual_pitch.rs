// Rust port of OpenUtau UNote, MusicMath and RenderPhrase (8ec5dc67).
// Copyright (c) 2018 Jong Wook Kim. See LICENSE-OpenUtau.txt.
use super::Extra;
use serde::{Deserialize, Serialize};

pub(crate) const KEY: &str = "rvxManualPitch";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Point {
    pub ms: f64,
    pub cents: f64,
    pub shape: Shape,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Shape {
    Smooth,
    Linear,
    In,
    Out,
    Spline,
}
impl Shape {
    pub fn ease(self, t: f64) -> f64 {
        use std::f64::consts::{FRAC_PI_2, PI};
        match self {
            Self::Smooth | Self::Spline => (1.0 - (PI * t).cos()) * 0.5,
            Self::In => 1.0 - (FRAC_PI_2 * t).cos(),
            Self::Out => (FRAC_PI_2 * t).sin(),
            Self::Linear => t,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Bend {
    pub snap: bool,
    pub points: Vec<Point>,
}
impl Default for Bend {
    fn default() -> Self {
        Self {
            snap: true,
            points: [-40., 40.]
                .map(|ms| Point {
                    ms,
                    cents: 0.,
                    shape: Shape::Smooth,
                })
                .into(),
        }
    }
}
impl Bend {
    pub fn resolve(&mut self, previous_cents: f64) {
        if self.snap {
            self.points[0].cents = previous_cents;
        }
        self.points.last_mut().unwrap().cents = 0.;
    }
    // OpenUtau.Core/Util/SplineInterpolate.cs uses Catmull-Rom tangents
    // scaled by the length of the current segment.
    pub fn segment(&self, ticks: &[f64], end: f64, i: usize) -> Segment {
        let a = &self.points[i];
        let b = &self.points[i + 1];
        let (x0, x1) = (ticks[i], ticks[i + 1]);
        let (y0, y1) = (a.cents, b.cents);
        let spline = if a.shape == Shape::Spline && ticks.len() > 2 && x1 > x0 {
            let (prev_x, prev_y) = if i > 0 {
                (ticks[i - 1], self.points[i - 1].cents)
            } else {
                (x0.min(0.), y0)
            };
            let (next_x, next_y) = if i + 2 < ticks.len() {
                (ticks[i + 2], self.points[i + 2].cents)
            } else {
                (x1.max(end), y1)
            };
            let m0 = (y1 - prev_y) * (x1 - x0) / (x1 - prev_x);
            let m1 = (next_y - y0) * (x1 - x0) / (next_x - x0);
            Some([
                2. * y0 - 2. * y1 + m0 + m1,
                -3. * y0 + 3. * y1 - 2. * m0 - m1,
                m0,
            ])
        } else {
            None
        };
        Segment {
            x0,
            x1,
            y0,
            y1,
            shape: a.shape,
            spline,
        }
    }
    // The editor stores offsets in ms. RenderPhrase interpolates after mapping them to ticks.
    pub fn sample(&self, ticks: &[f64], end: f64, x: f64) -> f64 {
        let i = ticks.partition_point(|&p| p <= x);
        if i == 0 {
            return self.points[0].cents;
        }
        if i == ticks.len() {
            return self.points[i - 1].cents;
        }
        self.segment(ticks, end, i - 1).y(x)
    }
}

pub(crate) struct Segment {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
    shape: Shape,
    spline: Option<[f64; 3]>,
}
impl Segment {
    pub fn y(&self, x: f64) -> f64 {
        if x <= self.x0 {
            return self.y0;
        }
        if x >= self.x1 {
            return self.y1;
        }
        let t = (x - self.x0) / (self.x1 - self.x0);
        if let Some([a, b, c]) = self.spline {
            ((a * t + b) * t + c) * t + self.y0
        } else {
            self.y0 + (self.y1 - self.y0) * self.shape.ease(t)
        }
    }
    pub fn x(&self, y: f64) -> f64 {
        use std::f64::consts::{FRAC_PI_2, PI};
        let u = (y - self.y0) / (self.y1 - self.y0);
        let t = if let Some([a, b, c]) = self.spline {
            if y <= self.y0.min(self.y1) || y >= self.y0.max(self.y1) {
                return if y == self.y0 { self.x0 } else { self.x1 };
            }
            let mut t = u;
            for _ in 0..5 {
                let f = ((a * t + b) * t + c) * t + self.y0 - y;
                let slope = (3. * a * t + 2. * b) * t + c;
                if slope.abs() < 1e-6 {
                    break;
                }
                t = (t - f / slope).clamp(0., 1.);
            }
            t
        } else {
            match self.shape {
                Shape::Linear => u,
                Shape::Smooth | Shape::Spline => (1. - 2. * u).acos() / PI,
                Shape::In => (1. - u).acos() / FRAC_PI_2,
                Shape::Out => u.asin() / FRAC_PI_2,
            }
        };
        self.x0 + t * (self.x1 - self.x0)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Vibrato {
    pub length: f64,
    pub fade_in: f64,
    pub fade_out: f64,
    pub period: f64,
    pub depth: f64,
    pub shift: f64,
}
impl Default for Vibrato {
    fn default() -> Self {
        Self {
            length: 75.,
            fade_in: 10.,
            fade_out: 10.,
            period: 175.,
            depth: 25.,
            shift: 0.,
        }
    }
}
impl Vibrato {
    pub fn start(self) -> f64 {
        1. - self.length / 100.
    }
    pub fn sample(self, pos: f64, period: f64) -> f64 {
        let t = pos - self.start();
        if t < 0. || pos >= 1. || period <= 0. || self.length <= 0. {
            return 0.;
        }
        let fade_in = self.length * self.fade_in / 10000.;
        let fade_out = self.length * self.fade_out / 10000.;
        let level = if t < fade_in {
            t / fade_in
        } else if 1. - pos < fade_out {
            (1. - pos) / fade_out
        } else {
            1.
        };
        (std::f64::consts::TAU * (t / period + self.shift / 100.)).sin() * self.depth * level / 100.
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ManualPitch {
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
    pub bend: Option<Bend>,
    pub vibrato: Option<Vibrato>,
}
fn enabled_by_default() -> bool {
    true
}

impl Default for ManualPitch {
    fn default() -> Self {
        Self {
            enabled: true,
            bend: None,
            vibrato: None,
        }
    }
}
impl ManualPitch {
    pub fn enabled(extra: &Extra) -> bool {
        extra.get(KEY).is_some_and(|value| {
            value
                .get("enabled")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true)
        })
    }

    pub fn initialize(note: &mut super::Note) {
        if super::Sv1NoteMode::from_note(note) != super::Sv1NoteMode::Manual
            || note.extra.contains_key(KEY)
        {
            return;
        }
        let mut bend = Bend {
            snap: false,
            ..Default::default()
        };
        bend.points[0].ms = 0.;
        let flat = Self {
            enabled: true,
            bend: Some(bend),
            vibrato: Some(Vibrato {
                length: 0.,
                ..Default::default()
            }),
        };
        note.extra.insert(KEY.into(), serde_json::json!(flat));
    }

    pub fn read(extra: &Extra) -> Result<Self, String> {
        let Some(value) = extra.get(KEY) else {
            return Ok(Self::default());
        };
        let mut result: Self = serde_json::from_value(value.clone())
            .map_err(|e| format!("Invalid manual pitch data: {e}"))?;
        if let Some(b) = &result.bend
            && (b.points.len() < 2
                || b.points.windows(2).any(|p| p[0].ms > p[1].ms)
                || b.points
                    .iter()
                    .any(|p| p.ms.abs() > 3600000. || p.cents.abs() > 12800.))
        {
            return Err("Invalid pitch points".into());
        }
        if let Some(v) = result.vibrato
            && (!(5.0..=500.).contains(&v.period)
                || !(5.0..=200.).contains(&v.depth)
                || [
                    v.length,
                    v.shift,
                    v.fade_in,
                    v.fade_out,
                    v.fade_in + v.fade_out,
                ]
                .iter()
                .any(|x| !(0.0..=100.).contains(x)))
        {
            return Err("Invalid vibrato envelope".into());
        }
        if result.enabled {
            result.bend.get_or_insert_with(Bend::default);
            result.vibrato.get_or_insert(Vibrato {
                length: 0.,
                ..Default::default()
            });
        }
        Ok(result)
    }
}
