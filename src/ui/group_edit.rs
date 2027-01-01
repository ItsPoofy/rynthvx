use crate::{app::App, editor::GroupEdit, model::*};
use eframe::egui::*;

pub struct GroupGesture {
    pub original: GroupRef,
    movement: Option<crate::editor::ClipMove>,
    pub source_track: EntityId,
    pub origin: Pos2,
    pub kind: GroupEdit,
    pub beat_width: f32,
    pub arrangement: bool,
}
pub fn start(
    app: &mut App,
    original: &GroupRef,
    track: EntityId,
    origin: Pos2,
    kind: GroupEdit,
    beat_width: f32,
    arrangement: bool,
) {
    app.commit_lyric();
    let selected = app.editor.group_focus && app.editor.selected_groups.contains(&(track, original.id));
    if arrangement && !selected {
        app.editor.select_group_clipboard(track, original.id, false);
    } else {
        app.editor.select_reference(track, original.id);
    }
    if arrangement {
        app.editor.group_focus = true;
    }
    let movement = (arrangement && matches!(kind, GroupEdit::Move))
        .then(|| crate::editor::ClipMove::capture(&app.editor, track, original.id));
    app.editor.begin(match kind {
        GroupEdit::Move => crate::i18n::t("移动音符组"),
        _ => crate::i18n::t("调整音符组范围"),
    });
    app.group_gesture = Some(GroupGesture {
        original: original.clone(),
        movement,
        source_track: track,
        origin,
        kind,
        beat_width,
        arrangement,
    });
}
pub fn update(app: &mut App, ctx: &Context, target_track: Option<EntityId>) {
    let Some(drag) = &mut app.group_gesture else {
        return;
    };
    let Some(pointer) = ctx.input(|i| i.pointer.interact_pos()) else {
        return;
    };
    if !matches!(drag.kind,GroupEdit::Move) {
        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    let raw = ticks((pointer.x - drag.origin.x) as f64 / drag.beat_width as f64);
    let step =
        if drag.arrangement { app.view.arrangement_step() } else { app.view.snap.then(|| app.view.step()) };
    let snap = step.filter(|_| !ctx.input(|i| i.modifiers.alt));
    let delta = if snap.is_some() {
        let anchor = if matches!(drag.kind, GroupEdit::Right) {
            drag.original.visible_end()
        } else {
            drag.original.blick_absolute_begin
        };
        let position = beats(anchor.saturating_add(raw));
        let snapped = if drag.arrangement {
            app.view.snap_arrangement(position)
        } else {
            app.view.snap_beat(position)
        };
        ticks(snapped).saturating_sub(anchor)
    } else {
        raw
    };
    let minimum = ticks(snap.unwrap_or(0.01));
    if let Some(movement) = &mut drag.movement {
        movement.update(&mut app.editor, target_track, delta, minimum);
    } else {
        app.editor.edit_group(&drag.original, drag.source_track, drag.kind, delta, minimum);
    }
}
pub fn finish(app: &mut App) {
    if let Some(drag) = app.group_gesture.take()
        && let Some(movement) = drag.movement
    {
        movement.finish(&mut app.editor);
    }
    app.editor.finish();
}
pub fn context_menu(
    app: &mut App,
    response: &Response,
    reference: &GroupRef,
    canvas: Rect,
    arrangement: bool,
) {
    let key = response.id.with("group-menu-position");
    if response.secondary_clicked()
        && let Some(point) = response.interact_pointer_pos()
    {
        let view = if arrangement { &app.view.arrangement } else { &app.view.piano };
        let beat = super::timeline::beat_at(canvas, view, point.x);
        let at =
            ticks(if arrangement { app.view.snap_arrangement(beat) } else { app.view.snap_beat(beat) });
        response.ctx.data_mut(|data| data.insert_temp(key, at));
    }
    crate::ui::chrome::context_menu(response, |ui| {
        use crate::ui::{chrome, shortcuts::Command};
        ui.set_width(226.0_f32.min((ui.ctx().content_rect().width() - 24.).max(100.)));
        let Some((track, _)) = app.editor.reference_by_id(reference.id) else { return };
        let ids = app.editor.group_targets(track.id, reference.id);
        let instrument = track.is_instrument();
        let regular =
            ids.iter().all(|&id| app.editor.reference_by_id(id).is_some_and(|(t, _)| t.main_ref.id != id));
        let at = ui.data(|data| data.get_temp::<i64>(key));
        let split = ids.len() == 1 && at.is_some_and(|t| app.editor.can_split_group(reference.id, t));
        if ui.add_enabled(split, Button::new(crate::i18n::t("Split Group"))).clicked()
            && let Some(tick) = at
        {
            app.editor.split_group(reference.id, tick);
            ui.close();
        }
        if ui
            .add_enabled(
                ids.len() > 1 && app.editor.can_merge_groups(),
                Button::new(crate::i18n::t("Merge Groups")),
            )
            .clicked()
        {
            app.editor.merge_selected_groups();
            ui.close();
        }
        if ui
            .add_enabled(app.editor.can_unlink_groups(), Button::new(crate::i18n::t("解除组链接")))
            .clicked()
        {
            app.editor.unlink_groups();
            ui.close();
        }
        let label = if app.editor.groups_muted(&ids) { "Unmute Group" } else { "Mute Group" };
        let mute = Button::new(crate::i18n::t(label))
            .shortcut_text(Command::MuteNotes.shortcut(&app.preferences, instrument));
        if ui.add(mute).clicked() {
            app.editor.toggle_group_mute(&ids);
            ui.close();
        }
        ui.separator();
        if ui.add_enabled(ids.len() == 1, Button::new(crate::i18n::t("重命名音符组…"))).clicked() {
            if let Some(group) = app.editor.project.group(&reference.group_id) {
                app.rename = Some(super::rename::Rename::group(reference.id, &group.name));
            }
            ui.close();
        }
        if chrome::item(app, ui, Command::Copy, true) {
            super::chrome::edit::copy(app, ui.ctx());
            ui.close();
        }
        if chrome::item(app, ui, Command::Cut, regular) {
            super::chrome::edit::cut(app, ui.ctx());
            ui.close();
        }
        if chrome::item(app, ui, Command::Delete, regular) {
            app.editor.delete_clipboard_groups();
            ui.close();
        }
        crate::ui::voice_library::group_voices(app, ui, &ids);
    });
}
