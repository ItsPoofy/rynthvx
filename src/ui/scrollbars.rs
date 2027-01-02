use crate::ui::{state::Viewport, theme::*};
use eframe::egui::*;

fn ink(instrument: bool, vertical: bool, active: bool) -> Color32 {
    if !instrument {
        return if active { MUTED().lerp_to_gamma(TEXT(), 0.52) } else { MUTED() };
    }
    let base = if vertical { BORDER() } else { PANEL().lerp_to_gamma(TEXT(), 0.055) };
    base.lerp_to_gamma(TEXT(), if active { 0.30 } else { 0. })
}

pub(super) fn project_end(ui: &Ui, editor: &crate::editor::Editor) -> f64 {
    let id = Id::new("project-scroll-end");
    let key = (editor.instance, editor.revision);
    if let Some((_, end)) = ui.data(|d| d.get_temp::<((u64,u64),f64)>(id)).filter(|(k,_)|*k==key) {
        return end;
    }
    let end = crate::model::beats(editor.project.end()) + 32.;
    ui.data_mut(|d| d.insert_temp(id, (key, end)));
    end
}

pub fn horizontal(
    ui: &mut Ui,
    id: &'static str,
    rect: Rect,
    view: &mut Viewport,
    project_end: f64,
    instrument: bool,
) {
    if !rect.is_positive() {
        return;
    }
    let visible = rect.width() as f64 / view.beat_width as f64;
    let total = project_end.max(128.0).max(view.start + visible) - view.min_start;
    let width = (rect.width() * (visible / total) as f32).max(16.0).min(rect.width());
    let span = (rect.width() - width).max(1.0);
    let max_start = (total - visible).max(0.0);
    let x = rect.left()
        + if max_start > 0.0 {
            ((view.start - view.min_start) / max_start) as f32 * span
        } else {
            0.0
        };
    let handle = Rect::from_min_size(pos2(x, rect.center().y - 2.0), vec2(width, 4.0));
    let response = ui
        .interact(rect, Id::new(id), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Default);
    ui.painter().rect_filled(
        handle,
        2,
        ink(instrument, false, response.hovered() || response.dragged_by(PointerButton::Primary)),
    );
    if response.dragged_by(PointerButton::Primary) {
        view.start = (view.start + response.drag_delta().x as f64 / span as f64 * max_start)
            .clamp(view.min_start, view.min_start + max_start);
    } else if response.clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        view.start = (view.min_start + (p.x - rect.left() - width / 2.0) as f64 / span as f64 * max_start)
            .clamp(view.min_start, view.min_start + max_start);
    }
}

pub fn vertical(ui: &mut Ui, rect: Rect, top_pitch: &mut f32, row_height: f32, instrument: bool) {
    if !rect.is_positive() {
        return;
    }
    let visible = rect.height() / row_height;
    let height = (rect.height() * visible / 128.0).max(18.0).min(rect.height());
    let span = (rect.height() - height).max(1.0);
    let y = rect.top() + (127.0 - *top_pitch) / 115.0 * span;
    let handle = Rect::from_min_size(pos2(rect.center().x - 2.0, y), vec2(4.0, height));
    let response = ui
        .interact(rect, Id::new("pitch-scrollbar"), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Default);
    ui.painter().rect_filled(
        handle,
        2,
        ink(instrument, true, response.hovered() || response.dragged_by(PointerButton::Primary)),
    );
    if response.dragged_by(PointerButton::Primary) {
        *top_pitch = (*top_pitch - response.drag_delta().y / span * 115.0).clamp(12.0, 127.0);
    } else if response.clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        *top_pitch = (127.0 - (p.y - rect.top() - height / 2.0) / span * 115.0).clamp(12.0, 127.0);
    }
}
