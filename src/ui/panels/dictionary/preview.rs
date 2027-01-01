use super::{App, Job, Ui, advanced_dictionary, message, poll, start, t};
use crate::synthesis::{
    advanced_dictionary::ReadingPreview,
    plan::{OwnerId, OwnerInput},
    score::dictionary_spelling,
};
use crate::ui::theme::{BORDER, MUTED};
use eframe::egui::{self, ComboBox, RichText};
#[path = "guidance.rs"]
mod guidance;
use std::sync::Arc;

#[derive(Clone, PartialEq)]
struct Query {
    resources: u64,
    model: String,
    word: String,
    voice: Option<String>,
    reading: Option<String>,
    singing: bool,
}

#[derive(Clone, Default)]
pub(super) struct State {
    key: Option<Query>,
    job: Option<Job<ReadingPreview>>,
    result: Option<Result<Arc<ReadingPreview>, String>>,
    checked: Option<(Arc<OwnerInput>, u64, bool)>,
}

impl State {
    pub(super) fn show(
        &mut self,
        app: &App,
        ui: &mut Ui,
        id: &str,
        editable: bool,
    ) -> Option<(u64, String, Option<String>, Option<bool>)> {
        if app.editor.selected.len() > 1 || (app.editor.group_focus && !app.editor.selected_groups.is_empty()) {
            ui.weak(t("Select one note to inspect its pronunciation."));
            return None;
        }
        let group = app.editor.group()?;
        let Some(note) = group.notes.iter().find(|n| app.editor.selected.contains(&n.id)) else {
            ui.weak(t("Select a note to inspect its pronunciation."));
            return None;
        };
        let track = app.editor.current_track();
        let reference = app.editor.active_ref().unwrap_or(&track.main_ref);
        if app.editor.project.note_advanced_language(track, reference, note) != Some(id) {
            ui.weak(t("Select a note using this language."));
            return None;
        }
        let voice = app
            .synthesis
            .resolve_voice(track, reference)
            .ok()
            .flatten()
            .map(|v| format!("{}@{}", v.database_id, v.revision));
        let word = dictionary_spelling(&note.lyrics);
        let dict = super::dictionary(app, track, reference, id);
        let (note_reading, note_singing) = crate::model::advanced_note_options(&note.attributes, id, word);
        let inherited = dict.and_then(|d| d.readings.get(word)).map(String::as_str);
        let chosen = note_reading.or(inherited).map(str::to_owned);
        let inherited_singing =
            app.preferences.auto_pronunciation_adjustments || dict.is_some_and(|d| d.apply_suggested_singing);
        let apply_suggested_singing = note_singing.unwrap_or(inherited_singing);
        let key = Query {
            resources: app.synthesis.library.dictionary_revision,
            model: id.into(),
            word: word.into(),
            voice,
            reading: chosen.clone(),
            singing: apply_suggested_singing,
        };
        if self.key.as_ref() != Some(&key) {
            self.key = Some(key.clone());
            self.checked = None;
            self.result = None;
            self.job = match start(ui.ctx(), move || {
                let model = advanced_dictionary::registered(&key.model)?;
                Ok(model.preview_reading(&key.word, key.reading.as_deref(), key.voice.as_deref(), key.singing))
            }) {
                Ok(job) => Some(job),
                Err(err) => {
                    self.result = Some(Err(err));
                    None
                }
            };
        }
        if let Some(result) = self.job.as_ref().and_then(poll) {
            self.result = Some(result.map(Arc::new));
            self.job = None;
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(&note.lyrics);
            ui.weak("·");
            ui.weak(t("Pronunciation preview"));
        });
        let mut selected = note_reading.map(str::to_owned);
        if let Some(Ok(preview)) = &self.result
            && (preview.choices.len() > 1 || chosen.is_some())
        {
            ui.add_enabled_ui(editable, |ui| {
                ComboBox::from_id_salt("dictionary-word-reading")
                    .width(ui.available_width())
                    .wrap()
                    .selected_text(if let Some(selected) = &chosen {
                        preview
                            .choices
                            .iter()
                            .find(|(id, _)| id == selected)
                            .map_or(t("Choose a pronunciation…"), |(_, label)| label.as_str())
                            .to_owned()
                    } else {
                        preview.choices.first().map_or_else(
                            || t("Choose a pronunciation…").to_owned(),
                            |(_, label)| format!("{} · {label}", t("默认")),
                        )
                    })
                    .show_ui(ui, |ui| {
                        if note_reading.is_some() {
                            ui.selectable_value(&mut selected, None, t("Clear pronunciation choice"));
                        }
                        for (id, label) in &preview.choices {
                            ui.selectable_value(&mut selected, Some(id.clone()), label.as_str());
                        }
                    });
            });
        }
        match &self.result {
            Some(Ok(preview)) => match &preview.guidance {
                Ok(syllables) => {
                    for syllable in syllables {
                        guidance::show(ui, syllable);
                    }
                }
                Err(reason) => {
                    ui.weak(message(reason));
                }
            },
            Some(Err(reason)) => {
                ui.weak(message(reason));
            }
            None => {
                ui.spinner();
            }
        }
        for snapshot in app.synthesis.phonemes(OwnerId::new(reference.id)) {
            if snapshot.input.voice.auto_pronunciation_adjustments
                != app.preferences.auto_pronunciation_adjustments
            {
                continue;
            }
            if !snapshot.input.notes.iter().any(|n| n.id == note.id) {
                continue;
            }
            let revision = app.editor.revision;
            if self
                .checked
                .as_ref()
                .is_none_or(|(old, rev, _)| *rev != revision || !Arc::ptr_eq(old, &snapshot.input))
            {
                self.checked = Some((
                    snapshot.input.clone(),
                    revision,
                    snapshot.input.matches_project(&app.editor.project, track, reference, group),
                ));
            }
            if self.checked.as_ref().is_none_or(|(_, _, valid)| !valid) {
                continue;
            }
            let mut phones = snapshot.phones.for_note(note.id).peekable();
            if phones.peek().is_none() {
                continue;
            }
            ui.weak(t("Rendered phones"));
            let chip_width = ui.available_width();
            let mut applied = [false; 3];
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4., 4.);
                for phone in phones {
                    let ms = (phone.end_seconds - phone.start_seconds) * 1000.;
                    applied[0] |= phone.dictionary_timing;
                    applied[1] |= phone.dictionary_pitch;
                    applied[2] |= phone.dictionary_fallback;
                    let mut job = egui::text::LayoutJob::default();
                    job.wrap = egui::text::TextWrapping::truncate_at_width((chip_width - 12.).max(1.));
                    job.append(
                        crate::ui::phoneme_text::label(&phone.token),
                        0.,
                        egui::TextFormat::simple(egui::TextStyle::Body.resolve(ui.style()), ui.visuals().text_color()),
                    );
                    job.append(
                        &format!("{ms:.0} ms"),
                        4.,
                        egui::TextFormat::simple(egui::TextStyle::Small.resolve(ui.style()), MUTED()),
                    );
                    let text = ui.painter().layout_job(job);
                    let (rect, response) = ui.allocate_exact_size(text.size() + egui::vec2(12., 6.), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 3, BORDER());
                    ui.painter().galley(rect.min + egui::vec2(6., 3.), text, ui.visuals().text_color());
                    response.on_hover_ui(|ui| {
                        ui.label(crate::model::Language::parse(&phone.language).map_or(phone.language.as_str(), |language| language.label()));
                        if phone.dictionary_selected {
                            ui.weak("RNNI");
                        }
                        if phone.dictionary_fallback {
                            ui.weak(t("Voice pronunciation"));
                        }
                        if phone.dictionary_timing {
                            ui.weak(t("Timing applied"));
                        }
                        if phone.dictionary_pitch {
                            ui.weak(t("Pitch applied"));
                        }
                    });
                }
            });
            let status = ["Timing applied", "Pitch applied", "Voice pronunciation"]
                .into_iter()
                .zip(applied)
                .filter_map(|(label, active)| active.then(|| t(label)))
                .collect::<Vec<_>>();
            if !status.is_empty() {
                ui.small(status.join(" · "));
            }
            break;
        }
        (editable && selected.as_deref() != note_reading)
            .then(|| (note.id, word.into(), selected, note_singing))
    }
}
