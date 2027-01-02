use crate::model::tuning::Tuning;
#[derive(Clone, Copy)]
struct Channel {
    rpn: [u8; 2],
    range: [u8; 2],
    bend: i16,
}
impl Default for Channel {
    fn default() -> Self {
        Self {
            rpn: [127; 2],
            range: [2, 0],
            bend: 0,
        }
    }
}
impl Channel {
    fn cents(self) -> f64 {
        f64::from(self.bend) / 8192. * (100. * f64::from(self.range[0]) + f64::from(self.range[1]))
    }
}
pub(crate) struct State {
    channels: [Channel; 16],
    offsets: [f64; 128],
    lower: u8,
    upper: u8,
}
impl Default for State {
    fn default() -> Self {
        Self {
            channels: [Channel::default(); 16],
            offsets: [0.; 128],
            lower: 0,
            upper: 0,
        }
    }
}
impl State {
    pub fn member(&self, ch: u8) -> Option<u8> {
        if ch > 0 && ch <= self.lower {
            Some(0)
        } else if ch < 15 && ch >= 15 - self.upper {
            Some(15)
        } else {
            None
        }
    }
    pub fn cents(&self, ch: u8, key: u8) -> f64 {
        self.offsets[key as usize]
            + self.channels[ch as usize].cents()
            + self
                .member(ch)
                .map_or(0., |m| self.channels[m as usize].cents())
    }
    pub fn bend(&mut self, ch: u8, value: i16) {
        self.channels[ch as usize].bend = value;
    }
    pub fn control(&mut self, ch: u8, cc: u8, value: u8) -> bool {
        let channel = &mut self.channels[ch as usize];
        match cc {
            101 => channel.rpn[0] = value,
            100 => channel.rpn[1] = value,
            6 | 38 if channel.rpn == [0, 0] => channel.range[usize::from(cc == 38)] = value,
            6 if channel.rpn == [0, 6] && matches!(ch, 0 | 15) && value <= 15 => {
                if ch == 0 {
                    self.lower = value
                } else {
                    self.upper = value
                }
                for i in 1..=value {
                    let member = if ch == 0 { i } else { 15 - i };
                    self.channels[member as usize].range = [48, 0];
                }
            }
            _ => return false,
        }
        true
    }
    pub fn sysex(&mut self, data: &[u8]) -> Result<bool, String> {
        let data = data.strip_suffix(&[247]).unwrap_or(data);
        let [127, _, 8, 2, _, count, body @ ..] = data else {
            return Ok(false);
        };
        if body.len() != usize::from(*count) * 4 || body.iter().any(|b| *b >= 128) {
            return Err("Invalid MTS single-note tuning message".into());
        }
        for row in body.chunks_exact(4) {
            if row[1..] == [127; 3] {
                continue;
            }
            self.offsets[row[0] as usize] = 100.
                * (f64::from(row[1]) - f64::from(row[0])
                    + (128. * f64::from(row[2]) + f64::from(row[3])) / 16384.);
        }
        Ok(true)
    }
}
pub fn mts(t: &Tuning) -> Result<Vec<u8>, String> {
    t.validate()?;
    let mut out = vec![];
    for start in [0, 64] {
        let mut bytes = vec![240, 127, 127, 8, 2, 0, 0];
        for key in start..start + 64 {
            if let Some(p) = t.key(key)
                && (0.0..128.).contains(&p)
            {
                let units = (p * 16384.).round() as u32;
                if units >= 0x1fffff {
                    return Err("MTS pitch exceeds representable range".into());
                }
                bytes.extend([
                    key as u8,
                    (units >> 14) as u8,
                    ((units >> 7) & 127) as u8,
                    (units & 127) as u8,
                ]);
                bytes[6] += 1;
            }
        }
        if bytes[6] > 0 {
            bytes.push(247);
            out.extend(bytes)
        }
    }
    if out.is_empty() {
        return Err("No keys in MTS pitch range".into());
    }
    Ok(out)
}
pub fn read_mts(bytes: &[u8]) -> Result<Tuning, String> {
    let mut state = State::default();
    let mut seen = [false; 128];
    for block in bytes.split_inclusive(|b| *b == 247) {
        if block.first() != Some(&240) || block.last() != Some(&247) || !state.sysex(&block[1..])? {
            return Err("Expected MTS single-note tuning changes".into());
        }
        for r in block[7..block.len() - 1].chunks_exact(4) {
            if r[1..] != [127; 3] {
                seen[r[0] as usize] = true;
            }
        }
    }
    let mut pitches: Vec<_> = (0..128)
        .filter(|i| seen[*i])
        .map(|i| i as f64 + state.offsets[i] / 100.)
        .collect();
    pitches.sort_by(f64::total_cmp);
    pitches.dedup();
    let first = *pitches.first().ok_or("Empty MTS mapping")?;
    let mut steps: Vec<_> = pitches.iter().skip(1).map(|p| (p - first) * 100.).collect();
    steps.push(12800.);
    let keys = (0..128)
        .map(|i| {
            if seen[i] {
                pitches
                    .binary_search_by(|p| p.total_cmp(&(i as f64 + state.offsets[i] / 100.)))
                    .ok()
                    .map(|v| v as i32)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    let reference = keys
        .iter()
        .position(|k| *k == Some(0))
        .ok_or("Missing MTS reference")? as i32;
    let t = Tuning {
        name: "MTS keyboard".into(),
        steps,
        hz: 440. * 2_f64.powf((first - 69.) / 12.),
        mapping: Some(crate::model::tuning::Mapping {
            first: 0,
            last: 127,
            middle: 0,
            reference,
            span: 128,
            keys,
        }),
        ..Tuning::default()
    };
    t.validate()?;
    Ok(t)
}

pub fn append_bends(
    controls: &mut Vec<crate::model::pitch::PitchControl>,
    note: &crate::model::Note,
    bends: &[(i64, f64)],
) {
    if bends.is_empty() {
        return;
    }
    let mut points = vec![(note.onset, note.sounding())];
    for &(dt, c) in bends {
        if dt >= 0 && dt < note.duration {
            let at = note.onset + dt;
            let (last, p) = *points.last().unwrap();
            if at > last + 1 {
                points.push((at - 1, p))
            }
            points.push((at, f64::from(note.pitch) + c / 100.))
        }
    }
    points.push((note.onset + note.duration - 1, points.last().unwrap().1));
    if let Some(mut curve) = crate::model::pitch::from_absolute(&points) {
        curve.extra.insert("rvxMidiBend".into(), true.into());
        controls.push(crate::model::pitch::PitchControl::Curve(curve))
    }
}

use std::sync::atomic::{AtomicU64, Ordering};
pub(crate) struct Keyboard([AtomicU64; 128]);
impl Default for Keyboard {
    fn default() -> Self {
        Self(std::array::from_fn(|k| {
            AtomicU64::new((k as f64).to_bits())
        }))
    }
}
impl Keyboard {
    pub fn update(&self, t: Option<&Tuning>) {
        for (i, key) in self.0.iter().enumerate() {
            let p = match t {
                None => i as f64,
                Some(s) => s.key(i as i32).unwrap_or(-1.),
            };
            key.store(p.to_bits(), Ordering::Release);
        }
    }
    pub fn pitch(&self, key: u8) -> Option<f64> {
        let p = f64::from_bits(self.0[usize::from(key & 127)].load(Ordering::Acquire));
        (0.0..=127.).contains(&p).then_some(p)
    }
}
