use super::Editor;
use crate::model::{EntityId, Note};

impl Editor {
    fn note_split(&self, id: EntityId, at: i64) -> Option<(usize, i64, i64)> {
        if self.is_editing() || self.track_focus || self.group_focus || !self.selected.contains(&id) {
            return None;
        }
        let reference = self.active_ref()?;
        if !reference.contains(at) {
            return None;
        }
        let index = self.group()?.notes.iter().position(|n| n.id == id)?;
        let note = &self.group()?.notes[index];
        let cut = at.checked_sub(reference.blick_offset)?;
        let end = note.onset.checked_add(note.duration)?;
        (note.onset < cut && cut < end).then_some((index, cut, end))
    }

    pub fn can_split_note_at(&self, id: EntityId, at: i64) -> bool {
        self.note_split(id, at).is_some()
    }

    pub fn split_note_at(&mut self, id: EntityId, at: i64) {
        let Some((index, cut, end)) = self.note_split(id, at) else { return };
        let instrument = self.current_track().is_instrument();
        let mut next = self.new_track_note(cut, end - cut, self.notes()[index].pitch);
        self.begin("Split Note");
        let notes = &mut self.group_mut().unwrap().notes;
        let first = &mut notes[index];
        next.musical_type.clone_from(&first.musical_type);
        if instrument {
            super::note_links::disconnect(first);
            if let Some(fixed) = first.attributes.get("articulationsFixed") {
                next.attributes.insert("articulationsFixed".into(), fixed.clone());
            }
        } else {
            next.lyrics = "-".into();
        }
        if first.muted() {
            next.attributes.insert("muted".into(), true.into());
        }
        first.duration = cut - first.onset;
        let right = next.id;
        notes.insert(index + 1, next);
        self.selected = [id, right].into_iter().collect();
        self.finish();
    }

    fn join_rows(&self) -> Option<Vec<&Note>> {
        if self.is_editing() || self.group_focus || self.track_focus || self.selected.len() < 2 {
            return None;
        }
        let reference = self.active_ref()?;
        let mut notes: Vec<_> =
            self.group()?.notes.iter().filter(|note| self.selected.contains(&note.id)).collect();
        if notes.len() != self.selected.len() {
            return None;
        }
        notes.sort_unstable_by_key(|note| note.onset);
        let first = *notes.first()?;
        let mut end = first.onset;
        for note in &notes {
            let start = note.onset.checked_add(reference.blick_offset)?;
            let release = start.checked_add(note.duration)?;
            if note.duration <= 0
                || note.onset != end
                || start < reference.blick_absolute_begin
                || release > reference.visible_end()
            {
                return None;
            }
            end = note.onset.checked_add(note.duration)?;
        }
        Some(notes)
    }

    pub fn can_join_notes(&self) -> bool {
        self.join_rows().is_some()
    }

    pub fn join_notes(&mut self) {
        if let Some(first) =
            self.notes().iter().filter(|n| self.selected.contains(&n.id)).min_by_key(|n| n.onset)
        {
            self.join_notes_on(first.id);
        }
    }

    pub fn join_notes_on(&mut self, target: EntityId) {
        let Some(notes) = self.join_rows() else { return };
        let Some(&original) = notes.iter().find(|n| n.id == target) else { return };
        let onset = notes[0].onset;
        let last = notes.last().unwrap();
        let Some(duration) = (last.onset + last.duration).checked_sub(onset) else { return };
        let mut merged = original.clone();
        if !self.current_track().is_instrument() {
            let lyrics: String =
                notes.iter().filter(|n| n.lyrics != "-").map(|n| n.lyrics.as_str()).collect();
            merged.lyrics = if lyrics.is_empty() { "-".into() } else { lyrics };
        }
        merged.onset = onset;
        merged.duration = duration;
        let mut selection = std::mem::replace(&mut self.selected, [target].into_iter().collect());
        selection.remove(&target);
        self.begin("Join Notes");
        self.history.clear_redo_notes();
        let notes = &mut self.group_mut().unwrap().notes;
        *notes.iter_mut().find(|n| n.id == target).unwrap() = merged;
        super::note_links::delete(notes, &selection);
        self.finish();
    }
}
