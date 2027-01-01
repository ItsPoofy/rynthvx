use crate::synthesis::rendered::PhonemeSnapshot;
use crate::{
    model::{Language, Note, PhonemeCatalog},
    synthesis::{
        plan::{NoteInput, OwnerInput},
        rendered::{PhonemeTrack, RenderedPhone},
    },
};
use eframe::egui::{self, Ui};
use std::{
    borrow::Cow,
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::Arc,
};

pub(super) struct Preview {
    phones: Arc<[RenderedPhone]>,
    activity: Vec<bool>,
    _table: Option<Arc<PhonemeCatalog>>,
    _source: Arc<[RenderedPhone]>,
    _input: Arc<OwnerInput>,
    pairs: HashMap<u64, (usize, usize)>,
    ordered: bool,
}

impl Preview {
    pub fn visible(&self, start: f64, end: f64) -> impl Iterator<Item = (&RenderedPhone, bool)> {
        let range = if self.ordered {
            let first = self.phones.partition_point(|p| p.end_seconds <= start);
            let last = self.phones.partition_point(|p| p.start_seconds < end);
            first..last.max(first)
        } else {
            0..self.phones.len()
        };
        self.phones[range.clone()].iter().zip(self.activity[range].iter().copied())
    }

    pub fn indices(&self, note_id: u64) -> Option<(usize, usize)> {
        self.pairs.get(&note_id).copied()
    }
}

#[derive(Clone, Copy)]
struct Source<'a> {
    revision: (u64, u64, Option<u64>),
    notes: &'a [Note],
    snapshot: &'a PhonemeSnapshot,
    table: Option<&'a Arc<PhonemeCatalog>>,
}

impl Hash for Source<'_> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.revision.hash(h);
        self.table.map(Arc::as_ptr).hash(h);
        self.notes.as_ptr().hash(h);
        self.notes.len().hash(h);
        Arc::as_ptr(&self.snapshot.input).hash(h);
        self.snapshot.phones.0.as_ptr().hash(h);
    }
}

#[derive(Default)]
struct Build;
impl egui::cache::ComputerMut<Source<'_>, Arc<Preview>> for Build {
    fn compute(&mut self, source: Source<'_>) -> Arc<Preview> {
        let original = source.snapshot;
        let notes = source.notes.iter().map(|n| (n.id, n)).collect();
        let originals = original.input.notes.iter().map(|n| (n.id, n)).collect();
        let phones = match phones(&notes, &originals, &original.input, &original.phones) {
            Cow::Borrowed(_) => original.phones.0.clone(),
            Cow::Owned(v) => v.into(),
        };
        let indices: HashMap<_, _> = source.notes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let pairs = original
            .input
            .notes
            .iter()
            .enumerate()
            .filter_map(|(j, n)| Some((n.id, (*indices.get(&n.id)?, j))))
            .collect();
        let ordered = phones
            .windows(2)
            .all(|p| p[0].start_seconds <= p[1].start_seconds && p[0].end_seconds <= p[1].end_seconds);
        let activity = {
            let mut tokens = HashMap::new();
            phones
                .iter()
                .map(|phone| {
                    let Some(table) = source.table else {
                        return phone.has_activity;
                    };
                    let declared = *tokens
                        .entry((phone.language.as_str(), phone.token.as_str()))
                        .or_insert_with(|| {
                            let language = Language::parse(&phone.language)?;
                            let row = if let Some(symbol) = phone.token.strip_prefix("xsampa:") {
                                table.xsampa(language, symbol)
                            } else {
                                table
                                    .system(language, &phone.token)
                                    .or_else(|| table.xsampa(language, &phone.token))
                            };
                            match row?.category.as_str() {
                                "stop" | "fricative" => Some(true),
                                "liquid" | "nasal" | "vowel" => Some(false),
                                _ => None,
                            }
                        });
                    declared.unwrap_or(phone.has_activity)
                })
                .collect()
        };
        Arc::new(Preview {
            phones,
            activity,
            _table: source.table.cloned(),
            _source: original.phones.0.clone(),
            _input: original.input.clone(),
            pairs,
            ordered,
        })
    }
}

pub(super) fn prepare(
    app: &crate::app::App,
    ui: &Ui,
    notes: &[Note],
    snapshot: &PhonemeSnapshot,
    table: Option<&Arc<PhonemeCatalog>>,
) -> Arc<Preview> {
    let editing = app.editor.is_editing().then(|| ui.ctx().cumulative_frame_nr());
    let source =
        Source { revision: (app.editor.instance, app.editor.revision, editing), notes, snapshot, table };
    ui.memory_mut(|m| m.caches.cache::<egui::cache::FrameCache<Arc<Preview>, Build>>().get(source).clone())
}

fn phones<'a>(
    notes: &HashMap<u64, &Note>,
    originals: &HashMap<u64, &NoteInput>,
    input: &OwnerInput,
    track: &'a PhonemeTrack,
) -> Cow<'a, [RenderedPhone]> {
    let changed = originals.iter().any(|(id, old)| {
        notes.get(id).is_some_and(|now| now.attributes.get("phonemes") != old.attributes.get("phonemes"))
    });
    if !changed
        || originals.iter().any(|(id, old)| {
            !notes.get(id).is_some_and(|now| {
                now.onset == old.onset.0
                    && now.duration == old.duration
                    && now.lyrics == old.lyrics
                    && now.phonemes == old.phonemes
            })
        })
    {
        return Cow::Borrowed(&track.0);
    }
    let mut phones = track.0.to_vec();
    for phone in &mut phones {
        phone.start_seconds = phone.predicted_start_seconds;
        phone.end_seconds = phone.predicted_end_seconds;
    }
    let model_origin = phones.first().map_or(0.0, |p| p.start_seconds);
    let strength_offset = input
        .voice
        .instance_options
        .get("voice")
        .and_then(|v| v.get("consonantStrength"))
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0) as f32;
    for index in 0..phones.len() {
        let Some(source) = phones[index].source else {
            continue;
        };
        let Some(current) = notes.get(&source.note_id) else {
            continue;
        };
        let Some(original) = originals.get(&source.note_id) else {
            continue;
        };
        if current.onset != original.onset.0
            || current.duration != original.duration
            || current.lyrics != original.lyrics
            || current.phonemes != original.phonemes
        {
            continue;
        }
        let now = current.attributes.get("phonemes");
        let row = now.and_then(|v| v.as_array()).and_then(|a| a.get(source.phone_index));
        let read = |key: &str| row.and_then(|v| v.get(key)).and_then(serde_json::Value::as_f64);
        phones[index].strength = read("strength").unwrap_or(if row.is_some() { 1.0 } else { 0.0 }) as f32;
        phones[index].boundary_position =
            read("position").unwrap_or(phones[index].predicted_position).clamp(0.0, 1.0);
        if let Some(predicted) = phones[index].predicted_activity {
            let specified = read("activity");
            phones[index].boundary_strength = if specified.is_none() && strength_offset == 0.0 {
                predicted
            } else {
                f64::from(
                    ((specified.unwrap_or(predicted) + f64::from(strength_offset)) as f32).clamp(0.0, 1.0),
                )
            };
        }
        if index > 0
            && let Some(offset) = read("leftOffset")
        {
            let origin = input
                .tempo
                .seconds_at(crate::synthesis::plan::GlobalBlick(current.onset + input.content_offset.0));
            let frame =
                ((origin + offset - model_origin) / 0.005 + f64::from_bits(0x3fdf_ffff_ffff_ffff)).trunc();
            let onset = model_origin + frame * 0.005;
            phones[index].start_seconds = onset.max(phones[index - 1].start_seconds + 0.005);
            phones[index - 1].end_seconds = phones[index].start_seconds;
            for right in index + 1..phones.len() {
                phones[right].start_seconds =
                    phones[right].start_seconds.max(phones[right - 1].start_seconds + 0.005);
                phones[right - 1].end_seconds = phones[right].start_seconds;
            }
            let last = phones.len() - 1;
            phones[last].end_seconds = phones[last].end_seconds.max(phones[last].start_seconds + 0.005);
        }
    }
    Cow::Owned(phones)
}
