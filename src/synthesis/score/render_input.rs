use crate::{
    model::{TakeSet, pitch::PitchControl},
    synthesis::{plan::OwnerInput, voice::VoiceFamily},
};

/// Select the controls this renderer can consume on an already-cloned input.
/// The project and the planner's original input keep all edits for later voice switches.
pub(super) fn for_voice(input: &mut OwnerInput, family: VoiceFamily) {
    super::voice_options::for_render(&mut input.voice, family);
    for note in &mut input.notes {
        if !crate::model::manual_pitch::ManualPitch::enabled(&note.extensions)
            || !family.supports_sv1_manual_pitch()
            || note.musical_type == "rap"
            || note.extensions.get("instantMode").and_then(|v| v.as_bool()) != Some(false)
        {
            note.extensions.remove(crate::model::manual_pitch::KEY);
        }
    }
    if family == VoiceFamily::Sv2 {
        return;
    }

    // The older renderers use freehand curves rather than R3 pitch anchors.
    input
        .pitch_controls
        .retain(|control| !matches!(control, PitchControl::Point(_)));
    for note in &mut input.notes {
        if family == VoiceFamily::Sv1 {
            note.attributes.remove("expValueX");
            note.attributes.remove("expValueY");
        }
        for key in [
            "cTimeDispersion",
            "cPhraseTailDispersion",
            "cPitchDispersion",
        ] {
            note.attributes.remove(key);
        }

        let Some(value) = note.extensions.get_mut("takes") else {
            continue;
        };
        // Malformed retakes still reach the normal validator and report their error.
        let Ok(mut takes) = TakeSet::from_value(value) else {
            continue;
        };
        if takes.takes.iter().any(|take| take.seed_duration != 0) {
            for take in &mut takes.takes {
                take.seed_duration = 0;
            }
            *value = takes.to_value();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        Note, Project, QUARTER, Sv1NoteMode,
        manual_pitch::{KEY, ManualPitch},
    };

    #[test]
    fn openutau_curves_stay_on_the_manual_note() {
        let mut project = Project::default();
        let track = &mut project.tracks[0];
        let mut note = Note::new(0, QUARTER, 60);
        Sv1NoteMode::Manual.apply(&mut note);
        let original = note.attributes.clone();
        ManualPitch::initialize(&mut note);
        assert_eq!(original, note.attributes);
        track.main_group.notes.push(note);
        let mut planner = crate::synthesis::plan::Planner::default();
        planner.experiments.settings.openutau_editing = true;
        let plan = planner.update(&project, 1, |_| None);
        let mut input = (*plan.requests.values().next().unwrap().input).clone();
        let saved = input.notes[0].extensions[KEY].clone();
        for (family, enabled, instant, rap, active) in [
            (VoiceFamily::Sv1, false, false, false, false),
            (VoiceFamily::Sv1, true, true, false, false),
            (VoiceFamily::Sv1, true, false, true, false),
            (VoiceFamily::Sv2, true, false, false, false),
            (VoiceFamily::Sv2Compatible, true, false, false, false),
            (VoiceFamily::Sv1, true, false, false, true),
        ] {
            let mut render = input.clone();
            render.notes[0].extensions.get_mut(KEY).unwrap()["enabled"] = enabled.into();
            render.notes[0]
                .extensions
                .insert("instantMode".into(), instant.into());
            if rap {
                render.notes[0].musical_type = "rap".into();
            }
            for_voice(&mut render, family);
            assert_eq!(
                render.notes[0].extensions.get(KEY),
                active.then_some(&saved)
            );
            assert_eq!(input.notes[0].extensions[KEY], saved);
        }
    }
}
