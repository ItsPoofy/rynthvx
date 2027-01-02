use super::{Note, Project, Track};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mapping {
    pub first: i32,
    pub last: i32,
    pub middle: i32,
    pub reference: i32,
    pub span: i32,
    pub keys: Vec<Option<i32>>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tuning {
    pub name: String,
    pub steps: Vec<f64>,
    pub reference_degree: i32,
    pub hz: f64,
    pub mapping: Option<Mapping>,
    pub labels: Vec<String>,
    pub highlight: Vec<usize>,
}
impl Default for Tuning {
    fn default() -> Self {
        Self::equal(12, 1200.)
    }
}
impl Tuning {
    pub fn equal(n: usize, period: f64) -> Self {
        Self {
            name: format!("{n} equal divisions"),
            steps: (1..=n).map(|i| period * i as f64 / n as f64).collect(),
            reference_degree: 0,
            hz: 440.,
            mapping: None,
            labels: vec![],
            highlight: vec![],
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.steps.is_empty()
            || self.steps.len() > 1024
            || !(1.0..=40000.).contains(&self.hz)
            || self.reference_degree.unsigned_abs() > 1000000
        {
            return Err("Invalid tuning length or reference".into());
        }
        let mut prev = 0.;
        for &v in &self.steps {
            if !v.is_finite() || v - prev < 0.1 || v > 24000. {
                return Err(
                    "Use ascending intervals at least 0.1 cent apart, up to 24000 cents".into(),
                );
            }
            prev = v;
        }
        if self.labels.len() > self.steps.len()
            || self.highlight.iter().any(|&i| i >= self.steps.len())
        {
            return Err("Degree outside scale".into());
        }
        if let Some(m) = &self.mapping {
            if m.keys.len() > 128
                || !(0..=127).contains(&m.first)
                || !(m.first..=127).contains(&m.last)
                || !(0..=127).contains(&m.middle)
                || !(0..=127).contains(&m.reference)
                || !(0..=1024).contains(&m.span)
                || m.keys.iter().flatten().any(|d| d.unsigned_abs() > 100000)
                || m.degree(m.reference) != Some(self.reference_degree)
            {
                return Err("Invalid or unmapped keyboard reference".into());
            }
        }
        Ok(())
    }
    pub fn size(&self) -> i32 {
        self.steps.len() as i32
    }
    pub fn period(&self) -> f64 {
        *self.steps.last().unwrap()
    }
    fn cents(&self, d: i32) -> f64 {
        let i = d.rem_euclid(self.size());
        f64::from(d.div_euclid(self.size())) * self.period()
            + if i == 0 {
                0.
            } else {
                self.steps[i as usize - 1]
            }
    }
    pub fn pitch(&self, d: i32) -> f64 {
        69. + 12. * (self.hz / 440.).log2()
            + (self.cents(d) - self.cents(self.reference_degree)) / 100.
    }
    pub fn nearest(&self, p: f64) -> i32 {
        let c = (p - self.pitch(0)) * 100.;
        let q = (c / self.period()).floor() as i32;
        let r = c - f64::from(q) * self.period();
        let d = q
            .saturating_mul(self.size())
            .saturating_add(self.steps.partition_point(|v| *v <= r) as i32);
        if p - self.pitch(d) > self.pitch(d.saturating_add(1)) - p {
            d.saturating_add(1)
        } else {
            d
        }
    }
    pub fn key(&self, key: i32) -> Option<f64> {
        let degree = match &self.mapping {
            Some(m) => m.degree(key)?,
            None => key - 69 + self.reference_degree,
        };
        Some(self.pitch(degree))
    }
    pub fn label(&self, d: i32) -> String {
        if self.labels.is_empty()
            && matches!(self.size(), 12 | 24)
            && (self.period() - 1200.).abs() < 1e-7
            && self
                .steps
                .iter()
                .enumerate()
                .all(|(i, v)| (*v - 1200. * (i + 1) as f64 / self.size() as f64).abs() < 1e-7)
        {
            let double = 138 + (d - self.reference_degree) * (24 / self.size());
            let key = double.div_euclid(2);
            let name = [
                "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
            ][key.rem_euclid(12) as usize];
            return format!(
                "{name}{}{}",
                if double.rem_euclid(2) == 1 { "+" } else { "" },
                key.div_euclid(12) - 1
            );
        }
        let i = d.rem_euclid(self.size()) as usize;
        if let Some(s) = self.labels.get(i) {
            return format!("{} {}", s, d.div_euclid(self.size()));
        }
        format!("{} / {}", i, d.div_euclid(self.size()))
    }
    pub fn bounds(&self, d: i32) -> (f32, f32) {
        let p = self.pitch(d);
        (
            (0.5 + (self.pitch(d + 1) + p) * 0.5) as f32,
            (0.5 + (self.pitch(d - 1) + p) * 0.5) as f32,
        )
    }
}
impl Mapping {
    pub(super) fn degree(&self, key: i32) -> Option<i32> {
        if !(self.first..=self.last).contains(&key) {
            return None;
        }
        let n = self.keys.len() as i32;
        let k = key - self.middle;
        if n == 0 {
            return Some(k);
        }
        Some(k.div_euclid(n) * self.span + self.keys[k.rem_euclid(n) as usize]?)
    }
}
impl Project {
    pub fn tuning_for<'a>(&'a self, t: &'a Track) -> Option<&'a Tuning> {
        if t.bypass_tuning {
            None
        } else {
            t.tuning.as_ref().or(self.tuning.as_ref())
        }
    }
}
pub(crate) fn detune_cents(fields: &super::Extra) -> f64 {
    fields.get("detune").and_then(|v| v.as_f64()).unwrap_or(0.)
}
impl Note {
    pub fn detune_cents(&self) -> f64 {
        detune_cents(&self.extra)
    }
    pub fn transposed(&self, offset: i32) -> f64 {
        f64::from(self.pitch) + f64::from(offset) + self.detune_cents() / 100.
    }
    pub fn sounding(&self) -> f64 {
        self.transposed(0)
    }
    pub fn grid_offset(&self) -> f64 {
        self.extra
            .get("rvxGridCents")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.)
    }
    pub fn fine(&self) -> f64 {
        self.detune_cents() - self.grid_offset()
    }
    pub fn base(&self) -> f64 {
        f64::from(self.pitch) + self.grid_offset() / 100.
    }
    pub fn set_fine(&mut self, c: f64) {
        let total = self.grid_offset() + c;
        self.extra.insert(
            "detune".into(),
            if total == 0. { 0.into() } else { total.into() },
        );
    }
    pub fn tune(&mut self, t: Option<&Tuning>, degree: i32, fine: f64) {
        let base = t.map_or(f64::from(degree) + 69., |s| s.pitch(degree));
        self.pitch = base.round().clamp(0., 127.) as i32;
        if let Some(s) = t {
            self.extra.insert("rvxDegree".into(), degree.into());
            self.extra.insert(
                "rvxGridCents".into(),
                ((base - f64::from(self.pitch)) * 100.).into(),
            );
            let (high, low) = s.bounds(degree);
            self.extra.insert(
                "rvxRow".into(),
                serde_json::json!([high - self.pitch as f32, low - self.pitch as f32]),
            );
        } else {
            self.extra.remove("rvxDegree");
            self.extra.remove("rvxGridCents");
            self.extra.remove("rvxRow");
        }
        self.set_fine(fine)
    }
    pub fn degree(&self, scale: &Tuning) -> i32 {
        if let Some(d) = self
            .extra
            .get("rvxDegree")
            .and_then(|v| v.as_i64())
            .and_then(|d| i32::try_from(d).ok())
            && (scale.pitch(d) - self.base()).abs() < 1e-8
        {
            return d;
        }
        scale.nearest(self.base())
    }
    pub fn regrid(&mut self, t: Option<&Tuning>, snap: bool) {
        if t.is_none() && !self.extra.contains_key("rvxGridCents") {
            return;
        }
        let p = self.sounding();
        let d = t.map_or((p.round() as i32).saturating_sub(69), |s| s.nearest(p));
        let target = t.map_or(f64::from(d) + 69., |s| s.pitch(d));
        self.tune(t, d, if snap { 0. } else { (p - target) * 100. })
    }
    pub fn row(&self, offset: i32) -> (f32, f32) {
        let p = self.pitch as f32 + offset as f32;
        if let Some(r) = self.extra.get("rvxRow").and_then(|v| v.as_array())
            && let [high, low] = r.as_slice()
        {
            return (
                p + high.as_f64().unwrap_or(0.) as f32,
                p + low.as_f64().unwrap_or(-1.) as f32,
            );
        }
        (p, p - 1.)
    }
}
