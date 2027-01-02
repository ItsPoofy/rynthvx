use super::Editor;
use crate::model::Sv1NoteMode;
use std::collections::BTreeSet;

impl Editor {
    pub fn sv1_mode_pitch_ranges(&self, mode: Sv1NoteMode) -> Vec<(i64, i64)> {
        let Some(reference) = self.active_ref() else {
            return Vec::new();
        };
        super::super::clipboard::regions::selected(
            self.notes()
                .iter()
                .filter(|note| reference.note_range(note).is_some())
                .map(|note| {
                    let previous = Sv1NoteMode::from_note(note);
                    let changes_manual = previous != mode
                        && (previous == Sv1NoteMode::Manual || mode == Sv1NoteMode::Manual)
                        && !note.extra.contains_key(crate::model::manual_pitch::KEY)
                        && !(mode == Sv1NoteMode::Manual && self.group().is_some_and(|g| g.default_openutau()));
                    (
                        note.clone(),
                        self.selected.contains(&note.id) && !note.muted() && changes_manual,
                    )
                })
                .collect(),
        )
    }

    pub fn sv1_note_mode(&self) -> Option<Sv1NoteMode> {
        let notes = self.performance_notes();
        let first = Sv1NoteMode::from_note(notes.first()?);
        notes
            .iter()
            .all(|note| Sv1NoteMode::from_note(note) == first)
            .then_some(first)
    }

    pub fn set_sv1_note_mode(&mut self, mode: Sv1NoteMode, openutau: bool) -> bool {
        if self.is_editing() {
            return false;
        }
        let Some(group) = self
            .active_ref()
            .map(|reference| reference.group_id.clone())
        else {
            return false;
        };
        let notes: BTreeSet<_> = self
            .performance_notes()
            .iter()
            .filter(|note| Sv1NoteMode::from_note(note) != mode)
            .map(|note| note.id)
            .collect();
        if notes.is_empty() {
            return false;
        }
        let openutau = openutau && self.group().is_some_and(|g| g.default_openutau());
        self.begin("Change Note Mode");
        if let Some(group) = self.project.group_mut(&group) {
            for note in &mut group.notes {
                if notes.contains(&note.id) {
                    mode.apply(note);
                    if openutau && mode == Sv1NoteMode::Manual {
                        crate::model::manual_pitch::ManualPitch::initialize(note);
                    }
                }
            }
        }
        self.finish();
        true
    }

    pub fn set_default_sv1_note_mode(&mut self, mode: Sv1NoteMode) -> bool {
        if self.is_editing()
            || self.current_track().is_instrumental()
            || self.current_track().is_instrument()
            || self.group().is_none()
            || self.group().and_then(|group| group.default_sv1_note_mode()) == Some(mode)
        {
            return false;
        }
        self.begin("Change Default Note Mode");
        self.group_mut().unwrap().set_default_sv1_note_mode(mode);
        self.finish();
        true
    }
}

impl Editor {
    /// Resolve the same note, generated-note and inherited defaults as synthesis.
    /// The inner None denotes a mixed selection.
    pub fn sv1_note_control(
        &self,
        control: crate::synthesis::sv1_defaults::Sv1Default,
        openutau: bool,
    ) -> Result<Option<(Option<f64>, f64)>, String> {
        let inherited = if control.key == crate::synthesis::sv1_defaults::JITTER.key {
            control.initial
        } else {
            self.sv1_voice_default(control)?.1
        };
        let mut values = Vec::new();
        for note in self.performance_notes() {
            if control.key != crate::synthesis::sv1_defaults::JITTER.key
                && Sv1NoteMode::from_note(note) != Sv1NoteMode::Manual
            {
                continue;
            }
            if control.key == crate::synthesis::sv1_defaults::JITTER.key {
                values.push(crate::synthesis::sv1_defaults::note_jitter(
                    &note.attributes,
                    &note.extra,
                    openutau && Sv1NoteMode::from_note(note) == Sv1NoteMode::Manual,
                )?);
                continue;
            }
            // Manual mode reads explicit attributes and voice defaults;
            // cached automatic attributes belong to Sing mode.
            let value = note
                .attributes
                .get(control.key)
                .filter(|value| !value.is_null());
            let value = match value {
                Some(value) => value
                    .as_f64()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| format!("Invalid {}", control.label))?,
                None => inherited,
            };
            values.push(value);
        }
        let Some(&first) = values.first() else {
            return Ok(None);
        };
        Ok(Some((
            values.iter().all(|value| *value == first).then_some(first),
            inherited,
        )))
    }

    pub fn set_sv1_note_control(
        &mut self,
        control: crate::synthesis::sv1_defaults::Sv1Default,
        value: Option<f64>,
    ) -> bool {
        if self.is_editing()
            || value.is_some_and(|value| {
                let display = if control.key == "pF0Vbr" {
                    value / std::f64::consts::PI
                } else {
                    value
                };
                !control.contains(display)
            })
        {
            return false;
        }
        let Some(group) = self
            .active_ref()
            .map(|reference| reference.group_id.clone())
        else {
            return false;
        };
        let notes: BTreeSet<_> = self
            .performance_notes()
            .iter()
            .filter(|note| {
                control.key == crate::synthesis::sv1_defaults::JITTER.key
                    || Sv1NoteMode::from_note(note) == Sv1NoteMode::Manual
            })
            .map(|note| note.id)
            .collect();
        if notes.is_empty() {
            return false;
        }
        self.begin(&format!("Adjust Note {}", control.label));
        if let Some(group) = self.project.group_mut(&group) {
            for note in &mut group.notes {
                if notes.contains(&note.id) {
                    // Null explicitly resets inheritance and masks any generated value.
                    note.attributes.insert(
                        control.key.into(),
                        value.map_or(serde_json::Value::Null, Into::into),
                    );
                }
            }
        }
        self.finish();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Note, Parameter, Project, QUARTER, manual_pitch::KEY};

    #[test]
    fn openutau_round_trip_keeps_manual_edits_and_shared_pitch_separate() {
        let mut project = Project::default();
        let group = &mut project.tracks[0].main_group;
        let note = Note::new(0, QUARTER, 60);
        let id = note.id;
        group.notes.push(note);
        group.automation_mut(&Parameter::Pitch).insert(0, 23.0);
        let automation = group.parameters.clone();
        let mut editor = Editor::new(project);
        editor.selected.insert(id);
        assert!(editor.set_sv1_note_mode(Sv1NoteMode::Manual, true));
        editor.group_mut().unwrap().notes[0]
            .extra
            .get_mut(KEY)
            .unwrap()["bend"]["points"][0]["cents"] = 37.0.into();
        let saved = editor.notes()[0].extra[KEY].clone();
        for mode in [Sv1NoteMode::Singing, Sv1NoteMode::Rap, Sv1NoteMode::Manual] {
            assert!(editor.set_sv1_note_mode(mode, true));
            assert_eq!(editor.sv1_note_mode(), Some(mode));
            assert_eq!(editor.notes()[0].extra[KEY], saved);
            assert_eq!(editor.group().unwrap().parameters, automation);
            assert!(editor.group().unwrap().pitch_controls.is_empty());
        }
    }
}
