mod blend;
mod performance;
mod retake_buttons;
mod retakes;
use super::controls::*;
use crate::ui::language_picker::{self, Choice};
use crate::{
    app::App,
    model::{Language, Note, database_language},
};
use eframe::egui::*;
pub(crate) use performance::end_frame as end_performance_frame;

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    let revision = app.editor.revision;
    let mut selection = app.editor.performance_selection();
    section(ui, crate::i18n::t("模式"), |ui| {
        performance::mode(app, ui, selection.as_ref().ok().and_then(Option::as_ref))
    });
    if app.editor.revision != revision {
        selection = app.editor.performance_selection();
    }
    let selected = selection.as_ref().ok().and_then(Option::as_ref);
    performance::selection_controls(app, ui);
    if performance::spread::available(app) {
        section(ui, crate::i18n::t("合唱扩散"), |ui| performance::spread::show(app, ui, selected));
    }
    section_body(ui, crate::i18n::t("演绎"), None, 14, |ui| {
        performance::expression(app, ui, selected);
        if let Err(error) = &selection {
            ui.weak(crate::i18n::message(error));
        }
    });
    if !crate::ui::phoneme_candidates::standard_voice(app) {
        section(ui, crate::i18n::t("AI 重录"), |ui| retakes::show(app, ui));
    }
    if blend::available(app) {
        section(ui, crate::i18n::t("局部歌声混合"), |ui| blend::show(app, ui));
    }
    let has_notes = !app.editor.selected.is_empty();
    section(ui, crate::i18n::t("语言"), |ui| {
        ui.add_enabled_ui(has_notes, |ui| {
            language(app, ui);
            phonemes(app, ui);
        });
    });
}

fn language(app: &mut App, ui: &mut Ui) {
    let config = app.voice_inventory().and_then(|voice| voice.configuration.as_ref());
    let languages: Vec<_> = config
        .map(|config| config.supported_languages.iter().filter_map(|s| Language::parse(s)).collect())
        .unwrap_or_default();
    let native = config.and_then(|c| Language::parse(&c.default_language));
    let inherited = native.and_then(|native| {
        let track = &app.editor.current_track().main_ref;
        let language = database_language(&track.database, native).ok()?;
        database_language(&app.editor.active_ref().unwrap_or(track).database, language).ok()
    });
    let family = config.map(|config| config.family);
    let track = app.editor.current_track();
    let inherited_model =
        crate::model::reference_advanced_language(track, app.editor.active_ref().unwrap_or(&track.main_ref))
            .map(str::to_owned);
    let override_value = |note: &Note| {
        Choice::read(
            note.attributes.get("languageOverride").and_then(serde_json::Value::as_str),
            note.attributes.get("advancedDictionary").and_then(serde_json::Value::as_str),
        )
    };
    let mut values =
        app.editor.notes().iter().filter(|n| app.editor.selected.contains(&n.id)).map(override_value);
    let original = values.next().unwrap_or_default();
    let mixed = values.any(|value| value != original);
    let mut selected = original.clone();
    let effective = inherited_model
        .clone()
        .map(Choice::Model)
        .or_else(|| inherited.map(|lang| Choice::Native(lang.id().to_owned())));
    let clicked = language_picker::show(
        ui,
        app,
        language_picker::Scope::Notes { inherited: effective },
        &mut selected,
        mixed,
        family,
        &languages,
    );
    if clicked && (mixed || selected != original) {
        app.commit_lyric();
        match &selected {
            Choice::Model(id) => app.editor.set_note_advanced_language(id),
            Choice::Native(id) => app.editor.set_note_language(Language::parse(id)),
            Choice::Inherit => app.editor.set_note_language(None),
        }
    }
}

fn phonemes(app: &mut App, ui: &mut Ui) {
    let notes = app.editor.notes().iter().filter(|n| app.editor.selected.contains(&n.id));
    let first = notes.clone().next();
    let track = app.editor.current_track();
    let reference = app.editor.active_ref().unwrap_or(&track.main_ref);
    let mixed_source =
        notes.clone().any(|n| app.editor.project.note_advanced_language(track, reference, n).is_some());
    let enabled = !mixed_source && crate::ui::phoneme_candidates::xsampa_enabled(app, ui.ctx());
    let uses_xsampa =
        |note: &Note| note.attributes.get("phoneset").and_then(serde_json::Value::as_str) == Some("xsampa");
    let xsampa = first.is_some_and(uses_xsampa);
    let mixed_alphabet = notes.clone().any(|note| uses_xsampa(note) != xsampa);
    let even = |note: &Note| {
        note.attributes.get("evenSyllableDuration").and_then(serde_json::Value::as_bool).unwrap_or(true)
    };
    let mut value = first.is_none_or(even);
    let even_mixed = notes.clone().any(|note| even(note) != value);

    let mut use_xsampa = xsampa;
    if ui
        .add_enabled(
            enabled,
            Checkbox::new(&mut use_xsampa, crate::i18n::t("Use X-SAMPA phonemes"))
                .indeterminate(mixed_alphabet),
        )
        .changed()
    {
        if let (Some(language), Ok(catalog)) = (
            crate::ui::phoneme_candidates::inherited_language(app),
            crate::ui::phoneme_candidates::catalog(app, ui.ctx()),
        ) {
            app.commit_lyric();
            if let Err(error) = app.editor.set_note_phoneme_alphabet(use_xsampa, &catalog, language) {
                app.error = Some(error);
            }
        }
    }
    if ui
        .add(Checkbox::new(&mut value, crate::i18n::t("按音符时值均匀分配音节")).indeterminate(even_mixed))
        .changed()
    {
        app.commit_lyric();
        app.editor.set_even_syllables(value);
    }
}
