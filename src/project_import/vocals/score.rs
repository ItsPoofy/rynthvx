use crate::model::{Group, GroupRef, Parameter, Project, QUARTER, pitch::PitchControl};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn tick(blick: i64) -> i64 {
    (blick as f64 * 480.0 / QUARTER as f64).round() as i64
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SingingNote<'a> {
    key: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    detune: Option<f64>,
    tick_on: i64,
    tick_off: i64,
    lyric: &'a str,
    phoneme: Option<String>,
}

#[derive(Default)]
struct Pitch {
    relative: BTreeMap<i64, f64>,
    absolute: BTreeMap<i64, Option<f64>>,
}

impl Pitch {
    fn collect(&mut self, group: &Group, reference: &GroupRef) {
        let position = |local: i64| {
            let global = reference.blick_offset.checked_add(local)?;
            reference.contains(global).then(|| tick(global))
        };
        if let Some(curve) = group.automation(&Parameter::Pitch) {
            for &(local, cents) in &curve.points {
                if let Some(time) = position(local) {
                    self.relative.insert(time, cents / 100.0);
                }
            }
        }
        for control in &group.pitch_controls {
            match control {
                PitchControl::Point(point) => {
                    if let Some(time) = position(point.pos) {
                        let pitch = point.pitch + f64::from(reference.pitch_offset);
                        self.absolute.insert(time, Some(pitch));
                        self.absolute.entry(time + 1).or_insert(None);
                    }
                }
                PitchControl::Curve(curve) => {
                    let mut last = None;
                    for (local, pitch) in curve.absolute_points() {
                        if let Some(time) = position(local) {
                            self.absolute
                                .insert(time, Some(pitch + f64::from(reference.pitch_offset)));
                            last = Some(time);
                        }
                    }
                    if let Some(time) = last {
                        self.absolute.entry(time + 1).or_insert(None);
                    }
                }
                PitchControl::Unsupported(_) => {}
            }
        }
    }

    fn encode(&self, notes: &[SingingNote<'_>]) -> Value {
        if self.absolute.is_empty() && self.relative.is_empty() {
            return Value::Null;
        }
        let absolute = !self.absolute.is_empty();
        let mut samples = self.absolute.clone();
        for (&time, &delta) in &self.relative {
            if !absolute {
                samples.insert(time, Some(delta));
                continue;
            }
            let index = notes.partition_point(|note| note.tick_on <= time);
            if let Some(note) = index.checked_sub(1).map(|i| &notes[i])
                && time < note.tick_off
            {
                samples
                    .entry(time)
                    .or_insert_with(|| Some(f64::from(note.key) + delta));
            }
        }
        let (ticks, values): (Vec<_>, Vec<_>) = samples.into_iter().unzip();
        json!({"ticks": ticks, "values": values, "isAbsolute": absolute})
    }
}

pub(super) fn document(project: &Project, name: &str, musicxml: bool) -> Result<Value, String> {
    let mut tracks = Vec::new();
    for track in &project.tracks {
        let mut pitch = Pitch::default();
        let mut notes = Vec::new();
        for reference in track.visible_references() {
            let group = project
                .group(&reference.group_id)
                .ok_or("Missing vocal group")?;
            pitch.collect(group, reference);
            for note in &group.notes {
                let Some((start, end)) = reference.note_range(note) else {
                    continue;
                };
                let key = note
                    .pitch
                    .checked_add(reference.pitch_offset)
                    .filter(|key| (0..=127).contains(key))
                    .ok_or("Vocal note outside MIDI range")?;
                let phonemes = note
                    .phonemes
                    .split_whitespace()
                    .map(|token| token.strip_prefix("xsampa:").unwrap_or(token))
                    .collect::<Vec<_>>()
                    .join(" ");
                notes.push(SingingNote {
                    key,
                    detune: musicxml.then(|| note.detune_cents()),
                    tick_on: tick(start),
                    tick_off: tick(end).max(tick(start) + 1),
                    lyric: &note.lyrics,
                    phoneme: (!phonemes.is_empty()).then_some(phonemes),
                });
            }
        }
        notes.sort_by_key(|note| note.tick_on);
        // Foreign singing tracks are monophonic. Split overlaps instead of truncating notes.
        let mut lanes: Vec<Vec<SingingNote>> = Vec::new();
        for note in notes {
            let start = note.tick_on;
            if let Some(lane) = lanes
                .iter_mut()
                .find(|lane| lane.last().is_none_or(|last| last.tick_off <= start))
            {
                lane.push(note);
            } else {
                lanes.push(vec![note]);
            }
        }
        for (index, lane) in lanes.into_iter().enumerate() {
            let label = if index == 0 {
                track.name.clone()
            } else {
                format!("{} ({})", track.name, index + 1)
            };
            tracks.push(json!({"name": label, "pitch": pitch.encode(&lane), "notes": lane}));
        }
    }
    let tempos = project
        .time
        .tempo
        .iter()
        .map(|tempo| json!({"tickPosition": tick(tempo.position), "bpm": tempo.bpm}))
        .collect::<Vec<_>>();
    let meters = project.time.meter.iter().map(|meter| {
        json!({"measurePosition": meter.index, "numerator": meter.numerator, "denominator": meter.denominator})
    }).collect::<Vec<_>>();
    Ok(json!({"formatVersion": 1, "project": {
        "name": name, "measurePrefix": 0, "tracks": tracks, "tempos": tempos, "timeSignatures": meters
    }}))
}
