use super::super::Entry;
use super::{
    Result,
    score::{Note, Record},
    tensor::Tensor,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Serialize)]
struct ControllerNote<'a> {
    start: usize,
    length: usize,
    pitch: f64,
    direction: &'a str,
    articulation_seed: u32,
    dynamics_seed: u32,
    articulation_in: u32,
    articulation_out: u32,
    linked_after: bool,
    articulations: &'a [String],
    automatic_articulations: bool,
    dynamic: f32,
    automatic_dynamics: bool,
    vibrato_hz: Option<f32>,
    vibrato_phase: Option<f32>,
}

#[derive(Serialize)]
struct Request<'a> {
    version: u32,
    instrument: &'a str,
    vendor: &'a str,
    revision: String,
    notes: Vec<ControllerNote<'a>>,
    supported_articulations: &'a HashSet<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Controls {
    dynamic: f32,
    drift: f32,
    articulations: Vec<String>,
    vibrato_hz: Option<f32>,
    vibrato_phase: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Response {
    version: u32,
    controls: Vec<Controls>,
}

pub(super) fn prepare(
    entry: &Entry,
    notes: &mut [Note],
    records: &[Record],
    explicit_vibrato: bool,
    cancel: &AtomicBool,
) -> Result<Tensor> {
    let supported: HashSet<String> = entry.articulations.supported().into_iter().collect();
    let mut controls = Vec::with_capacity(notes.len());
    let mut first = 0;
    while first < notes.len() {
        let mut end = first + 1;
        while end < notes.len()
            && notes[end]
                .start
                .saturating_sub(notes[end - 1].start + notes[end - 1].length)
                < 200
        {
            end += 1;
        }
        if cancel.load(Ordering::Relaxed) {
            return Err("Instrument performance preparation cancelled".into());
        }
        // The official auxiliary request uses phrase-local clocks aligned to eight frames.
        let origin = notes[first]
            .performance_origin
            .unwrap_or_else(|| notes[first].start.saturating_sub(100) / 8 * 8);
        let request = Request {
            version: 2,
            instrument: &entry.name,
            vendor: &entry.vendor,
            revision: entry.selection.revision.to_string(),
            notes: notes[first..end]
                .iter()
                .map(|note| ControllerNote {
                    start: note.start - origin,
                    length: note.length,
                    pitch: note.pitch,
                    direction: &note.direction,
                    articulation_seed: note.articulation_seed,
                    dynamics_seed: note.dynamics_seed,
                    articulation_in: note.articulation_in,
                    articulation_out: note.articulation_out,
                    linked_after: note.linked_after,
                    articulations: &note.articulations,
                    automatic_articulations: note.automatic_articulations,
                    dynamic: note.dynamic,
                    automatic_dynamics: note.automatic_dynamics,
                    vibrato_hz: note.vibrato_hz,
                    vibrato_phase: note.vibrato_phase,
                })
                .collect(),
            supported_articulations: &supported,
        };
        let request = serde_json::to_vec(&request).map_err(|error| error.to_string())?;
        let output = super::super::controller::evaluate(&request, cancel)?;
        let response: Response = serde_json::from_slice(&output)
            .map_err(|error| format!("Invalid instrument controller response: {error}"))?;
        if response.version != 2 || response.controls.len() != end - first {
            return Err(
                "Instrument controller needs updating: performance protocol or note count mismatch"
                    .into(),
            );
        }
        controls.extend(response.controls);
        first = end;
    }
    for (note, control) in notes.iter().zip(&controls) {
        if !control.dynamic.is_finite()
            || !(0.0..=1.0).contains(&control.dynamic)
            || !control.drift.is_finite()
            || !control.vibrato_phase.is_finite()
            || control
                .vibrato_hz
                .is_some_and(|hz| !hz.is_finite() || !(4.0..=8.0).contains(&hz))
            || control
                .articulations
                .iter()
                .any(|name| note.automatic_articulations && !supported.contains(name))
        {
            return Err("Instrument controller returned invalid performance controls".into());
        }
    }
    for (note, control) in notes.iter_mut().zip(&controls) {
        if note.automatic_articulations {
            note.articulations.clone_from(&control.articulations);
        }
    }
    let width = if explicit_vibrato { 5 } else { 2 };
    let mut data = vec![0.; records.len() * width];
    for (row, record) in records.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Instrument performance preparation cancelled".into());
        }
        let note = &notes[record.owner];
        let control = &controls[record.owner];
        let output = &mut data[row * width..(row + 1) * width];
        output[0] = if note.automatic_dynamics {
            control.dynamic
        } else {
            note.dynamic
        };
        output[1] = control.drift;
        if explicit_vibrato && let Some(hz) = control.vibrato_hz {
            output[2] = control.vibrato_phase.cos();
            output[3] = control.vibrato_phase.sin();
            output[4] = hz;
        }
    }
    Ok(Tensor::new(vec![1, records.len(), width], data))
}
