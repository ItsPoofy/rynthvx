use super::interaction;
use crate::{
    app::App,
    editor::{PerformanceParameter, PerformanceSelection},
    i18n::t,
    model::{Language, NotePerformance},
    synthesis::{plan::OwnerId, rendered::RenderVisuals},
    ui::slider::{Appearance, Slider},
};
use eframe::egui::*;
use std::sync::{Arc, Weak};

#[derive(Clone)]
struct Prediction {
    input: (u64, u64, u64, u64),
    source: Weak<RenderVisuals>,
    value: (f32, f32),
}

fn prediction(app: &App, ui: &Ui) -> Option<(f32, f32)> {
    let editor = &app.editor;
    if editor.selected.len() != 1 {
        return None;
    }
    let id = *editor.selected.first()?;
    let reference = editor.active_ref()?;
    let input = (editor.instance, editor.revision, reference.id, id);
    let cache = ui.id().with("rap-prediction");
    let saved = ui.data(|d| d.get_temp::<Prediction>(cache)).filter(|p| p.input == input);
    let note = editor.notes().iter().find(|note| note.id == id)?;
    let (start, end) = reference.note_range(note)?;
    for piece in app.synthesis.visuals(OwnerId::new(reference.id)).flat_map(|v| v.pieces()) {
        if piece.range.end <= start || end <= piece.range.start {
            continue;
        }
        let data = &piece.snapshot.data;
        if let Some(p) = &saved
            && p.source.as_ptr() == Arc::as_ptr(data)
        {
            return Some(p.value);
        }
        if let Some(control) = data.pitch.rap_controls.iter().find(|r| r.note_id == id)
            && piece.snapshot.input.matches_project(
                &editor.project,
                editor.current_track(),
                reference,
                editor.group()?,
            )
        {
            let value = (control.intonation, control.tone);
            ui.data_mut(|d| {
                d.insert_temp(cache, Prediction { input, source: Arc::downgrade(data), value })
            });
            return Some(value);
        }
    }
    None
}

pub(super) fn show(app: &mut App, ui: &mut Ui, selection: &PerformanceSelection, enabled: bool) {
    let predicted = if selection.r_intonation == Some(None) || selection.r_tone == Some(None) {
        prediction(app, ui)
    } else {
        None
    };
    ui.add_enabled_ui(enabled, |ui| {
        if selected_mandarin(app) {
            ui.weak(t("说唱声调"));
            let accent = selected_accent(app, selection);
            let active = match accent.as_deref() {
                Some("") => Some(t("自动")),
                other => other,
            };
            let accent_button = ComboBox::from_id_salt("note-rap-accent")
                .width(ui.available_width())
                .icon(crate::ui::panels::controls::chevron)
                .selected_text(active.unwrap_or(t("多个值")))
                .show_ui(ui, |ui| {
                    for value in 1_u8..=5 {
                        let label = value.to_string();
                        if crate::ui::choice_row(ui, &label, active == Some(label.as_str())).clicked() {
                            if active != Some(label.as_str()) {
                                app.commit_lyric();
                                app.editor.set_rap_accent(Some(value));
                            }
                            ui.close();
                        }
                    }
                })
                .response;
            Popup::context_menu(&accent_button).id(accent_button.id.with("auto-accent")).show(|ui| {
                if ui.button(t("自动")).clicked() {
                    app.editor.set_rap_accent(None);
                    ui.close();
                }
            });
            ui.add_space(4.);
        }
        ui.spacing_mut().item_spacing.y = 0.;
        for (parameter, label, current, auto, min, max) in [
            (
                PerformanceParameter::RapIntonation,
                t("语调"),
                selection.r_intonation,
                predicted.map(|v| v.0),
                -0.5,
                0.5,
            ),
            (
                PerformanceParameter::RapTone,
                t("音调"),
                selection.r_tone,
                predicted.map(|v| v.1),
                NotePerformance::RAP_TONE_MIN,
                NotePerformance::RAP_TONE_MAX,
            ),
        ] {
            let explicit = current.flatten();
            let source = f64::from(explicit.or(auto).unwrap_or(0.));
            let appearance = if explicit.is_some() { Appearance::Voice } else { Appearance::Predicted };
            let step = if parameter == PerformanceParameter::RapTone { 0.05 } else { 0.01 };
            let id = ui.id().with((label, app.editor.instance, app.editor.reference, &app.editor.selected));
            let out = Slider::new(id, label, source, min.into(), max.into(), 0.)
                .edit_revision(app.editor.revision)
                .live()
                .bipolar()
                .step(step)
                .appearance(appearance)
                .format(&|v| {
                    if current.is_none() && v == source {
                        t("多个值").to_owned()
                    } else if explicit.is_none() && auto.is_none() && v == source {
                        t("自动").to_owned()
                    } else {
                        format!("{v:.3}")
                    }
                })
                .show(ui);
            let mut reset = false;
            out.response.context_menu(|ui| {
                if ui.button(t("自动")).clicked() {
                    reset = true;
                    ui.close();
                }
            });
            let mut response = out.response;
            let value = if reset {
                response.mark_changed();
                None
            } else {
                Some(out.change.map_or(source, |c| c.value) as f32)
            };
            interaction::apply(app, ui.ctx(), &response, parameter, |editor| {
                if parameter == PerformanceParameter::RapTone {
                    editor.update_performance_rap_tone(value);
                } else {
                    editor.update_performance_rap_intonation(value);
                }
            });
        }
    });
}

fn selected_accent(app: &App, selection: &PerformanceSelection) -> Option<String> {
    if let Some(value) = &selection.accent
        && !value.is_empty()
    {
        return Some(value.clone());
    }
    let Some(voice) = app.voice_inventory() else { return selection.accent.clone() };
    let reference = app.editor.active_ref()?;
    let track = app.editor.current_track();
    let project = &app.editor.project;
    let dictionary = project
        .dictionary_for(track, reference)
        .filter(|d| d.language == Language::Mandarin && d.target_model().is_none());
    let mut tones = app
        .editor
        .notes()
        .iter()
        .filter(|n| app.editor.selected.contains(&n.id) && reference.note_range(n).is_some())
        .map(|n| {
            if let Some(tone) = NotePerformance::read_accent(&n.extra).ok().flatten() {
                return Some(tone);
            }
            if project.note_advanced_language(track, reference, n).is_some() {
                return None;
            }
            let word = n.lyrics.trim();
            let reading = dictionary.and_then(|d| d.readings.get(word)).map_or(word, String::as_str);
            voice.mandarin_tone(reading)
        });
    let first = tones.next()?;
    tones.all(|v| v == first).then(|| first.map_or_else(String::new, |v| v.to_string()))
}

fn selected_mandarin(app: &App) -> bool {
    let Some(reference) = app.editor.active_ref() else {
        return false;
    };
    let Ok(inherited) = inherited_language(app) else {
        return false;
    };
    let mut notes = app
        .editor
        .notes()
        .iter()
        .filter(|note| app.editor.selected.contains(&note.id) && reference.note_range(note).is_some())
        .peekable();
    notes.peek().is_some()
        && notes.all(|note| {
            let language = match note.attributes.get("languageOverride") {
                None => inherited,
                Some(serde_json::Value::String(value)) if value.is_empty() => inherited,
                Some(serde_json::Value::String(value)) => Language::parse(value),
                Some(_) => None,
            };
            language == Some(Language::Mandarin)
        })
}

fn inherited_language(app: &App) -> Result<Option<Language>, ()> {
    let mut language = app
        .voice_inventory()
        .and_then(|voice| voice.configuration.as_ref())
        .and_then(|configuration| Language::parse(&configuration.default_language));
    let track = &app.editor.current_track().main_ref;
    for database in [&track.database, &app.editor.active_ref().unwrap_or(track).database] {
        if !database.is_object() {
            return Err(());
        }
        for field in ["language", "languageOverride"] {
            if let Some(value) = database.get(field) {
                let value = value.as_str().ok_or(())?;
                if !value.is_empty() {
                    language = Some(Language::parse(value).ok_or(())?);
                }
            }
        }
    }
    Ok(language)
}
