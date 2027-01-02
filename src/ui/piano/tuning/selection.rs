use super::*;
use crate::{
    i18n::t,
    model::beats,
    ui::{slider::Slider, timeline::x_at},
};

pub(crate) fn fine_controls(app: &mut App, ui: &mut Ui) {
    let mut notes = app
        .editor
        .notes()
        .iter()
        .filter(|n| app.editor.selected.contains(&n.id));
    let Some(note) = notes.next() else {
        ui.weak(t("Select notes in the piano roll"));
        return;
    };
    let source = note.fine();
    let mixed = notes.any(|n| (n.fine() - source).abs() > 0.0005);
    let id = ui
        .id()
        .with(("fine-pitch", app.editor.reference, &app.editor.selected));
    let format = |v: f64| {
        if mixed && v == source {
            t("Multiple Values").into()
        } else {
            format!("{v:+.3}")
        }
    };
    let output = Slider::new(id, t("Detune"), source, -100., 100., 0.)
        .bipolar()
        .step(0.001)
        .suffix(" ct")
        .numeric(true)
        .format(&format)
        .show(ui);
    if app.editor.selected.len() == 1 {
        let pitch = note.transposed(app.editor.active_ref().map_or(0, |r| r.pitch_offset));
        ui.weak(format!("{:.3} Hz", 440. * 2_f64.powf((pitch - 69.) / 12.)));
    }
    if let Some(change) = output.change
        && !app.editor.is_editing()
    {
        app.commit_lyric();
        if let Err(e) =
            app.editor
                .tune_selection(0, if change.reset { 0. } else { change.value }, true, true)
        {
            app.error = Some(e);
        }
    }
}

pub(in crate::ui::piano) fn lane(app: &mut App, ui: &mut Ui, rect: Rect, left: f32) {
    let Some(reference) = app.editor.active_ref() else {
        return;
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0, PANEL());
    painter.hline(rect.x_range(), rect.top(), Stroke::new(1., EDGE()));
    let area = Rect::from_min_max(pos2(left, rect.top() + 1.), rect.max);
    for (y, label) in [
        (area.top() + 10., "+50 ct"),
        (area.center().y, t("Detune")),
        (area.bottom() - 10., "−50 ct"),
    ] {
        painter.text(
            pos2(left - 6., y),
            Align2::RIGHT_CENTER,
            label,
            FontId::proportional(11.),
            MUTED(),
        );
    }
    let painter = painter.with_clip_rect(area.intersect(ui.clip_rect()));
    painter.rect_filled(area, 0, CANVAS());
    painter.hline(area.x_range(), area.center().y, Stroke::new(1., BAR_LINE()));
    let pixels = (area.height() - 20.) / 100.;
    let mut commit = None;
    for note in app.editor.notes() {
        let Some((start, end)) = reference.note_range(note) else {
            continue;
        };
        let x = |tick| x_at(area, &app.view.piano, beats(tick));
        let rect = Rect::from_min_max(pos2(x(start), area.top()), pos2(x(end), area.bottom()))
            .intersect(area);
        if !rect.is_positive() {
            continue;
        }
        let id = ui.id().with(("lane-detune", reference.id, note.id));
        let response = ui
            .interact(rect, id, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeVertical);
        let mut value = note.fine();
        let cancel = id.with("cancel");
        if response.drag_started() {
            ui.data_mut(|d| d.remove::<bool>(cancel));
        }
        if response.dragged() && ui.input(|i| !i.focused || i.key_pressed(Key::Escape)) {
            ui.data_mut(|d| d.insert_temp(cancel, true));
        }
        if response.double_clicked() {
            commit = Some((note.id, 0.));
        } else if (response.clicked()
            || response.dragged_by(PointerButton::Primary)
            || response.drag_stopped_by(PointerButton::Primary))
            && (response.clicked() || !ui.data(|d| d.get_temp::<bool>(cancel)).unwrap_or(false))
            && let Some(p) = response.interact_pointer_pos()
        {
            value = f64::from(((area.center().y - p.y) / pixels).clamp(-50., 50.));
            if response.clicked() || response.drag_stopped_by(PointerButton::Primary) {
                commit = Some((note.id, value));
            }
        }
        let y = area.center().y - (value as f32).clamp(-50., 50.) * pixels;
        let color =
            if response.hovered() || response.dragged() || app.editor.selected.contains(&note.id) {
                accent(ui)
            } else {
                MUTED()
            };
        let range = rect.x_range().shrink(1_f32.min(rect.width() * 0.2));
        painter.rect_filled(
            Rect::from_two_pos(pos2(range.min, area.center().y), pos2(range.max, y)),
            0,
            color.gamma_multiply(0.25),
        );
        painter.hline(range, y, Stroke::new(2., color));
        response.on_hover_text(format!("{value:+.3} ct"));
    }
    if let Some((id, value)) = commit
        && !app.editor.is_editing()
        && let Err(e) = app.editor.tune_notes([id].into(), 0, value, true, true)
    {
        app.error = Some(e);
    }
}
