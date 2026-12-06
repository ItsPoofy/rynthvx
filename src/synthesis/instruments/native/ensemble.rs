use super::super::{EffectiveNote, Entry, InstrumentSettings};
use super::{Result, archive::Archive, render, score::Note, wave_stream::WaveStream};
use std::{
    collections::VecDeque,
    ops::Range,
    sync::{Arc, atomic::AtomicBool},
};

struct Member {
    stream: WaveStream,
    pending: VecDeque<f32>,
    complete: bool,
    player: usize,
}
pub struct EnsembleStream {
    members: Vec<Member>,
    published: usize,
    pub(crate) frames: usize,
    pub(crate) eval_begin: usize,
    players: usize,
}

fn fnv(bytes: &[u8], mut state: u64) -> u64 {
    for &byte in bytes {
        state = (state ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    state
}
fn combine(a: u64, b: u64) -> u64 {
    a ^ b
        .wrapping_add(a << 6)
        .wrapping_add(a >> 2)
        .wrapping_add(0x9e3779b9)
}
fn pitch_offsets(notes: &[Note], member: u32) -> Result<Vec<f64>> {
    let raw = notes
        .iter()
        .map(|note| {
            if note.duration_ticks == 0 {
                return Err("Instrument ensemble requires original note duration".into());
            }
            let pitch = note.pitch as f32;
            let pitch = if pitch == 0. { 0. } else { pitch };
            let a = fnv(&note.duration_ticks.to_le_bytes(), 0xcbf29ce484222325);
            let b = fnv(&pitch.to_le_bytes(), 0xcbf29ce484222325);
            let seed = note.pitch_seed.wrapping_add(member.wrapping_mul(7919));
            let h = combine(combine(a, b), fnv(&seed.to_le_bytes(), 0xffff9ce484222325));
            let draw = (h.wrapping_mul(0x5deece66d).wrapping_add(11) >> 16) as u32;
            Ok(((draw as f32 * 2f32.powi(-32)).min(0.999_999_9) - 0.5) as f64)
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(notes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let mut total = 0f64;
            for delta in -2isize..=2 {
                total += raw[(i as isize + delta).clamp(0, raw.len() as isize - 1) as usize];
            }
            (total * f64::from(n.pitch_dispersion)) / 5.
        })
        .collect())
}

pub(crate) struct PreparedGroup {
    pub main: Arc<Archive>,
    pub wave_archive: Arc<Archive>,
    pub members: Vec<render::PreparedMember>,
    pub frames: usize,
    pub players: usize,
    pub controls: Vec<EffectiveNote>,
}

pub(crate) fn prepare_group(
    settings: &InstrumentSettings,
    entry: &Entry,
    notes: Vec<serde_json::Value>,
    ambient: u32,
    players: usize,
    cancel: Arc<AtomicBool>,
    waveform: Option<&std::path::Path>,
) -> Result<PreparedGroup> {
    if !(1..=128).contains(&players) {
        return Err("Invalid instrument player count".into());
    }
    let mut notes = notes
        .into_iter()
        .map(serde_json::from_value)
        .collect::<std::result::Result<Vec<Note>, _>>()
        .map_err(|e| format!("Instrument score: {e}"))?;
    super::score::validate(&notes)?;
    super::score::assign_performance_origins(&mut notes);
    let voices = super::super::polyphony::voices(
        &notes
            .iter()
            .map(|note| {
                (
                    note.start as i64,
                    (note.start + note.length) as i64,
                    note.pitch,
                )
            })
            .collect::<Vec<_>>(),
    );
    let frames = notes
        .iter()
        .map(|note| note.start + note.length)
        .max()
        .expect("validated notes")
        + 100;
    let main = super::archive::Archive::open(&entry.main, settings.accept_any_v4_signature)?;
    let auxiliary = if settings.local_performance {
        None
    } else {
        Some(super::auxiliary::open(
            entry,
            settings.accept_any_v4_signature,
        )?)
    };
    let wave_archive = match waveform {
        Some(path) => super::open_waveform(path, settings.accept_any_v4_signature)?,
        None => main.clone(),
    };
    let indices: Vec<_> = (0..voices.len() * players).collect();
    // 1.1.0b1 constructor 91ae0 dispatches member preparation through
    // parallel range body 13a830, retaining one stream state per member.
    let prepared = super::compute::map(&indices, cancel.clone(), |&index| {
        let member = index % players;
        let voice = &voices[index / players];
        let mut input: Vec<_> = voice.iter().map(|&index| notes[index].clone()).collect();
        if voices.len() > 1 {
            let exact_connections: Vec<_> = input
                .iter()
                .map(|note| (note.linked_before, note.linked_after))
                .collect();
            for note in &mut input {
                note.linked_before = false;
                note.linked_after = false;
            }
            let rows: Vec<_> = input
                .iter()
                .map(|note| {
                    (
                        note.start as i64,
                        (note.start + note.length) as i64,
                        note.pitch,
                    )
                })
                .collect();
            for (left, right) in super::super::polyphony::connected_pairs(&rows) {
                if exact_connections[left].1 && exact_connections[right].0 {
                    input[left].linked_after = true;
                    input[right].linked_before = true;
                }
            }
        }
        if players > 1 {
            let offsets = pitch_offsets(&input, member as u32)?;
            for (note, offset) in input.iter_mut().zip(offsets) {
                note.pitch = ((note.pitch as f32 as f64 + offset) as f32) as f64;
                let delta = (member as u32).wrapping_mul(7919);
                for seed in [
                    &mut note.pitch_seed,
                    &mut note.timbre_seed,
                    &mut note.articulation_seed,
                    &mut note.dynamics_seed,
                ] {
                    *seed = seed.wrapping_add(delta);
                }
            }
        }
        render::prepare_member_inputs(
            settings,
            entry,
            input,
            ambient.wrapping_add((member as u32).wrapping_mul(3)),
            players,
            cancel.clone(),
            &main,
            auxiliary.as_ref(),
            frames,
        )
    })?;
    let mut controls = vec![None; notes.len()];
    for (voice, member) in voices.iter().zip(prepared.iter().step_by(players)) {
        for (&index, control) in voice.iter().zip(&member.controls) {
            controls[index] = Some(control.clone());
        }
    }
    let controls = controls
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or("Instrument voices lost note controls")?;
    Ok(PreparedGroup {
        main,
        wave_archive,
        members: prepared,
        frames,
        players,
        controls,
    })
}

pub(crate) fn start_window(
    main: Arc<Archive>,
    wave_archive: Arc<Archive>,
    prepared: &[render::PreparedMember],
    tone: &[f32],
    eval_window: Range<usize>,
    cancel: Arc<AtomicBool>,
) -> Result<EnsembleStream> {
    let frames = prepared.first().map_or(0, |m| m.frames);
    let players = prepared.first().map_or(1, |member| member.players);
    let indices: Vec<_> = (0..prepared.len()).collect();
    let members = super::compute::map(&indices, cancel.clone(), |&index| {
        let member = &prepared[index];
        if member.frames != frames {
            return Err("Instrument member frame clocks disagree".into());
        }
        let stream = render::build_member_stream(
            member,
            tone,
            eval_window.clone(),
            cancel.clone(),
            main.clone(),
            wave_archive.clone(),
        )?;
        Ok(Member {
            stream,
            pending: VecDeque::new(),
            complete: false,
            player: index % players,
        })
    })?;
    Ok(EnsembleStream {
        members,
        published: 0,
        frames,
        eval_begin: eval_window.start,
        players,
    })
}

/// `tone` holds the per-model-frame tone-shift ratio (empty: no shift).
#[expect(
    clippy::too_many_arguments,
    reason = "Native synthesis contract keeps independent signal inputs, output buffers and cancellation explicit"
)]
pub fn prepare(
    settings: &InstrumentSettings,
    entry: &Entry,
    notes: Vec<serde_json::Value>,
    tone: &[f32],
    ambient: u32,
    players: usize,
    cancel: Arc<AtomicBool>,
    waveform: Option<&std::path::Path>,
) -> Result<EnsembleStream> {
    let group = prepare_group(
        settings,
        entry,
        notes,
        ambient,
        players,
        cancel.clone(),
        waveform,
    )?;
    start_window(
        group.main,
        group.wave_archive,
        &group.members,
        tone,
        0..group.frames,
        cancel,
    )
}
impl EnsembleStream {
    pub fn ready(&self) -> usize {
        self.eval_begin * 240 + self.published
    }

    pub fn advance(
        &mut self,
        cancel: Arc<AtomicBool>,
        emit: &mut impl FnMut(usize, Vec<f32>) -> Result<()>,
    ) -> Result<bool> {
        self.advance_with_pitch(cancel, emit, &mut |_, _, _| Ok(()))
    }

    pub fn advance_with_pitch(
        &mut self,
        cancel: Arc<AtomicBool>,
        emit: &mut impl FnMut(usize, Vec<f32>) -> Result<()>,
        emit_pitch: &mut impl FnMut(usize, usize, &[f32]) -> Result<()>,
    ) -> Result<bool> {
        let count = self.players;
        let ready = self
            .members
            .iter()
            .filter(|m| !m.complete)
            .map(|m| m.stream.ready())
            .min();
        let published = self.published;
        // The native advance method (94f10) also dispatches a parallel range.
        // Advance the least-ready members together; members ahead of that clock
        // wait so pending PCM stays bounded even across silence boundaries.
        super::compute::map_mut(&mut self.members, cancel.clone(), |_, member| {
            if member.complete || Some(member.stream.ready()) != ready {
                return Ok(());
            }
            member.complete = member.stream.advance(cancel.clone(), &mut |at, data| {
                if at != published + member.pending.len() / 8 {
                    return Err("Discontinuous instrument member stream".into());
                }
                member.pending.extend(data);
                Ok(())
            })?;
            Ok(())
        })?;
        for (index, member) in self.members.iter_mut().enumerate() {
            let (at, new_pitch) = member.stream.take_new_pitch();
            if !new_pitch.is_empty() {
                emit_pitch(index, at, new_pitch)?;
            }
        }
        let available = self
            .members
            .iter()
            .map(|m| m.pending.len() / 8)
            .min()
            .unwrap_or(0);
        if available > 0 {
            let mut output = vec![0.0; available * 8 * count];
            for frame in 0..available {
                for member in &mut self.members {
                    let begin = (frame * count + member.player) * 8;
                    for destination in &mut output[begin..begin + 8] {
                        *destination += member.pending.pop_front().unwrap();
                    }
                }
            }
            emit(self.published, output)?;
            self.published += available;
        }
        let complete = self.members.iter().all(|m| m.complete);
        if complete && self.members.iter().any(|m| !m.pending.is_empty()) {
            return Err("Instrument member source lengths disagree".into());
        }
        Ok(complete)
    }
}
