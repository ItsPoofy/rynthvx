use crate::{
    app::App,
    model::{EntityId, Track},
    ui::{theme, track_color::TrackColors},
};
use eframe::egui::*;

#[derive(Clone, Copy)]
struct Moving {
    id: EntityId,
    project: u64,
}

pub(super) fn handle(app: &App, ui: &mut Ui, rect: Rect, track: &Track) {
    if app.editor.project.tracks.len() < 2 || app.editor.is_editing() || app.rename.is_some() {
        return;
    }
    let handle =
        Rect::from_min_size(rect.min, vec2(8., rect.height()));
    let response = ui
        .interact(handle, Id::new(("reorder-track", track.id)), Sense::drag())
        .on_hover_and_drag_cursor(CursorIcon::Grab);
    response
        .widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, crate::i18n::t("调整音轨顺序")));
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(handle, 0, Color32::from_white_alpha(20));
    }
    response.dnd_set_drag_payload(Moving { id: track.id, project: app.editor.instance });
}

pub(super) fn drop_track(app: &mut App, ui: &mut Ui, rect: Rect, scroll: f32) {
    let Some(payload) = DragAndDrop::payload::<Moving>(ui.ctx()) else { return };
    if payload.project != app.editor.instance || ui.input(|i| i.key_pressed(Key::Escape) || !i.focused) {
        DragAndDrop::clear_payload(ui.ctx());
        return;
    }
    let tracks = &app.editor.project.tracks;
    let Some(start) = tracks.iter().position(|t| t.id == payload.id) else { return };
    let Some(pos) = ui.input(|i| i.pointer.interact_pos()).filter(|p| rect.contains(*p)) else { return };
    let target = (((pos.y - rect.top() + scroll) / 56.).floor() as usize).min(tracks.len() - 1);
    let row = rect.top() - scroll + 56. * target as f32;
    let destination = if target > start { row + 56. } else { row };
    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    if start != target {
        let ink = TrackColors::new(&tracks[start]).accent;
        ui.painter().hline(
            rect.x_range(),
            destination.clamp(rect.top() + 1., rect.bottom().max(rect.top() + 2.) - 1.),
            Stroke::new(2., ink),
        );
        let title = &tracks[start].name;
        let text =
            ui.painter().layout_no_wrap(title.to_string(), theme::section_title_font(), theme::TEXT());
        let r = Rect::from_min_size(pos + vec2(12., 8.), text.size() + vec2(22., 10.));
        let paint = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::new("reorder-title")));
        paint.rect(r, 4, theme::PANEL(), Stroke::new(1., ink), StrokeKind::Inside);
        paint.galley(r.min + vec2(11., 5.), text, theme::TEXT());
    }
    if ui.input(|i| i.pointer.primary_released()) {
        DragAndDrop::take_payload::<Moving>(ui.ctx());
        if target != start {
            app.commit_lyric();
            app.editor.reorder_track(payload.id, target as isize - start as isize);
        }
    } else {
        let direction = if pos.y - rect.top() < 16. {
            -1.
        } else if rect.bottom() - pos.y < 16. {
            1.
        } else {
            0.
        };
        if direction != 0. {
            let step = ui.input(|i| i.stable_dt.min(0.05)) * 320.;
            let max = (tracks.len() as f32 * 56. - rect.height()).max(0.);
            ui.data_mut(|d| {
                d.insert_temp(Id::new("track-scroll"), (scroll + step * direction).clamp(0., max))
            });
            ui.ctx().request_repaint();
        }
    }
}
