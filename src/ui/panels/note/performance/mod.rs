mod interaction;
mod singing;
mod rap;
mod widgets;
pub(crate) mod spread;

pub(crate) use interaction::end_frame;
pub(super) use singing::selection_controls;

use crate::{
    app::App,
    editor::{PerformanceParameter, PerformanceSelection},
    model::{NoteMode, NotePerformance},
    synthesis::voice::VoiceFamily,
    ui::theme::*,
};
use eframe::egui::*;

pub(super) fn mode(app:&mut App, ui:&mut Ui, selected:Option<&PerformanceSelection>) {
    let enabled = editable(app, ui) && selected.is_some();
    let native_voice = uses_native_voice(app);
    let manual_pitch = selected.map_or(Some(false), |selection| selection.manual_pitch);
    let mode = selected.map_or(Some(NoteMode::Singing), |selection| selection.mode);
    let alternate = if native_voice {(NoteMode::Singing, true, "Manual")}else{(NoteMode::Rap, false,"说唱")};
    let buttons = [(NoteMode::Singing,false,"歌唱"),alternate];
    let states = buttons.map(|(value, manual, label)| {
        let active=mode.is_none_or(|m|m==value) && (!native_voice || manual_pitch.is_none_or(|v|v==manual));
        (crate::i18n::t(label),active,None)
    });
    let clicked = ui.add_enabled_ui(enabled, |ui| segments(ui, "mode", &states)).inner;
    if let Some(index) = clicked {
        let (mode, manual, _) = buttons[index];
        app.commit_lyric();
        app.editor.set_note_mode(mode, native_voice.then_some(manual));
    }
}

fn segments(ui: &mut Ui, id: &str, buttons: &[(&str, bool, Option<&str>)]) -> Option<usize> {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::hover());
    ui.painter().rect_filled(rect, 3, BACKGROUND());
    let width = rect.width() / buttons.len() as f32;
    let mut clicked = None;
    for (index, &(label, active, disabled)) in buttons.iter().enumerate() {
        let left = rect.left() + width * index as f32;
        let area = Rect::from_min_max(pos2(left, rect.top()), pos2(left + width, rect.bottom())).shrink(3.0);
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        if disabled.is_some() { child.disable(); }
        let response = child.interact(area, ui.id().with((id, index)), Sense::click());
        if active || response.hovered() {
            ui.painter().rect_filled(area, 3, if response.hovered() { BUTTON_HOVER() } else { BUTTON() });
        }
        let color = if disabled.is_some() { MUTED().gamma_multiply(0.5) } else if active { TEXT() } else { MUTED() };
        ui.painter().text(area.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.0), color);
        if response.clicked() { clicked = Some(index); }
        if let Some(reason) = disabled { response.on_disabled_hover_text(crate::i18n::t(reason)); }
    }
    clicked
}

pub(super) fn expression(app:&mut App, ui:&mut Ui, selected:Option<&PerformanceSelection>) {
    let enabled = editable(app, ui) && selected.is_some();
    if uses_native_voice(app) {
        if selected.is_some_and(|s|s.manual_pitch==Some(true)) {
            manual_controls(app,ui,enabled);
        } else {
            vibrato(app,ui,selected,enabled && !crate::ui::phoneme_candidates::standard_voice(app));
        }
        return;
    }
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
    let mut response = ui.add_enabled_ui(enabled, |ui| widgets::expression(ui, &mut value, mixed)).inner;
    if enabled && app.preferences.graph_coordinate_entry && !app.editor.is_editing() {
        let rect = response.rect;
        let dot = pos2(rect.left() + rect.width() * value[0] as f32, rect.bottom() - rect.height() * value[1] as f32);
        let hover = ui.clip_rect().expand(0.5).contains(dot)
            && ui.ctx().pointer_hover_pos().is_some_and(|p| dot.distance(p) <= 11.);
        let scope = response.id.with((
            app.editor.revision,
            app.editor.track,
            app.editor.reference,
            &app.editor.selected,
        ));
        let hit = hover.then(|| (dot, value.map(denormalize_expression)));
        crate::ui::graph_points::expression(ui, scope, hit, |old, input| {
            if input.iter().any(|v| !(NotePerformance::EXPRESSION_MIN..=NotePerformance::EXPRESSION_MAX).contains(v)) {
                return false;
            }
            if old != input || mixed {
                value = input.map(normalize_expression);
                response.mark_changed();
            }
            true
        });
    }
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
    if let Some(selection)=selected.filter(|selection|selection.mode==Some(NoteMode::Rap)) {
        ui.add_space(4.0);
        rap::show(app,ui,selection,enabled);
    } else {
        ui.add_space(6.0);
        vibrato(app,ui,selected,enabled && selected.is_some_and(|s|s.mode.is_some()));
    }
}

fn manual_controls(app: &mut App, ui: &mut Ui, enabled: bool) {
    let values = app.editor.manual_pitch_selection();
    for (control, (current, inherited)) in crate::model::MANUAL_PITCH_CONTROLS.into_iter().zip(values) {
        if control.key == "tF0VbrStart" {
            ui.separator();
            ui.label(crate::i18n::t("Vibrato"));
        }
        let span = control.max - control.min;
        let mut position = ((current.unwrap_or(inherited) - control.min) / span).clamp(0.0, 1.0);
        let text = current.map_or_else(|| crate::i18n::t("多个值").to_owned(),
            |v| format!("{v:.3} {}", control.unit));
        let mut response = ui.add_enabled_ui(enabled, |ui| widgets::labeled_slider(
            ui, crate::i18n::t(control.label), text, &mut position, current.is_none(),
            ((inherited - control.min) / span).clamp(0.0, 1.0),
        )).inner;
        let reset = enabled && crate::ui::double_click(&response);
        if reset { response.mark_changed(); }
        interaction::apply(app, ui.ctx(), &response, PerformanceParameter::Manual(control.key), |editor| {
            editor.update_manual_pitch(control.key, (!reset).then_some(control.min + position * span));
        });
    }
}

fn vibrato(app: &mut App, ui: &mut Ui, selection: Option<&PerformanceSelection>, enabled: bool) {
    let defaults = NotePerformance::default();
    let current = selection.and_then(|selection| selection.vibrato);
    let mixed = selection.is_some() && current.is_none();
    let source=current.unwrap_or(defaults.vibrato);
    let change=ui.add_enabled_ui(enabled,|ui|{
        crate::ui::slider::Slider::new(
            ui.id().with(("vibrato",app.editor.reference)),crate::i18n::t("颤音调制"),
            source,NotePerformance::VIBRATO_MIN,NotePerformance::VIBRATO_MAX,defaults.vibrato
        ).live().step(0.01).format(&|v|if mixed && v==source{crate::i18n::t("多个值").into()}else{format!("{v:.2}")}).show(ui)
    }).inner;
    let mut response=change.response;
    if enabled && response.clicked() {response.mark_changed();}
    let value=change.change.map_or(source,|e|e.value);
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
        .is_some_and(|entry| matches!(entry.family,Some(VoiceFamily::Sv1|VoiceFamily::R1Std|VoiceFamily::R2Std)))
}

fn normalize_expression(value: f64) -> f64 {
    (value - NotePerformance::EXPRESSION_MIN)
        / (NotePerformance::EXPRESSION_MAX - NotePerformance::EXPRESSION_MIN)
}

fn denormalize_expression(value: f64) -> f64 {
    NotePerformance::EXPRESSION_MIN
        + value * (NotePerformance::EXPRESSION_MAX - NotePerformance::EXPRESSION_MIN)
}
