use super::App;
use crate::model::{EntityId, NoteMode};

impl App {
    pub(crate) fn microtonality_enabled(&self) -> bool {
        self.preferences.editor.microtonality && self.synthesis.library.settings.experiments.enabled
    }

    pub(crate) fn create_editor_note(
        &mut self,
        at: i64,
        duration: i64,
        pitch: f64,
    ) -> Option<(EntityId, f64)> {
        let id = self.editor.add_note(at, duration, pitch.round() as i32)?;
        let mut sounding = pitch.clamp(0., 127.);
        if let Some(scale) = self.editor.tuning().cloned() {
            let offset = f64::from(self.editor.active_ref()?.pitch_offset);
            let degree = scale.nearest(pitch - offset);
            sounding = scale.pitch(degree) + offset;
            if !(0.0..=127.).contains(&sounding) || !(0.0..=127.).contains(&scale.pitch(degree)) {
                self.editor.cancel();
                return None;
            }
            let note = self
                .editor
                .group_mut()?
                .notes
                .iter_mut()
                .find(|n| n.id == id)?;
            note.tune(Some(&scale), degree, 0.);
        }
        if !self.editor.current_track().is_instrument() {
            let defaults = &self.preferences.editor;
            let mode = self.editor.default_note_mode().unwrap_or(if defaults.default_rap {
                NoteMode::Rap
            } else {
                NoteMode::Singing
            });
            let manual_supported = self.supports_manual_pitch();
            let flat = manual_supported && self.editor.group().is_some_and(|group| group.default_openutau());
            let note = self
                .editor
                .group_mut()?
                .notes
                .iter_mut()
                .find(|note| note.id == id)?;
            note.lyrics.clone_from(&defaults.default_lyrics);
            note.musical_type = mode.id().into();
            if !manual_supported {
                note.extra.remove("instantMode");
            }
            if flat {
                crate::model::manual_pitch::ManualPitch::initialize(note);
            }
        }
        Some((id, sounding))
    }
}
