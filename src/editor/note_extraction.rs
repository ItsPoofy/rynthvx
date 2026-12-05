use super::Editor;
use crate::model::{Group, Note, Parameter, QUARTER, Track};
use rynthvx::audio_analysis::ExtractedScore;
use std::collections::BTreeSet;

impl Editor {
    pub fn insert_extracted_notes(&mut self, score: &ExtractedScore) {
        if self.is_editing() {
            return;
        }
        self.begin(crate::i18n::t("Extract Notes from Audio"));
        let mut track = Track::new(self.project.tracks.len());
        track.name = crate::i18n::t("Extracted From Audio").into();
        track.disp_color = self.project.next_track_color();
        let language = score.detected_language.to_project_language();
        if let Some(database) = track.main_ref.database.as_object_mut() {
            database.insert("language".into(), language.id().into());
            database.insert("phoneset".into(), language.phone_set().into());
        }
        let mut group = Group::new(&track.name);
        for item in &score.notes {
            let onset = self.project.time.position_at(item.onset_seconds).max(0);
            let end = self
                .project
                .time
                .position_at(item.onset_seconds + item.duration_seconds);
            let mut note = Note::new(onset, (end - onset).max(QUARTER / 16), item.midi_pitch);
            if item.detune_cents != 0 {
                note.attributes
                    .insert("detune".into(), item.detune_cents.into());
            }
            note.lyrics.clone_from(&item.lyric);
            group.notes.push(note);
        }
        if !score.pitch_curve_cents.is_empty() {
            let automation = group.automation_mut(&Parameter::Pitch);
            for &(seconds, cents) in &score.pitch_curve_cents {
                let position = self.project.time.position_at(seconds).max(0);
                if automation
                    .points
                    .last()
                    .is_none_or(|(last, _)| position > *last)
                {
                    automation.points.push((position, cents));
                }
            }
        }
        let begin = group.notes.iter().map(|note| note.onset).min().unwrap_or(0);
        let end = group
            .notes
            .iter()
            .map(|note| note.onset.saturating_add(note.duration))
            .max()
            .unwrap_or(begin.saturating_add(1));
        let mut reference = track.main_ref.clone();
        reference.renew_identity();
        reference.group_id = group.uuid.clone();
        reference.blick_absolute_begin = begin;
        reference.blick_absolute_end = end;
        // Extracted notes and pitch controls already use absolute project positions.
        reference.blick_offset = 0;
        self.track = track.id;
        self.reference = Some(reference.id);
        self.selected.clear();
        self.selected_groups = BTreeSet::from([(track.id, reference.id)]);
        self.selected_tracks = BTreeSet::from([track.id]);
        self.track_anchor = track.id;
        self.track_focus = false;
        self.group_focus = false;
        track.groups.push(reference);
        self.project.library.push(group);
        self.project.tracks.push(track);
        self.finish();
    }
}
