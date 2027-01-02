use super::Editor;
use crate::model::EntityId;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Span {
    id: EntityId,
    start: i64,
    end: i64,
    selected: bool,
}

impl Editor {
    fn visible_spans(&self) -> Vec<Span> {
        let Some(reference) = self.active_ref() else { return Vec::new() };
        let mut spans = self
            .notes()
            .iter()
            .filter_map(|note| {
                let (start, end) = reference.note_range(note)?;
                Some(Span { id: note.id, start, end, selected: self.selected.contains(&note.id) })
            })
            .collect::<Vec<_>>();
        spans.sort_by_key(|s| (s.start, s.end, s.id));
        spans
    }

    fn retime(&mut self, name: &str, spans: &[Span]) {
        if self.is_editing() || spans.is_empty() {
            return;
        }
        let Some(reference) = self.active_ref() else { return };
        let offset = reference.blick_offset;
        let updates: BTreeMap<_, _> = spans
            .iter()
            .filter(|s| s.selected)
            .map(|s| (s.id, (s.start - offset, s.end - s.start)))
            .collect();
        self.begin(name);
        if let Some(group) = self.group_mut() {
            for note in &mut group.notes {
                if let Some(&(onset, duration)) = updates.get(&note.id) {
                    note.onset = onset;
                    note.duration = duration;
                }
            }
            group.notes.sort_by_key(|n| n.onset);
        }
        self.finish();
    }

    pub fn align_notes(&mut self, step: i64, prevent_overlap: bool) {
        let Some(reference) = self.active_ref() else { return };
        if step < 1 || self.selected.is_empty() {
            return;
        }
        let snap = |v: i64| v.saturating_add(step / 2).div_euclid(step).saturating_mul(step);
        let spans = self.visible_spans();
        let mut changes = Vec::new();
        for (i, span) in spans.iter().copied().enumerate().filter(|(_, s)| s.selected) {
            let mut start = snap(span.start).max(reference.blick_absolute_begin);
            let mut end = snap(span.end).min(reference.visible_end());
            if prevent_overlap {
                if let Some(prev) = i.checked_sub(1).map(|j| spans[j])
                    && !prev.selected
                    && prev.end <= span.start
                {
                    start = start.max(prev.end);
                }
                if let Some(next) = spans.get(i + 1)
                    && !next.selected
                    && next.start >= span.end
                {
                    end = end.min(next.start);
                }
            }
            if start < end && (span.start != start || span.end != end) {
                changes.push(Span { start, end, ..span });
            }
        }
        self.retime("Align to Grid", &changes);
    }

    fn short_gaps(&self, threshold: i64) -> Vec<Span> {
        self.visible_spans()
            .windows(2)
            .filter_map(|notes| {
                let (note, next) = (notes[0], notes[1]);
                let gap = next.start.saturating_sub(note.end);
                (note.selected && next.selected && (1..=threshold).contains(&gap))
                    .then_some(Span { end: next.start, ..note })
            })
            .collect()
    }

    pub fn gap_count(&self, threshold: i64) -> usize {
        self.short_gaps(threshold).len()
    }

    pub fn close_gaps(&mut self, threshold: i64) {
        let changes = self.short_gaps(threshold);
        self.retime("Remove Short Gaps", &changes);
    }
}
