use super::{Scale, Tonic};
use crate::{
    app::App,
    ui::theme::{BORDER, MUTED},
};
use eframe::egui::*;
use serde_json::{Value, json};

pub fn toolbar(app: &mut App, ui: &mut Ui) {
    let caption = crate::i18n::t("Scale");
    let width = ui
        .painter()
        .layout_no_wrap(caption.into(), FontId::proportional(13.), MUTED())
        .size()
        .x;
    ui.add_space(10.);
    if ui.available_width() > width + 154. {
        ui.add(Label::new(RichText::new(caption).color(MUTED())).selectable(false));
        ui.add_space(8.);
    }
    ui.push_id("scale-toolbar", |ui| controls(app, ui, false));
}

pub fn panel(app: &mut App, ui: &mut Ui) {
    ui.push_id("voice-scale", |ui| {
        ui.spacing_mut().interact_size.y = 28.0;
        ui.visuals_mut().widgets.inactive.bg_fill = BORDER();
        crate::ui::theme::set_widget_corner_radius(ui, 4);
        controls(app, ui, true);
        super::tuning::track(app, ui);
    });
}

pub fn instrument(app: &mut App, ui: &mut Ui) {
    let current = selection(app);
    let mut tonic = None;
    let mut scale = None;
    ui.add_enabled_ui(current.editable, |ui| {
        ui.columns(2, |columns| {
            columns[0].label(crate::i18n::t("Root"));
            let width = columns[0].available_width();
            tonic = tonic_selector(&mut columns[0], &current, width);
            columns[1].label(crate::i18n::t("Mode"));
            let width = columns[1].available_width();
            scale = scale_selector(app, &mut columns[1], &current, width);
        })
    });
    if let Some(tonic) = tonic {
        update(app, "root", tonic.native_name());
    }
    if let Some(scale) = scale {
        update(app, "type", scale.native_name());
    }
    super::tuning::track(app, ui);
}

fn controls(app: &mut App, ui: &mut Ui, vertical: bool) {
    let current = selection(app);
    let mut tonic = None;
    let mut scale = None;
    ui.add_enabled_ui(current.editable, |ui| {
        let width = ui.available_width();
        tonic = tonic_selector(ui, &current, if vertical { width } else { 52.0 });
        if !vertical {
            ui.add_space(3.0);
        }
        let remaining = ui.available_width();
        scale = scale_selector(
            app,
            ui,
            &current,
            if vertical {
                width
            } else {
                remaining.clamp(52., 146.)
            },
        );
    });
    if let Some(tonic) = tonic {
        update(app, "root", tonic.native_name());
    }
    if let Some(scale) = scale {
        update(app, "type", scale.native_name());
    }
}

fn fit_choices(ui: &mut Ui, labels: impl Iterator<Item = &'static str>) {
    let longest = labels
        .map(|label| {
            ui.painter()
                .layout_no_wrap(label.into(), FontId::proportional(12.0), MUTED())
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    // choice_row reserves 26 points for its checkmark and trailing padding.
    ui.set_width(
        ui.available_width()
            .max(longest.ceil() + 28.0)
            .min((ui.ctx().content_rect().width() - 40.0).max(1.0)),
    );
}

fn tonic_selector(ui: &mut Ui, current: &Selection, width: f32) -> Option<Tonic> {
    let mut result = None;
    crate::ui::theme::dropdown("scale-tonic")
        .width(width)
        .truncate()
        .selected_text(current.tonic_label.as_str())
        .show_ui(ui, |ui| {
            fit_choices(ui, Tonic::ALL.into_iter().map(Tonic::label));
            for value in Tonic::ALL {
                if crate::ui::choice_row(ui, value.label(), current.tonic == Some(value)).clicked()
                {
                    result = Some(value);
                }
            }
        });
    result
}

fn scale_selector(app: &mut App, ui: &mut Ui, current: &Selection, width: f32) -> Option<Scale> {
    let mut result = None;
    let mut import = false;
    let mut tuning = None;
    let tuning_name = app.editor.tuning().map(|tuning| tuning.name.clone());
    crate::ui::theme::dropdown("scale-mode")
        .width(width)
        .truncate()
        .selected_text(tuning_name.as_deref().unwrap_or(&current.scale_label))
        .show_ui(ui, |ui| {
            fit_choices(ui, Scale::ALL.into_iter().map(Scale::label));
            if app.microtonality_enabled() {
                ui.weak(crate::i18n::t("Scale Highlighting"));
            }
            for value in Scale::ALL {
                if crate::ui::choice_row(ui, value.label(), current.scale == Some(value)).clicked()
                {
                    result = Some(value);
                }
            }
            if app.microtonality_enabled() {
                if !app.preferences.custom_tunings.is_empty() {
                    ui.separator();
                    ui.weak(crate::i18n::t("Custom Tunings"));
                    for preset in &app.preferences.custom_tunings {
                        if crate::ui::choice_row(
                            ui,
                            &preset.name,
                            app.editor.tuning() == Some(preset),
                        )
                        .clicked()
                        {
                            tuning = Some(preset.clone());
                            ui.close();
                        }
                    }
                }
                ui.separator();
                if ui.button(crate::i18n::t("Import...")).clicked() {
                    import = true;
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(crate::i18n::t(
            "Select a scale for note highlighting or a saved tuning to set note pitches.",
        ));
    if let Some(tuning) = tuning {
        let scope = super::files::active_scope(app);
        crate::ui::modify_dialogs::open_scale(app, scope, tuning);
    } else if import {
        super::files::import(app);
    }
    result
}

struct Selection {
    tonic: Option<Tonic>,
    scale: Option<Scale>,
    tonic_label: String,
    scale_label: String,
    editable: bool,
}

fn selection(app: &App) -> Selection {
    let raw = app
        .editor
        .group()
        .and_then(|group| group.extra.get("musicalScale"));
    let root = raw.and_then(|value| value.get("root"));
    let kind = raw.and_then(|value| value.get("type"));
    let tonic = root.map_or(Some(Tonic::C), |v| v.as_str().and_then(Tonic::from_native));
    let scale = kind.map_or(Some(Scale::Major), |v| {
        v.as_str().and_then(Scale::from_native)
    });
    Selection {
        tonic,
        scale,
        tonic_label: tonic.map_or_else(|| raw_label(root), |value| value.short_label().into()),
        scale_label: scale.map_or_else(|| raw_label(kind), |value| value.label().into()),
        editable: !app.editor.is_editing()
            && app.gesture.is_none()
            && app.group_gesture.is_none()
            && app.audio_drag.is_none()
            && !app.view_pan.is_active()
            && app.editor.group().is_some()
            && raw.is_none_or(Value::is_object),
    }
}

fn raw_label(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(value) => value.to_string(),
        None => "—".into(),
    }
}

fn update(app: &mut App, field: &str, value: &str) {
    if app.editor.is_editing() {
        return;
    }
    let Some(group) = app.editor.group() else {
        return;
    };
    if let Some(raw) = group.extra.get("musicalScale")
        && (!raw.is_object() || raw.get(field).and_then(Value::as_str) == Some(value))
    {
        return;
    }
    app.commit_lyric();
    app.editor.begin(crate::i18n::t("Change Scale"));
    if let Some(group) = app.editor.group_mut() {
        let raw = group
            .extra
            .entry("musicalScale".into())
            .or_insert_with(|| json!({"type": "Major", "root": "C"}));
        if let Some(fields) = raw.as_object_mut() {
            fields.entry("type").or_insert_with(|| json!("Major"));
            fields.entry("root").or_insert_with(|| json!("C"));
            fields.insert(field.into(), Value::String(value.into()));
        }
    }
    app.editor.finish();
}
