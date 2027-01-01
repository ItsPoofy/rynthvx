use crate::{app::App, model::Note};
use eframe::egui::*;

mod tuning_field;

pub(super) fn direction(app: &mut App, ui: &mut Ui) {
    use crate::synthesis::instruments::direction::ITEMS;
    let reference = app.editor.active_ref().unwrap_or(&app.editor.current_track().main_ref);
    let id = reference.id;
    let mut selected = reference
        .extra
        .get("voice")
        .and_then(|v| v.get("performanceDirection"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_owned();
    let before = selected.clone();
    ComboBox::from_id_salt("instrument-direction")
        .icon(crate::ui::panels::controls::chevron)
        .width(ui.available_width())
        .selected_text(crate::i18n::t(
            ITEMS.iter().find(|v| v.0 == selected).map_or(selected.as_str(), |v| v.1),
        ))
        .show_ui(ui, |ui| {
            for (key, label) in ITEMS {
                ui.selectable_value(&mut selected, key.to_owned(), crate::i18n::t(label));
            }
        });
    if selected != before && !app.editor.is_editing() {
        app.editor.begin("Performance Direction");
        let track = app.editor.project.tracks.iter_mut().find(|t| t.id == app.editor.track).unwrap();
        if let Some(reference) =
            std::iter::once(&mut track.main_ref).chain(&mut track.groups).find(|r| r.id == id)
        {
            let voice = reference.extra.entry("voice".into()).or_insert_with(|| serde_json::json!({}));
            if let Some(voice) = voice.as_object_mut() {
                if selected.is_empty() {
                    voice.remove("performanceDirection");
                } else {
                    voice.insert("performanceDirection".into(), serde_json::json!(selected));
                }
            }
        }
        app.editor.finish();
    }
}

pub(super) fn tuning(app: &mut App, ui: &mut Ui) {
    use crate::synthesis::parameters::ParameterSpec;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 10.;
        ui.columns(2, |columns| {
            for (column, spec) in columns.iter_mut().zip([
                ParameterSpec {
                    key: "transposeCents",
                    label: "Pitch Shift",
                    limit: 50.,
                    step: 1.,
                    unit: "cents",
                },
                ParameterSpec {
                    key: "transposeSemitones",
                    label: "Key Shift",
                    limit: 12.,
                    step: 1.,
                    unit: "smt.",
                },
            ]) {
                let label = column
                    .label(RichText::new(crate::i18n::t(spec.label)).color(crate::ui::theme::MUTED()));
                if let Ok((reference, original)) = app.editor.voice_parameter(spec) {
                    let id = column.make_persistent_id((
                        "instrument-tuning",
                        app.editor.instance,
                        reference,
                        spec.key,
                    ));
                    let next = column
                        .add_enabled_ui(!app.editor.is_editing(), |ui| {
                            tuning_field::show(ui, id, label.id, spec, original, app.editor.revision)
                        })
                        .inner;
                    if let Some(value) = next
                        && let Err(error) = app.editor.set_voice_parameter(reference, spec, value)
                    {
                        app.error = Some(error);
                    }
                }
            }
        });
    });
}

pub(super) fn edit_notes(app: &mut App, label: &str, mut change: impl FnMut(&mut Note)) {
    if app.editor.is_editing() || app.editor.selected.is_empty() {
        return;
    }
    app.editor.begin(label);
    let selected = app.editor.selected.clone();
    if let Some(group) = app.editor.group_mut() {
        for note in &mut group.notes {
            if selected.contains(&note.id) {
                change(note);
            }
        }
    }
    app.editor.finish();
}

#[derive(Clone, Copy)]
struct VibratoField {
    label: &'static str,
    key: &'static str,
    min: f64,
    max: f64,
    step: f64,
    default: f64,
    first: Option<f64>,
    mixed: bool,
}

impl VibratoField {
    fn new(label: &'static str, key: &'static str, min: f64, max: f64, step: f64, default: f64) -> Self {
        Self { label, key, min, max, step, default, first: None, mixed: false }
    }

    fn snap(&self, unit: f64) -> f64 {
        let subdivisions = self.step.recip();
        ((unit * subdivisions).round() / subdivisions).clamp(self.min, self.max)
    }

    fn observe(&mut self, note: &Note, predicted: Option<f32>) {
        let default = predicted.map_or(self.default, f64::from);
        let raw = note.attributes.get(self.key).and_then(serde_json::Value::as_f64).unwrap_or(default);
        let unit = if self.key == "pF0Vbr" { raw / std::f64::consts::PI } else { raw };
        let value = self.snap(unit);
        if let Some(first) = self.first {
            self.mixed |= first as f32 != value as f32;
        } else {
            self.first = Some(value);
        }
    }
}

pub(super) fn vibrato(app: &mut App, ui: &mut Ui) {
    let explicit = super::current(app).is_some_and(|entry| entry.explicit_vibrato);
    let reference = app.editor.reference.unwrap_or(app.editor.current_track().main_ref.id);
    let allow_trill = app.synthesis.library.settings.instruments.trill_vibrato;
    let mut fields = [
        VibratoField::new("Depth", "dF0VbrMod", 0., 2., 0.01, 1.),
        if explicit {
            VibratoField::new("Frequency", "fF0Vbr", 4., 8., 0.05, 5.)
        } else {
            VibratoField::new("Frequency", "fF0VbrMod", -1., 1., 0.01, 0.)
        },
        VibratoField::new("Phase", "pF0Vbr", -1., 1., 0.1, 0.),
    ];
    let mut first_interval = None;
    let mut intervals_differ = false;
    for note in app.editor.notes().iter().filter(|n| app.editor.selected.contains(&n.id)) {
        if !allow_trill && !intervals_differ {
            let interval =
                super::articulation::trill_interval(&super::smart::articulations(app, reference, note));
            if fields[0].first.is_some() {
                intervals_differ = first_interval != interval;
            } else {
                first_interval = interval;
            }
        }
        fields[0].observe(note, None);
        if explicit {
            let prediction = super::smart::prepared(app, reference, note.id);
            fields[1].observe(note, prediction.and_then(|p| p.vibrato_hz));
            fields[2].observe(note, prediction.and_then(|p| p.vibrato_phase));
        } else {
            fields[1].observe(note, None);
        }
    }
    let enabled = fields[0].first.is_some() && (first_interval.is_none() || intervals_differ);
    let selection = Id::new(&app.editor.selected);
    let color = crate::ui::track_color::TrackColors::new(app.editor.current_track()).accent;
    ui.add_enabled_ui(enabled && !app.editor.is_editing(), |ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        for field in &fields[..if explicit { 3 } else { 2 }] {
            let label = crate::i18n::t(field.label);
            let phase = field.key == "pF0Vbr";
            if phase {
                ui.add_space(5.);
            }
            if !enabled {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 51.), Sense::hover());
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Slider, false, label));
                ui.painter().text(
                    rect.min + vec2(0., 1.),
                    Align2::LEFT_TOP,
                    label,
                    FontId::proportional(12.),
                    crate::ui::theme::MUTED(),
                );
                ui.painter().hline(
                    rect.x_range(),
                    rect.top() + 32.,
                    Stroke::new(2., crate::ui::theme::BUTTON()),
                );
                continue;
            }
            let id = ui.make_persistent_id((
                "instrument-vibrato",
                app.editor.instance,
                reference,
                selection,
                field.key,
            ));
            let slider = crate::ui::slider::Slider::new(
                id,
                label,
                field.first.unwrap_or(field.default),
                field.min,
                field.max,
                field.default,
            )
            .edit_revision(app.editor.revision)
            .step(field.step)
            .fixed_step_keys()
            .format(&|v| format!("{v:.2}"))
            .mixed(field.mixed)
            .suffix(if field.key == "fF0Vbr" { " Hz" } else { "" })
            .appearance(crate::ui::slider::Appearance::Vibrato(color));
            let slider = if phase { slider.origin(0.) } else { slider };
            if let Some(change) = slider.show(ui).change {
                let value = field.snap(change.value);
                let raw = if phase { value * std::f64::consts::PI } else { value };
                edit_notes(app, crate::i18n::t("Vibrato"), |note| {
                    if field.key == "fF0VbrMod" && change.reset {
                        note.attributes.remove(field.key);
                    } else {
                        note.attributes.insert(field.key.into(), serde_json::json!(raw as f32));
                    }
                });
            }
        }
    });
}
