mod interaction;
mod manual;
mod rap;
mod singing;
pub(crate) mod spread;
mod widgets;

pub(crate) use interaction::end_frame;
pub(super) use singing::selection_controls;

use crate::{
    app::App,
    editor::{PerformanceParameter, PerformanceSelection},
    model::{NoteMode, NotePerformance, Sv1NoteMode},
    synthesis::voice::VoiceFamily,
    ui::theme::*,
};
use eframe::{egui::*, emath::GuiRounding};

pub(super) fn mode(app: &mut App, ui: &mut Ui) {
    let selection = app.editor.performance_selection();
    let selected = selection.as_ref().ok().and_then(Option::as_ref);
    let group_default = app.editor.selected.is_empty();
    let has_group = app.editor.group().is_some()
        && !app.editor.current_track().is_instrument()
        && !app.editor.current_track().is_instrumental();
    let enabled = editable(app, ui) && has_group && (selected.is_some() || group_default);
    let rap_supported = supports_rap(app);
    let manual_supported = supports_manual(app);
    let default = app
        .editor
        .default_note_mode()
        .unwrap_or(if app.preferences.editor.default_rap {
            NoteMode::Rap
        } else {
            NoteMode::Singing
        });
    let mode = if manual_supported {
        if group_default {
            Some(
                app.editor
                    .group()
                    .and_then(|group| group.default_sv1_note_mode())
                    .unwrap_or(if default == NoteMode::Rap {
                        Sv1NoteMode::Rap
                    } else {
                        Sv1NoteMode::Singing
                    }),
            )
        } else {
            app.editor.sv1_note_mode()
        }
    } else {
        selected
            .map_or(Some(default), |selection| selection.mode)
            .map(|mode| {
                if mode == NoteMode::Rap {
                    Sv1NoteMode::Rap
                } else {
                    Sv1NoteMode::Singing
                }
            })
    };
    let choices: &[(Sv1NoteMode, &str)] = if manual_supported {
        &[
            (Sv1NoteMode::Singing, crate::i18n::t("Sing")),
            (Sv1NoteMode::Rap, crate::i18n::t("Rap")),
            (Sv1NoteMode::Manual, crate::i18n::t("Manual")),
        ]
    } else {
        &[
            (Sv1NoteMode::Singing, crate::i18n::t("Sing")),
            (Sv1NoteMode::Rap, crate::i18n::t("Rap")),
        ]
    };
    let buttons: Vec<_> = choices
        .iter()
        .map(|&(value, label)| {
            let disabled = (value == Sv1NoteMode::Rap && !rap_supported)
                .then_some("Rap mode is not supported for this voice");
            (label, mode == Some(value), disabled)
        })
        .collect();
    let clicked = ui
        .add_enabled_ui(enabled, |ui| segments(ui, "mode", &buttons))
        .inner
        .map(|index| choices[index].0);
    if let Some(mode) = clicked {
        app.commit_lyric();
        if manual_supported {
            if group_default {
                app.editor.set_default_sv1_note_mode(mode);
            } else {
                app.change_sv1_note_mode(mode);
            }
        } else if group_default {
            app.editor.set_default_note_mode(mode.musical_mode());
        } else {
            app.editor.set_note_mode(mode.musical_mode());
        }
    }
    if app.openutau_controls_available()
        && clicked.or(mode) == Some(Sv1NoteMode::Manual)
    {
        let active = if group_default {
            app.editor.group().map(|group| group.default_openutau())
        } else {
            app.editor.openutau_selection()
        };
        let mut checked = active.unwrap_or(false);
        let response = ui.add_enabled_ui(enabled, |ui| {
            crate::ui::panels::controls::checkbox(
                ui, &mut checked, crate::i18n::t("OpenUtau Pitch Editing"),
            )
        }).inner;
        if response.changed() {
            app.commit_lyric();
            app.editor.set_openutau(checked);
        }
        if active.is_none() { ui.weak(crate::i18n::t("Multiple Values")); }
    }
    if selected.is_some() && mode.is_none() {
        ui.weak(crate::i18n::t("Multiple Modes"));
    } else if group_default && has_group {
        ui.weak(crate::i18n::t("Default for new notes in this group"));
    }
}

pub(super) fn manual_controls(app: &mut App, ui: &mut Ui) -> bool {
    if supports_manual(app) && app.editor.sv1_note_mode() == Some(Sv1NoteMode::Manual) {
        manual::show(app, ui);
        true
    } else {
        false
    }
}

fn segments(ui: &mut Ui, id: &str, buttons: &[(&str, bool, Option<&str>)]) -> Option<usize> {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    let scale = ui.pixels_per_point();
    let rect = rect.round_to_pixels(scale);
    let inner = rect.shrink(3.0_f32.round_to_pixels(scale));
    ui.painter().rect_filled(rect, 6, BACKGROUND());
    let width = inner.width() / buttons.len() as f32;
    let mut clicked = None;
    for (index, &(label, active, disabled)) in buttons.iter().enumerate() {
        let left = inner.left() + width * index as f32;
        let area = Rect::from_min_max(pos2(left, inner.top()), pos2(left + width, inner.bottom()))
            .round_to_pixels(scale);
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        if disabled.is_some() {
            child.disable();
        }
        let response = child.interact(area, ui.id().with((id, index)), Sense::click());
        if active || response.hovered() {
            ui.painter().rect_filled(
                area,
                3,
                if response.hovered() {
                    BUTTON_HOVER()
                } else {
                    BUTTON()
                },
            );
        }
        let color = if disabled.is_some() {
            MUTED().gamma_multiply(0.5)
        } else if active {
            TEXT()
        } else {
            MUTED()
        };
        ui.painter().text(
            area.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(12.0),
            color,
        );
        if response.clicked() {
            clicked = Some(index);
        }
        if let Some(reason) = disabled {
            response.on_disabled_hover_text(crate::i18n::t(reason));
        }
    }
    clicked
}

pub(super) fn expression(app: &mut App, ui: &mut Ui) {
    let selection = app.editor.performance_selection();
    let selected = selection.as_ref().ok().and_then(Option::as_ref);
    let enabled = editable(app, ui) && selected.is_some();
    let defaults = NotePerformance::default();
    let mut value = [
        normalize_expression(
            selected
                .and_then(|s| s.expression_x)
                .unwrap_or(defaults.expression_x),
        ),
        normalize_expression(
            selected
                .and_then(|s| s.expression_y)
                .unwrap_or(defaults.expression_y),
        ),
    ];
    let mixed = selected.is_some_and(|s| s.expression_x.is_none() || s.expression_y.is_none());
    let native_voice = uses_native_voice(app);
    let rap_supported = supports_rap(app);
    let response = ui
        .add_enabled_ui(enabled && !native_voice, |ui| {
            widgets::expression(ui, &mut value, mixed)
        })
        .inner;
    interaction::apply(
        app,
        ui.ctx(),
        &response,
        PerformanceParameter::Expression,
        |editor| {
            editor.update_performance_expression(
                denormalize_expression(value[0]),
                denormalize_expression(value[1]),
            );
        },
    );
    if native_voice {
        ui.weak(crate::i18n::t(
            "Expression coordinates are not supported for this voice",
        ));
    }
    if selected.is_none_or(|selection| selection.mode != Some(NoteMode::Rap)) {
        ui.add_space((16.0 - ui.spacing().item_spacing.y).max(0.0));
        vibrato(
            app,
            ui,
            selected,
            enabled && !crate::ui::phoneme_candidates::standard_voice(app),
        );
    }
    if let Some(selection) = selected.filter(|selection| selection.mode != Some(NoteMode::Singing))
    {
        ui.add_space((16.0 - ui.spacing().item_spacing.y).max(0.0));
        rap::show(app, ui, selection, enabled && rap_supported);
        if !rap_supported {
            ui.weak(crate::i18n::t("Rap mode is not supported for this voice"));
        }
    }
    manual::jitter(app, ui);
    if let Err(error) = &selection {
        ui.weak(crate::i18n::message(error));
    } else if selected.is_none() {
        ui.weak(crate::i18n::t("Select notes in the piano roll"));
    }
}

fn vibrato(app: &mut App, ui: &mut Ui, selection: Option<&PerformanceSelection>, enabled: bool) {
    let inherited = app
        .editor
        .inherited_vibrato_modulation()
        .unwrap_or(NotePerformance::default().vibrato);
    let current = selection.and_then(|selection| selection.vibrato);
    let mixed = selection.is_some() && current.is_none();
    let source = current.unwrap_or(inherited);
    let output = ui
        .add_enabled_ui(enabled, |ui| {
            crate::ui::slider::Slider::new(
                ui.id().with(("vibrato", app.editor.reference)),
                crate::i18n::t("Vibrato Modulation"),
                source * 100.0,
                NotePerformance::VIBRATO_MIN * 100.0,
                NotePerformance::VIBRATO_MAX * 100.0,
                inherited * 100.0,
            )
            .live()
            .numeric(true)
            .step(1.0)
            .format(&|value| {
                if mixed && value == source * 100.0 {
                    crate::i18n::t("Multiple Values").into()
                } else {
                    format!("{value:.0}%")
                }
            })
            .show(ui)
        })
        .inner;
    let mut response = output.response;
    if enabled && response.clicked() {
        response.mark_changed();
    }
    let value = output.change.map_or(source, |change| change.value / 100.0);
    interaction::apply(
        app,
        ui.ctx(),
        &response,
        PerformanceParameter::Vibrato,
        |editor| {
            editor.update_performance_vibrato(value);
        },
    );
}

fn editable(app: &App, ui: &Ui) -> bool {
    !interaction::blocked(app)
        && app.gesture.is_none()
        && (!app.editor.is_editing() || app.editor.has_performance_edit())
        && ui.input(|input| input.focused)
}

fn uses_native_voice(app: &App) -> bool {
    app.voice_selection()
        .and_then(|voice| app.synthesis.library.entry(&voice))
        .is_some_and(|entry| {
            matches!(
                entry.family,
                Some(VoiceFamily::Sv1 | VoiceFamily::R1Std | VoiceFamily::R2Std)
            )
        })
}

pub(super) fn supports_manual(app: &App) -> bool {
    app.supports_manual_pitch()
}

fn supports_rap(app: &App) -> bool {
    let Some(entry) = app
        .voice_selection()
        .and_then(|voice| app.synthesis.library.entry(&voice))
    else {
        return true;
    };
    match entry.family {
        Some(VoiceFamily::R1Std | VoiceFamily::R2Std) => false,
        Some(VoiceFamily::Sv1) => app
            .voice_inventory()
            .and_then(|inventory| inventory.configuration.as_ref())
            .is_some_and(|configuration| {
                !configuration.sv1_features.rap_languages.is_empty()
                    || configuration.sv1_features.musical_preference == "rap"
            }),
        _ => true,
    }
}

fn normalize_expression(value: f64) -> f64 {
    (value - NotePerformance::EXPRESSION_MIN)
        / (NotePerformance::EXPRESSION_MAX - NotePerformance::EXPRESSION_MIN)
}

fn denormalize_expression(value: f64) -> f64 {
    NotePerformance::EXPRESSION_MIN
        + value * (NotePerformance::EXPRESSION_MAX - NotePerformance::EXPRESSION_MIN)
}
