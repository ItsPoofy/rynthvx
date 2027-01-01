use super::{
    geometry::{self, Handle},
    gesture, *,
};
use crate::{
    model::{PitchPoint, ticks},
    ui::{group_geometry::clip_rect, timeline::beat_at},
};

pub(in crate::ui::piano) fn interaction(
    app: &mut App,
    ui: &mut Ui,
    response: &Response,
    canvas: Rect,
) {
    reconcile(app);
    if !ui.is_enabled() || !ui.input(|input| input.focused) || blocked(app, ui.ctx()) {
        context_menu(app, response);
        return;
    }
    let Some(reference) = app.editor.active_ref().cloned() else {
        if response.double_clicked() {
            app.status = crate::i18n::t("请先点击音符组标题，再添加音高控制点").into();
        }
        return;
    };
    let clip = clip_rect(&reference, canvas, &app.view.piano);
    if let Some(pointer) = ui.input(|input| input.pointer.hover_pos())
        && clip.contains(pointer)
    {
        let handle = geometry::selected_rect(app, canvas, &reference).and_then(|rect| {
            geometry::handles(rect)
                .into_iter()
                .find(|(_, r)| r.expand(4.0).contains(pointer))
        });
        let cursor = match handle.map(|(handle, _)| handle) {
            Some(Handle::Left | Handle::Right) => CursorIcon::ResizeHorizontal,
            Some(Handle::Top | Handle::Bottom) => CursorIcon::ResizeVertical,
            None if geometry::hit(app, canvas, &reference, pointer).is_some()
                || geometry::selected_rect(app, canvas, &reference)
                    .is_some_and(|r| r.contains(pointer)) =>
            {
                CursorIcon::Move
            }
            None => CursorIcon::Crosshair,
        };
        ui.ctx().set_cursor_icon(cursor);
    }
    let scope = response.id.with(("pitch-anchor", app.editor.instance, reference.id));
    let press = scope.with("modifiers");
    if response.contains_pointer()
        && let Some(modifiers) = ui.input(|i| i.events.iter().rev().find_map(|event| match event {
            Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers }
                if clip.contains(*pos) => Some(*modifiers),
            _ => None,
        }))
    {
        ui.data_mut(|data| { data.insert_temp(press, modifiers); });
    }
    let modifiers = if response.clicked() || response.drag_started_by(PointerButton::Primary) {
        ui.data(|data| data.get_temp::<Modifiers>(press)).unwrap_or_else(|| ui.input(|i| i.modifiers))
    } else {
        Modifiers::NONE
    };
    let additive = modifiers.ctrl || modifiers.command || modifiers.shift;
    let double = if response.clicked() && !additive
        && let Some(pos) = response.interact_pointer_pos().filter(|p| clip.contains(*p))
    {
        let now = ui.input(|i| i.time);
        let (delay, distance) = ui.ctx().options(|o|
            (o.input_options.max_double_click_delay, o.input_options.max_click_dist));
        ui.data_mut(|data| {
            let pair = data.remove_temp::<(Pos2, f64)>(scope).is_some_and(|(previous, at)|
                pos.distance(previous) <= distance && now - at <= delay);
            if !pair { data.insert_temp(scope, (pos, now)); }
            pair
        })
    } else {
        if response.clicked() || response.drag_started() || response.secondary_clicked() {
            ui.data_mut(|data| { data.remove_temp::<(Pos2, f64)>(scope); });
        }
        false
    };
    if double
        && app.gesture.is_none()
        && let Some(pointer) = response.interact_pointer_pos()
        && clip.contains(pointer)
        && geometry::hit(app, canvas, &reference, pointer).is_none()
        && reference.contains(ticks(beat_at(canvas, &app.view.piano, pointer.x)))
        && can_add_points(app)
    {
        app.commit_lyric();
        let (_, pitch) = geometry::sample(app, canvas, &reference, pointer);
        let time = crate::ui::graph_points::time(app, beat_at(canvas, &app.view.piano, pointer.x))
            .clamp(reference.blick_absolute_begin, reference.visible_end()).saturating_sub(reference.blick_offset);
        let point = PitchPoint::new(time, pitch);
        anchor_clear(app);
        app.piano_anchor.ids.insert(point.id.clone());
        app.editor.begin(crate::i18n::t("创建音高控制点"));
        if let Some(group) = app.editor.group_mut() {
            group.pitch_controls.push(PitchControl::Point(point));
        }
        app.editor.finish();
        app.show_pitch = true;
        app.status.clear();
    } else if response.clicked()
        && app.gesture.is_none()
        && let Some(pointer) = response.interact_pointer_pos()
        && clip.contains(pointer)
    {
        let hit = geometry::hit(app, canvas, &reference, pointer);
        if !additive {
            app.piano_anchor.ids.clear();
        }
        if hit.is_none() && !additive {
            app.piano_anchor.candidates.clear();
        }
        if let Some(id) = hit
            && !app.piano_anchor.ids.remove(&id)
        {
            app.piano_anchor.ids.insert(id);
        }
        app.piano_anchor
            .candidates
            .retain(|point| app.piano_anchor.ids.contains(&point.id));
    }
    if response.secondary_clicked()
        && app.gesture.is_none()
        && let Some(pointer) = response.interact_pointer_pos()
        && let Some(hit) = geometry::hit(app, canvas, &reference, pointer)
        && !app.piano_anchor.ids.contains(&hit)
    {
        app.piano_anchor.ids = BTreeSet::from([hit]);
    }
    context_menu(app, response);
    if response.drag_started_by(PointerButton::Primary) {
        gesture::start(app, ui, canvas, additive);
    }
    if matches!(app.gesture, Some(Gesture::Anchor(_))) {
        gesture::update(app, ui, canvas);
    }
    if response.drag_stopped_by(PointerButton::Primary) {
        gesture::extract_selection(app, ui, canvas);
        gesture::finish(app, ui.ctx(), false);
    }
}

fn context_menu(app: &mut App, response: &Response) {
    crate::ui::chrome::context_menu(response, |ui| {
        if ui
            .add_enabled(
                !app.piano_anchor.ids.is_empty(),
                Button::new(crate::i18n::t("删除所选音高控制点")).shortcut_text("Delete"),
            )
            .clicked()
        {
            anchor_delete(app);
            ui.close();
        }
        if ui.button(crate::i18n::t("全选音高控制点")).clicked() {
            anchor_select_all(app);
            ui.close();
        }
    });
}
