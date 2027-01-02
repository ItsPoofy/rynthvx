use crate::model::{Project, QUARTER, Track as ProjectTrack};
use midly::{
    Format, Header, MetaMessage, MidiMessage, Smf, Timing, Track as MidiTrack, TrackEvent,
    TrackEventKind,
    num::{u4, u7, u15, u24},
};
use std::path::Path;

const EXPORT_PPQN: u16 = 480;

#[derive(Clone)]
enum OwnedKind {
    TrackName(Vec<u8>),
    TimeSignature(u8, u8, u8, u8),
    Tempo(u32),
    Lyric(Vec<u8>),
    Port(u8),
    Controller(u8, u8, u8),
    Bend(u8, i16),
    NoteOn(u8, u8, u8),
    NoteOff(u8, u8, u8),
}

struct TimedEvent {
    tick: u64,
    order: u8,
    kind: OwnedKind,
}

fn blick_to_tick(blick: i64, ppqn: u16) -> u64 {
    let clamped = blick.max(0) as u128;
    let half = (QUARTER as u128) / 2;
    ((clamped * u128::from(ppqn) + half) / (QUARTER as u128)) as u64
}

fn sanitize_meta_text(text: &str) -> Vec<u8> {
    let mut bytes: Vec<u8> = text
        .chars()
        .map(|c| {
            if matches!(c, '\r' | '\n' | '\0') {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .into_bytes();
    if bytes.len() > super::MAX_TEXT {
        let mut end = super::MAX_TEXT;
        while end > 0 && (bytes[end] & 0b1100_0000) == 0b1000_0000 {
            end -= 1;
        }
        bytes.truncate(end);
    }
    bytes
}

fn encode_events<'a>(events: &'a mut [TimedEvent]) -> MidiTrack<'a> {
    events.sort_by_key(|event| (event.tick, event.order));
    let mut track = Vec::with_capacity(events.len() + 1);
    let mut last_tick = 0_u64;
    for event in events.iter() {
        let delta = u32::try_from(event.tick.saturating_sub(last_tick)).unwrap_or(u32::MAX);
        last_tick = event.tick;
        let kind = match &event.kind {
            OwnedKind::TrackName(name) => TrackEventKind::Meta(MetaMessage::TrackName(name)),
            OwnedKind::TimeSignature(n, d, c, b) => {
                TrackEventKind::Meta(MetaMessage::TimeSignature(*n, *d, *c, *b))
            }
            OwnedKind::Tempo(us) => TrackEventKind::Meta(MetaMessage::Tempo(u24::from(*us))),
            OwnedKind::Lyric(bytes) => TrackEventKind::Meta(MetaMessage::Lyric(bytes)),
            OwnedKind::Port(p) => TrackEventKind::Meta(MetaMessage::MidiPort((*p).into())),
            OwnedKind::Controller(channel, cc, v) => TrackEventKind::Midi {
                channel: (*channel).into(),
                message: MidiMessage::Controller {
                    controller: (*cc).into(),
                    value: (*v).into(),
                },
            },
            OwnedKind::Bend(channel, value) => TrackEventKind::Midi {
                channel: (*channel).into(),
                message: MidiMessage::PitchBend {
                    bend: midly::PitchBend::from_int(*value),
                },
            },
            OwnedKind::NoteOn(channel, key, vel) => TrackEventKind::Midi {
                channel: u4::from(*channel),
                message: MidiMessage::NoteOn {
                    key: u7::from(*key),
                    vel: u7::from(*vel),
                },
            },
            OwnedKind::NoteOff(channel, key, vel) => TrackEventKind::Midi {
                channel: u4::from(*channel),
                message: MidiMessage::NoteOff {
                    key: u7::from(*key),
                    vel: u7::from(*vel),
                },
            },
        };
        track.push(TrackEvent {
            delta: delta.into(),
            kind,
        });
    }
    track.push(TrackEvent {
        delta: 0.into(),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });
    track
}

fn build_tempo_events(project: &Project) -> Vec<TimedEvent> {
    let mut events = Vec::new();
    for meter in &project.time.meter {
        let pos = project.time.bar_position(meter.index);
        let tick = blick_to_tick(pos, EXPORT_PPQN);
        let num = meter.numerator.clamp(1, 64) as u8;
        let denom_power = meter.denominator.max(1).trailing_zeros().min(6) as u8;
        events.push(TimedEvent {
            tick,
            order: 0,
            kind: OwnedKind::TimeSignature(num, denom_power, 24, 8),
        });
    }
    for tempo in &project.time.tempo {
        let tick = blick_to_tick(tempo.position, EXPORT_PPQN);
        let micros = (60_000_000.0 / tempo.bpm.max(1.0))
            .round()
            .clamp(1.0, 16_777_215.0) as u32;
        events.push(TimedEvent {
            tick,
            order: 1,
            kind: OwnedKind::Tempo(micros),
        });
    }
    events
}

fn build_track_events(
    project: &Project,
    track: &ProjectTrack,
    mpe: bool,
    port: usize,
) -> Result<Vec<TimedEvent>, String> {
    let mut events = Vec::new();
    if !track.name.is_empty() {
        events.push(TimedEvent {
            tick: 0,
            order: 0,
            kind: OwnedKind::TrackName(sanitize_meta_text(&track.name)),
        });
    }
    let vocal = !track.is_instrument();
    let mut notes = Vec::new();
    let mut curves = std::collections::HashMap::new();
    let mut seen = std::collections::HashSet::new();
    for reference in track.visible_references() {
        let Some(group) = project.group(&reference.group_id) else {
            continue;
        };
        if !group.pitch_controls.is_empty() && seen.insert(group.uuid.as_str()) {
            index_curves(
                group,
                &mut curves,
                mpe || project.tuning_for(track).is_some(),
            );
        }
        for note in &group.notes {
            let Some((start_b, end_b)) = reference.note_range(note) else {
                continue;
            };
            notes.push((start_b, end_b, note, reference));
        }
    }
    notes.sort_by_key(|row| row.0);
    let tuned = mpe || !curves.is_empty() || notes.iter().any(|row| row.2.detune_cents() != 0.);
    let mut free = [0u64; 16];
    let range = if mpe || !curves.is_empty() { 48 } else { 2 };
    if tuned {
        if port >= 128 {
            return Err("MIDI port limit exceeded".into());
        }
        events.push(TimedEvent {
            tick: 0,
            order: 0,
            kind: OwnedKind::Port(port as u8),
        });
        if mpe {
            rpn(&mut events, 0, 6, 15);
        }
    }
    for (start_b, end_b, note, reference) in notes {
        let start_tick = blick_to_tick(start_b, EXPORT_PPQN);
        let end_tick = blick_to_tick(end_b, EXPORT_PPQN).max(start_tick + 1);
        let value = note.transposed(reference.pitch_offset);
        let pitch = value.round().clamp(0., 127.) as u8;
        let mut channel = 0;
        if tuned {
            channel = (u8::from(mpe)..16)
                .find(|&ch| (mpe || ch != 9) && free[ch as usize] <= start_tick)
                .ok_or("More than 15 simultaneous pitch channels on a MIDI track")?;
            if free[channel as usize] == 0 {
                rpn(&mut events, channel, 0, range);
            }
            free[channel as usize] = end_tick;
            let mut bends = std::collections::BTreeMap::from([(start_tick, value)]);
            if let Some(points) = curves.get(&note.id) {
                for &(pos, p) in points {
                    let tick =
                        blick_to_tick(pos.saturating_add(reference.blick_offset), EXPORT_PPQN);
                    if (start_tick..end_tick).contains(&tick) {
                        bends.insert(tick, p + f64::from(reference.pitch_offset));
                    }
                }
            }
            for (tick, p) in bends {
                let bend = ((p - f64::from(pitch)) * 8192. / f64::from(range)).round();
                if !(-8192.0..=8192.).contains(&bend) {
                    return Err("Pitch exceeds MIDI bend range".into());
                }
                events.push(TimedEvent {
                    tick,
                    order: 2,
                    kind: OwnedKind::Bend(channel, bend.min(8191.) as i16),
                });
            }
            events.push(TimedEvent {
                tick: end_tick,
                order: 1,
                kind: OwnedKind::Bend(channel, 0),
            });
        }
        if vocal {
            let lyric = note.lyrics.trim();
            if !lyric.is_empty() {
                events.push(TimedEvent {
                    tick: start_tick,
                    order: 2,
                    kind: OwnedKind::Lyric(sanitize_meta_text(lyric)),
                });
            }
        }
        events.push(TimedEvent {
            tick: start_tick,
            order: 3,
            kind: OwnedKind::NoteOn(channel, pitch, 100),
        });
        events.push(TimedEvent {
            tick: end_tick,
            order: 0,
            kind: OwnedKind::NoteOff(channel, pitch, 0),
        });
    }
    Ok(events)
}
fn index_curves(
    group: &crate::model::Group,
    out: &mut std::collections::HashMap<crate::model::EntityId, Vec<(i64, f64)>>,
    all: bool,
) {
    use crate::model::PitchControl;
    let mut points = Vec::new();
    for control in &group.pitch_controls {
        match control {
            PitchControl::Point(p) if all => points.push((p.pos, p.pitch)),
            PitchControl::Curve(c) if all || c.extra.contains_key("rvxMidiBend") => {
                points.extend(c.absolute_points())
            }
            _ => {}
        }
    }
    if points.is_empty() {
        return;
    }
    points.sort_by_key(|p| p.0);
    let mut notes = group.notes.iter().collect::<Vec<_>>();
    notes.sort_by_key(|n| n.onset);
    let mut notes = notes.into_iter().peekable();
    let mut active = Vec::new();
    for (pos, p) in points {
        while notes.peek().is_some_and(|n| n.onset <= pos) {
            active.push(notes.next().unwrap());
        }
        active.retain(|n| pos < n.onset.saturating_add(n.duration));
        if let Some(n) = active.iter().min_by(|a, b| {
            (a.sounding() - p)
                .abs()
                .total_cmp(&(b.sounding() - p).abs())
        }) {
            out.entry(n.id).or_default().push((pos, p));
        }
    }
}
fn rpn(events: &mut Vec<TimedEvent>, ch: u8, param: u8, value: u8) {
    for (cc, v) in [(101, 0), (100, param), (6, value), (101, 127), (100, 127)] {
        events.push(TimedEvent {
            tick: 0,
            order: 0,
            kind: OwnedKind::Controller(ch, cc, v),
        });
    }
}

/// Encodes all note tracks and time/tempo events from `project` into Format 1 SMF bytes.
pub fn encode_project(project: &Project) -> Result<Vec<u8>, String> {
    encode_tuned(project, false)
}
pub fn encode_tuned(project: &Project, mpe: bool) -> Result<Vec<u8>, String> {
    let mut raw_tracks = Vec::new();
    raw_tracks.push(build_tempo_events(project));
    for track in &project.tracks {
        if !track.is_instrumental() {
            raw_tracks.push(build_track_events(
                project,
                track,
                mpe,
                raw_tracks.len() - 1,
            )?);
        }
    }
    let mut smf = Smf::new(Header::new(
        Format::Parallel,
        Timing::Metrical(u15::from(EXPORT_PPQN)),
    ));
    for raw in &mut raw_tracks {
        smf.tracks.push(encode_events(raw));
    }
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes)
        .map_err(|error| format!("Failed to export MIDI: {error}"))?;
    Ok(bytes)
}

/// Exports `project` to a Standard MIDI File at `path`.
pub fn export_project(path: &Path, project: &Project) -> Result<(), String> {
    let bytes = encode_project(project)?;
    crate::storage::atomic_write(path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Note;

    #[test]
    fn roundtrip_tempo_meter_notes_and_lyrics() {
        let mut project = Project::default();
        project.time.tempo[0].bpm = 138.0;
        project.time.meter[0].numerator = 3;
        project.time.meter[0].denominator = 4;
        let track = &mut project.tracks[0];
        track.name = "Lead".into();
        let mut note = Note::new(QUARTER, QUARTER * 2, 62);
        note.lyrics = "ra".into();
        track.main_group.notes.push(note);

        let bytes = encode_project(&project).expect("midi export succeeds");
        let dir = std::env::temp_dir().join(format!("rynthvx-midi-exp-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.mid");
        std::fs::write(&path, &bytes).unwrap();
        let loaded = crate::midi::load(&path).expect("exported midi loads back cleanly");
        let _ = std::fs::remove_dir_all(&dir);

        assert!((loaded.time.tempo[0].bpm - 138.0).abs() < 0.01);
        assert_eq!(loaded.time.meter[0].numerator, 3);
        assert_eq!(loaded.time.meter[0].denominator, 4);
        assert_eq!(loaded.tracks.len(), 2);
        assert!(loaded.tracks[0].notes.is_empty());
        assert_eq!(loaded.tracks[1].name, "Lead");
        assert_eq!(loaded.tracks[1].notes.len(), 1);
        assert_eq!(loaded.tracks[1].notes[0].pitch, 62);
        assert_eq!(loaded.tracks[1].notes[0].lyrics.as_deref(), Some("ra"));
        assert_eq!(loaded.tracks[1].notes[0].onset, QUARTER);
        assert_eq!(loaded.tracks[1].notes[0].duration, QUARTER * 2);
    }
}
