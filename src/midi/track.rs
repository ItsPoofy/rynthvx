mod output;

use super::{Budget, MAX_TEXT, MidiTrack, time::TimeEvents};
use midly::{EventIter, MetaMessage, MidiMessage, TrackEventKind};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Channel {
    port: u8,
    number: u8,
}

struct Note {
    onset: u64,
    end: Option<u64>,
    pitch: u8,
    detune: f64,
    bends: Vec<(u64, f64)>,
    channel: Channel,
    lyrics: Option<String>,
}

#[derive(Default)]
struct Diagnostics {
    unmatched_off: usize,
    dangling: usize,
    zero_duration: usize,
    unmatched_lyrics: usize,
    lossy_text: usize,
    performance: bool,
    smpte_offset: bool,
}

#[derive(Default)]
struct Track {
    name: String,
    instrument: String,
    notes: Vec<Note>,
    active: BTreeMap<(Channel, u8), VecDeque<usize>>,
    programs: BTreeMap<Channel, u8>,
    used_programs: BTreeMap<Channel, BTreeSet<u8>>,
    lyrics: BTreeMap<u64, Vec<String>>,
    diagnostics: Diagnostics,
    tuning: BTreeMap<u8, super::tuning::State>,
    bend_count: usize,
}

pub(super) fn parse(
    index: usize,
    events: EventIter<'_>,
    ppqn: u16,
    tuned: bool,
    budget: &mut Budget,
    time: &mut TimeEvents,
    warnings: &mut Vec<String>,
) -> Result<Vec<MidiTrack>, String> {
    let mut track = Track::default();
    let mut position = 0_u64;
    let mut port = 0;
    let mut ended = false;
    for event in events {
        budget.event()?;
        let event =
            event.map_err(|e| format!("Invalid or incomplete event in MIDI track {}: {e}", index + 1))?;
        if ended {
            return Err(format!("MIDI track {} contains events after its end marker", index + 1));
        }
        position = position
            .checked_add(u64::from(event.delta.as_int()))
            .ok_or("MIDI track time is out of range")?;
        match event.kind {
            TrackEventKind::Midi { channel, message } => {
                if !tuned
                    && matches!(
                        message,
                        MidiMessage::PitchBend { .. } | MidiMessage::Controller { .. }
                    )
                {
                    track.diagnostics.performance = true;
                    continue;
                }
                track.message(
                    Channel {
                        port,
                        number: channel.as_int(),
                    },
                    message,
                    position,
                    budget,
                )?;
            }
            TrackEventKind::Meta(meta) => match meta {
                MetaMessage::EndOfTrack => ended = true,
                MetaMessage::MidiPort(value) => port = value.as_int(),
                MetaMessage::TrackName(value) if track.name.is_empty() => {
                    track.name = track.text(value)?;
                }
                MetaMessage::InstrumentName(value) | MetaMessage::ProgramName(value)
                    if track.instrument.is_empty() =>
                {
                    track.instrument = track.text(value)?;
                }
                MetaMessage::Lyric(value) => {
                    let lyric = track.text(value)?;

                    let lyric = lyric.trim_start_matches(['/', '\\']).trim();
                    if !lyric.is_empty() {
                        track.lyrics.entry(position).or_default().push(lyric.into());
                    }
                }
                MetaMessage::Tempo(value) => time.tempo(position, value.as_int())?,
                MetaMessage::TimeSignature(numerator, denominator, _, _) => {
                    time.meter(position, numerator, denominator)?;
                }
                MetaMessage::SmpteOffset(_) => track.diagnostics.smpte_offset = true,
                // Some exporters omit the metronome/click fields. Meter needs only
                // the numerator and the denominator exponent; tempo is independent.
                MetaMessage::Unknown(0x58, [numerator, denominator] | [numerator, denominator, _]) => {
                    time.meter(position, *numerator, *denominator)?;
                }
                MetaMessage::Unknown(0x2f | 0x51 | 0x58, _) => {
                    return Err(format!(
                        "Invalid end, tempo, or time-signature event in MIDI track {}",
                        index + 1
                    ));
                }
                _ => {}
            },
            TrackEventKind::SysEx(data) => {
                if tuned {
                    track.tuning.entry(port).or_default().sysex(data)?;
                }
            }
            TrackEventKind::Escape(_) => {}
        }
    }
    track.finish(index, position, ended, ppqn, warnings)
}

impl Track {
    fn message(
        &mut self,
        channel: Channel,
        message: MidiMessage,
        position: u64,
        budget: &mut Budget,
    ) -> Result<(), String> {
        let state = self.tuning.entry(channel.port).or_default();
        match message {
            MidiMessage::NoteOn { key, vel } if vel.as_int() != 0 => {
                budget.note()?;
                let pitch = key.as_int();
                self.active
                    .entry((channel, pitch))
                    .or_default()
                    .push_back(self.notes.len());
                self.used_programs
                    .entry(Channel {
                        port: channel.port,
                        number: state.member(channel.number).unwrap_or(channel.number),
                    })
                    .or_default()
                    .insert(self.programs.get(&channel).copied().unwrap_or(0));
                self.notes.push(Note {
                    onset: position,
                    end: None,
                    pitch,
                    detune: state.cents(channel.number, pitch),
                    bends: Vec::new(),
                    channel: Channel {
                        port: channel.port,
                        number: state.member(channel.number).unwrap_or(channel.number),
                    },
                    lyrics: None,
                });
            }
            MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => {
                let key = (channel, key.as_int());
                if let Some(active) = self.active.get_mut(&key)
                    && let Some(note) = active.pop_front()
                {

                    self.notes[note].end = Some(position);
                    if active.is_empty() {
                        self.active.remove(&key);
                    }
                } else {
                    self.diagnostics.unmatched_off += 1;
                }
            }
            MidiMessage::ProgramChange { program } => {
                self.programs.insert(channel, program.as_int());
            }
            MidiMessage::PitchBend { bend } => {
                state.bend(channel.number, bend.as_int());
                for (&(ch, key), active) in self.active.range(
                    (
                        Channel {
                            port: channel.port,
                            number: 0,
                        },
                        0,
                    )
                        ..=(
                            Channel {
                                port: channel.port,
                                number: 15,
                            },
                            127,
                        ),
                ) {
                    if ch != channel && state.member(ch.number) != Some(channel.number) {
                        continue;
                    }
                    for &index in active {
                        self.bend_count += 1;
                        if self.bend_count > super::MAX_EVENTS {
                            return Err("Too many MIDI pitch points".into());
                        }
                        self.notes[index]
                            .bends
                            .push((position, state.cents(ch.number, key)));
                    }
                }
            }
            MidiMessage::Controller { controller, value } => {
                if !state.control(channel.number, controller.as_int(), value.as_int()) {
                    self.diagnostics.performance = true;
                }
            }
            MidiMessage::Aftertouch { .. } | MidiMessage::ChannelAftertouch { .. } => {
                self.diagnostics.performance = true;
            }
        }
        Ok(())
    }

    fn text(&mut self, value: &[u8]) -> Result<String, String> {
        if value.len() > MAX_TEXT {
            return Err(format!("A MIDI name or lyric exceeds {MAX_TEXT} bytes"));
        }
        let text = String::from_utf8_lossy(value);
        if matches!(text, std::borrow::Cow::Owned(_)) {
            self.diagnostics.lossy_text += 1;
        }
        Ok(text.trim_matches(['\0', '\u{feff}']).trim().to_owned())
    }
}
