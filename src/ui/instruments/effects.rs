mod graphs;
pub(crate) mod room;
mod spectrum;
use crate::{
    app::App,
    synthesis::effects::Configuration,
    ui::{
        knob::{self, Scale},
        theme::*,
    },
};
use eframe::egui::*;
use serde_json::{Value, json};

fn number(v: &Value, key: &str, default: f64) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(default)
}
fn editable(source: &Value, defaults: &Value) -> Result<Value, String> {
    let object = source.as_object().ok_or("Effect settings must be an object")?;
    let mut result = source.clone();
    for (key, default) in defaults.as_object().unwrap() {
        let Some(value) = object.get(key) else {
            result[key] = default.clone();
            continue;
        };
        let fields = value.as_object().ok_or_else(|| format!("Invalid effect settings: {key}"))?;
        for (name, default) in default.as_object().unwrap() {
            if !fields.contains_key(name) {
                result[key][name] = default.clone();
            }
        }
    }
    let eq = &result["postRoomEq"];
    if !eq["lowShelf"].is_object()
        || !eq["filters"].as_array().is_some_and(|v| v.len() == 3 && v.iter().all(Value::is_object))
    {
        return Err("Equalizer requires three filters and a low shelf".into());
    }
    Ok(result)
}
fn scale(min: f64, max: f64, default: f64, step: f64, logarithmic: bool, suffix: &'static str) -> Scale {
    Scale { min, max, default, step, logarithmic, suffix }
}
fn knobs(
    ui: &mut Ui,
    instrument: bool,
    value: &mut Value,
    items: &[(&str, &str, Scale)],
    disabled: Option<&str>,
) {
    let gaps = ui.spacing().item_spacing.x * items.len().saturating_sub(1) as f32;
    let mut width = ((ui.available_width() - gaps) / items.len().max(1) as f32).max(1.);
    if !instrument && items.len() == 2 {
        width = width.min(84. - ui.spacing().item_spacing.x);
    }
    let inset = (ui.available_width() - width * items.len() as f32 - gaps).max(0.) * 0.5;
    ui.horizontal(|ui| {
        if inset > 0. {
            ui.add_space(inset);
        }
        for (key, label, scale) in items {
            let units = match *key {
                "attack" | "preDelay" => 1000.,
                "dryWetRatio" => 100.,
                _ => 1.,
            };
            let scale = Scale {
                min: scale.min * units,
                max: scale.max * units,
                default: scale.default * units,
                step: scale.step * units,
                suffix: match *key {
                    "attack" | "preDelay" => " ms",
                    "dryWetRatio" => "%",
                    _ => scale.suffix,
                },
                ..*scale
            };
            let source = number(value, key, scale.default / units) * units;
            let id = ui.make_persistent_id(*key);
            ui.add_enabled_ui(disabled != Some(*key), |ui| {
                if let Some(v) = knob::show(
                    ui,
                    id,
                    width,
                    super::native_label(label),
                    source,
                    scale,
                    if instrument { accent(ui) } else { TEXT() },
                ) {
                    value[*key] = json!((v / units) as f32);
                }
            });
        }
    });
}
fn section(
    ui: &mut Ui,
    instrument: bool,
    key: &str,
    label: &str,
    value: &mut Value,
    content: impl FnOnce(&mut Ui, &mut Value),
) {
    let id = ui.make_persistent_id(("effect-section", key));
    let mut enabled = value.get("enabled").and_then(Value::as_bool).unwrap_or(false);
    let mut expanded = eframe::egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        id,
        enabled || key == "reverb" || (!instrument && matches!(key, "room" | "compressor")),
    );
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::hover());
    ui.painter().hline(row.x_range(), row.top(), Stroke::new(0.6, EDGE()));
    let power = Rect::from_center_size(
        row.right_center() - vec2(if instrument { 28. } else { 31. }, 0.),
        vec2(32., 30.),
    );
    let title = Rect::from_min_max(row.min, pos2(power.left(), row.bottom()));
    let fold = ui.interact(title, id.with("fold"), Sense::click());
    let translated = crate::i18n::t(label);
    let uppercase;
    let label = if !instrument {
        uppercase = translated.to_uppercase();
        uppercase.as_str()
    } else {
        translated
    };
    if fold.clicked() {
        expanded.toggle(ui);
    }
    fold.widget_info(|| {
        WidgetInfo::selected(WidgetType::CollapsingHeader, ui.is_enabled(), expanded.is_open(), label)
    });
    let (closed, open) = if instrument {
        (crate::ui::icons::Icon::InstrumentTakeNext, crate::ui::icons::Icon::InstrumentTakeDown)
    } else {
        (crate::ui::icons::Icon::ChevronRight, crate::ui::icons::Icon::ChevronDown)
    };
    let chevron = if expanded.is_open() { open } else { closed };
    chevron.paint(
        ui,
        Rect::from_center_size(title.left_center() + vec2(19., 0.), Vec2::splat(11.)),
        if fold.hovered() || fold.has_focus() { TEXT() } else { MUTED() },
    );
    ui.painter().with_clip_rect(title.intersect(ui.clip_rect())).text(
        title.left_center() + vec2(34., 0.),
        Align2::LEFT_CENTER,
        label,
        if instrument { section_title_font() } else { FontId::proportional(13.) },
        TEXT(),
    );
    let switch = ui.interact(power, id.with("enable"), Sense::click());
    if switch.clicked() {
        enabled = !enabled;
        value["enabled"] = json!(enabled);
    }
    switch.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), enabled, label));
    let rail = Rect::from_center_size(power.center(), vec2(24., 8.));
    ui.painter().rect_filled(
        rail,
        4,
        if enabled { if instrument { accent(ui) } else { MUTED() } } else { BACKGROUND() },
    );
    let thumb = power.center() + vec2(if enabled { 6. } else { -6. }, 0.);
    let ink = if enabled { if instrument { accent(ui) } else { BUTTON() } } else { BUTTON_ACTIVE() };
    ui.painter().circle(
        thumb,
        if instrument { 6.5 } else { 9. },
        if switch.hovered() || switch.has_focus() { ink.lerp_to_gamma(TEXT(), 0.23) } else { ink },
        Stroke::new(0.65, EDGE()),
    );
    if !instrument {
        ui.painter().circle_filled(thumb, 3., if enabled { TEXT() } else { MUTED().gamma_multiply(0.62) });
    }
    expanded.show_body_unindented(ui, |ui| {
        Frame::new()
            .inner_margin(Margin {
                left: if instrument { 16 } else { 10 },
                right: if instrument { 16 } else { 10 },
                top: 8,
                bottom: 12,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 10.;
                ui.add_enabled_ui(enabled, |ui| content(ui, value));
            });
    });
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let instrument = app.editor.current_track().is_instrument();
    let mut defaults = Configuration::defaults();
    if !instrument {
        defaults["room"] =
            json!({"enabled":false,"positionX":0.0,"positionY":0.0,"size":15.0,"reflectionGain":0.0});
    }
    let source = app.editor.current_track().mixer.get("fxParams").unwrap_or(&defaults);
    let mut value = match editable(source, &defaults) {
        Ok(v) => v,
        Err(error) => {
            ui.colored_label(ui.visuals().error_fg_color, error);
            return;
        }
    };
    let mut initial = value.clone();
    let was_linked = room::linked(&app.editor.project);
    let mut linked = was_linked;
    ui.push_id(("track-effects", app.editor.track), |ui| {
        Frame::new().inner_margin(Margin { left: 16, right: 16, top: 9, bottom: 12 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.;
            ui.label(crate::i18n::t("Preset"));
            if crate::ui::presets::show(app, ui, crate::ui::presets::Kind::Effects) {
                value = app
                    .editor
                    .current_track()
                    .mixer
                    .get("fxParams")
                    .cloned()
                    .unwrap_or_else(|| defaults.clone());
                initial = value.clone();
            }
        });
        if !instrument {
            let color = room::color(app);
            section(ui, instrument, "room", "Room Sound", &mut value["room"], |ui, v| {
                room::show(ui, app, v, &mut linked, color, app.preferences.graph_coordinate_entry)
            });
        }
        section(ui, instrument, "eq", "Equalizer", &mut value["postRoomEq"], |ui, v| {
            let selected =
                graphs::equalizer(ui, v, app.preferences.graph_coordinate_entry, app, instrument);
            let p = if selected == 0 { &mut v["lowShelf"] } else { &mut v["filters"][selected - 1] };
            knobs(
                ui,
                instrument,
                p,
                &[
                    (
                        "freq",
                        "Freq.",
                        scale(
                            24.,
                            19000.,
                            if selected == 0 { 25. } else { [117.7, 692.8, 4077.7][selected - 1] },
                            0.1,
                            true,
                            " Hz",
                        ),
                    ),
                    ("gain", "Effects_Gain", scale(-24., 24., 0., 0.1, false, " dB")),
                    ("q", "Q", scale(0.1, 18., 0.71, 0.01, true, "")),
                ],
                (selected == 0).then_some("q"),
            );
        });
        section(ui, instrument, "compressor", "Compressor", &mut value["compressor"], |ui, v| {
            let time = app
                .editor
                .transport
                .playing
                .then(|| app.editor.project.time.seconds_at(app.editor.transport.position));
            let params = crate::synthesis::effects::compressor::Parameters {
                threshold: number(v, "threshold", -10.) as f32,
                attack: number(v, "attack", 0.) as f32,
                ratio: number(v, "ratio", 4.) as f32,
            };
            if let Some(db) = graphs::compressor(ui, params.threshold, time, instrument, |ui, t| {
                spectrum::dynamics(ui, app, t, params)
            }) {
                v["threshold"] = json!(db);
            }
            knobs(
                ui,
                instrument,
                v,
                &[
                    ("threshold", "Thresh.", scale(-70., 12., -10., 0.1, false, " dB")),
                    ("attack", "Attack", scale(0., 0.5, 0., 0.001, false, " s")),
                    ("ratio", "Ratio", scale(1., 40., 4., 0.1, true, ":1")),
                ],
                None,
            );
        });
        section(ui, instrument, "reverb", "Reverb", &mut value["reverb"], |ui, v| {
            let original = v.get("type").and_then(Value::as_str).unwrap_or("clean").to_owned();
            let mut selected = original.clone();
            ui.spacing_mut().interact_size.y = 30.;
            ComboBox::from_id_salt("type")
                .popup_style(crate::ui::presets::popup_style())
                .icon(crate::ui::panels::controls::chevron)
                .width(ui.available_width())
                .selected_text(super::native_label(match selected.as_str() {
                    "hall" => "Reverb_Hall",
                    "room" => "Reverb_Room",
                    _ => "Reverb_Clean",
                }))
                .show_ui(ui, |ui| {
                    for (key, label) in
                        [("clean", "Reverb_Clean"), ("hall", "Reverb_Hall"), ("room", "Reverb_Room")]
                    {
                        ui.selectable_value(&mut selected, key.to_owned(), super::native_label(label));
                    }
                });
            if selected != original {
                v["type"] = json!(selected);
                v["decay"] = json!(if selected == "hall" { 2.5 } else { 1.0 });
                v["preDelay"] = json!(if selected == "room" { 0.08_f32 } else { 0.05_f32 });
            }
            knobs(
                ui,
                instrument,
                v,
                &[
                    ("preDelay", "Pre-Delay", scale(0., 0.2, 0.05, 0.001, false, " s")),
                    ("decay", "Decay", scale(0.1, 10., 1., 0.01, true, " s")),
                    ("dryWetRatio", "Dry/Wet", scale(0., 1., 0.5, 0.01, false, "")),
                ],
                None,
            );
        });
    });
    if (value != initial || was_linked != linked) && !app.editor.is_editing() {
        app.editor.begin(crate::i18n::t("Effects"));
        room::apply_link(
            &mut app.editor.project,
            app.editor.track,
            &initial["room"],
            &value["room"],
            was_linked,
            linked,
        );
        let track = app.editor.project.tracks.iter_mut().find(|t| t.id == app.editor.track).unwrap();
        track.mixer.insert("fxParams".into(), value);
        app.editor.finish();
    }
}
