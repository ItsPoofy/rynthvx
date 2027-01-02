use super::Editor;
use crate::model::{
    Sv1NoteMode,
    manual_pitch::{KEY, ManualPitch},
};

impl Editor {
    pub(crate) fn openutau_selection(&self) -> Option<bool> {
        let notes = self.performance_notes();
        let first = ManualPitch::enabled(&notes.first()?.extra);
        notes
            .iter()
            .all(|note| ManualPitch::enabled(&note.extra) == first)
            .then_some(first)
    }

    pub(crate) fn set_openutau(&mut self, enabled: bool) {
        if self.is_editing() || self.group().is_none() {
            return;
        }
        let defaults = self.selected.is_empty();
        let selected: std::collections::BTreeSet<_> = self
            .performance_notes()
            .iter()
            .filter(|note| Sv1NoteMode::from_note(note) == Sv1NoteMode::Manual)
            .map(|note| note.id)
            .collect();
        self.begin("Change OpenUtau Pitch Editing");
        if let Some(group) = self.group_mut() {
            if defaults {
                group
                    .extra
                    .insert("rvxOpenUtauDefault".into(), enabled.into());
            } else {
                for note in &mut group.notes {
                    if !selected.contains(&note.id)
                        || Sv1NoteMode::from_note(note) != Sv1NoteMode::Manual
                    {
                        continue;
                    }
                    if enabled {
                        ManualPitch::initialize(note);
                    }
                    if let Some(data) = note
                        .extra
                        .get_mut(KEY)
                        .and_then(|value| value.as_object_mut())
                    {
                        data.insert("enabled".into(), enabled.into());
                    }
                }
            }
        }
        self.finish();
    }

    pub(crate) fn edit_openutau(
        &mut self,
        update: impl Fn(&mut ManualPitch),
    ) -> Result<(), String> {
        if self.is_editing() {
            return Ok(());
        }
        let mut changes = Vec::new();
        for note in self.performance_notes() {
            if Sv1NoteMode::from_note(note) == Sv1NoteMode::Manual
                && ManualPitch::enabled(&note.extra)
            {
                let mut data = ManualPitch::read(&note.extra)?;
                update(&mut data);
                let value = serde_json::to_value(&data).map_err(|error| error.to_string())?;
                let mut extra = crate::model::Extra::default();
                extra.insert(KEY.into(), value.clone());
                ManualPitch::read(&extra)?;
                changes.push((note.id, value));
            }
        }
        if changes.is_empty() {
            return Ok(());
        }
        self.begin("Edit OpenUtau pitch");
        if let Some(group) = self.group_mut() {
            for (id, value) in changes {
                if let Some(note) = group.notes.iter_mut().find(|note| note.id == id) {
                    note.extra.insert(KEY.into(), value);
                }
            }
        }
        self.finish();
        Ok(())
    }
}
