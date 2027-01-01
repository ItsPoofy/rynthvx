use crate::{model::*, synthesis::plan::note_issues, ui::group_geometry::PitchWindows};
use std::{collections::BTreeMap, ops::Range, sync::OnceLock};

struct Span {
    id: EntityId,
    onset: i64,
    duration: i64,
    muted: bool,
    valid_pitch: bool,
    prefix_end: i64,
    suffix_start: i64,
}

pub(super) struct Layout {
    spans: Vec<Span>,
    pub visible_end: i64,
    pub issues: BTreeMap<EntityId, String>,
    pub pitch_windows: OnceLock<PitchWindows>,
}

impl Layout {
    pub fn new(reference: &GroupRef, notes: &[Note]) -> Self {
        let mut end = i64::MIN;
        let mut spans: Vec<_> = notes
            .iter()
            .map(|note| {
                end = end.max(note.onset.saturating_add(note.duration));
                Span {
                    id: note.id,
                    onset: note.onset,
                    duration: note.duration,
                    muted: note.muted(),
                    valid_pitch: (0..=127).contains(&note.pitch.saturating_add(reference.pitch_offset)),
                    prefix_end: end,
                    suffix_start: note.onset,
                }
            })
            .collect();
        let mut start = i64::MAX;
        for span in spans.iter_mut().rev() {
            start = start.min(span.onset);
            span.suffix_start = start;
        }
        let visible_end = if reference.blick_absolute_end >= 0 {
            reference.blick_absolute_end
        } else {
            notes
                .iter()
                .filter_map(|n| reference.note_range(n).map(|(_, end)| end))
                .max()
                .unwrap_or(reference.blick_absolute_begin)
        };
        let issues = note_issues::timeline(notes.iter().zip(&spans).map(|(note, span)| {
            (
                note.id,
                note.onset,
                note.duration,
                note.pitch.saturating_add(reference.pitch_offset),
                span.muted || reference.note_range(note).is_none(),
            )
        }));
        Self { spans, visible_end, issues, pitch_windows: OnceLock::new() }
    }

    pub fn matches(&self, notes: &[Note], pitch_offset: i32) -> bool {
        self.spans.len() == notes.len()
            && self.spans.iter().zip(notes).all(|(s, n)| {
                s.id == n.id
                    && s.onset == n.onset
                    && s.duration == n.duration
                    && s.muted == n.muted()
                    && s.valid_pitch == (0..=127).contains(&n.pitch.saturating_add(pitch_offset))
            })
    }

    pub fn range(&self, from: i64, until: i64) -> Range<usize> {
        // Prefix ends and suffix starts remain ordered even while overlapping notes trade places.
        let first = self.spans.partition_point(|s| s.prefix_end < from);
        let end = self.spans.partition_point(|s| s.suffix_start <= until);
        first..end.max(first)
    }
}
