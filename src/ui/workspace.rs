mod curves;
use super::{
    child,
    state::{Column, DragPayload},
    theme::*,
};
use crate::app::App;
use eframe::egui::*;

pub fn show(app: &mut App, ui: &mut Ui, seeked: bool) -> Option<Rect> {
    super::instruments::dynamics::finish_released(app, ui.ctx());
    let rect = ui.max_rect();
    let instrument = app.editor.current_track().is_instrument();
    let gap = if instrument { 8. } else { 4. };
    let rail =
        Rect::from_min_max(pos2(rect.right() - super::tool_rail::width(instrument), rect.top()), rect.max);
    let main =
        Rect::from_min_max(rect.min, pos2(rail.left() - if instrument { 0. } else { gap }, rect.bottom()));
    let mut columns: Vec<_> =
        app.view.columns.iter().copied().filter(|c| !instrument || *c != Column::Dictionary).collect();
    let panel_width = app.view.panel_width.clamp(140., 420.);
    let capacity = ((main.width() - 315.).max(0.) / (panel_width + gap)).floor() as usize;
    let capacity = capacity.max(usize::from(main.width() >= panel_width + gap + 250.));
    let single = if capacity == 0 {
        app.view.focused_panel.filter(|c| *c != Column::Editor && columns.contains(c))
    } else {
        None
    };
    app.view.auto_hidden.clear();
    while columns.len().saturating_sub(1) > capacity.max(usize::from(single.is_some())) {
        let Some((i, _)) =
            columns.iter().enumerate().filter(|(_, c)| **c != Column::Editor).min_by_key(|(_, c)| {
                let priority = match c {
                    Column::Voice => 3,
                    Column::Note => 2,
                    Column::Render => 0,
                    _ => 1,
                };
                (Some(**c) == app.view.focused_panel, priority)
            })
        else {
            break;
        };
        app.view.auto_hidden.insert(columns.remove(i));
    }
    if single.is_some() {
        app.view.auto_hidden.insert(Column::Editor);
    }
    let pressed = ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(rect);
    if pressed {
        app.view.sidebar_focus = true;
    }
    super::tool_rail::show(app, &mut child(ui, rail, "tool-rail"));
    if let Some(column) = single {
        let width = panel_width.min(main.width());
        let rect = Rect::from_min_size(pos2(main.right() - width, main.top()), vec2(width, main.height()));
        super::panels::show(app, &mut child(ui, rect, ("column", column)), column);
        return None;
    }
    let mut editor_rect = None;
    let panels = columns.len().saturating_sub(1);
    let editor_width = (main.width() - panels as f32 * (panel_width + gap)).max(1.);
    let mut x = main.left();
    let mut drop = None;
    for column in &columns {
        let width = if *column == Column::Editor { editor_width } else { panel_width };
        let r = Rect::from_min_size(pos2(x, main.top()), vec2(width, main.height()));
        let mut column_ui = child(ui, r, ("column", column));
        if *column == Column::Editor {
            editor_rect = Some(r);
            if pressed && ui.rect_contains_pointer(r) {
                app.view.sidebar_focus = false;
            }
            editor(app, &mut column_ui, seeked);
        } else {
            super::panels::show(app, &mut column_ui, *column);
        }
        if let Some(payload) = DragAndDrop::payload::<DragPayload>(ui.ctx())
            && let DragPayload::Column(source) = *payload
        {
            if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| r.contains(p))) && source != *column {
                let before = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| p.x < r.center().x));
                let target = if before { r.left() } else { r.right() };
                ui.painter().vline(target, r.y_range(), Stroke::new(3.0, crate::ui::theme::accent(ui)));
                if ui.input(|i| i.pointer.any_released()) {
                    DragAndDrop::take_payload::<DragPayload>(ui.ctx());
                    let target = app.view.columns.iter().position(|c| c == column).unwrap();
                    drop = Some((source, target + usize::from(!before)));
                }
            }
        }
        x += width + gap;
    }
    if let Some((source, mut index)) = drop
        && let Some(old) = app.view.columns.iter().position(|c| *c == source)
    {
        app.view.columns.remove(old);
        if old < index {
            index -= 1;
        }
        app.view.columns.insert(index, source);

        app.view.panel_order.retain(|c| *c != source);
        let next = app.view.columns.get(index + 1);
        let at = next
            .and_then(|next| app.view.panel_order.iter().position(|c| c == next))
            .unwrap_or(app.view.panel_order.len());
        app.view.panel_order.insert(at, source);
    }
    editor_rect
}
fn editor(app: &mut App, ui: &mut Ui, seeked: bool) {
    let rect = ui.max_rect();
    let instrument = app.editor.current_track().is_instrument();
    let gap = if instrument { 1.5 } else { 4. };
    let toolbar = super::piano::toolbar_height(instrument);
    let available = (rect.height() - gap).max(0.);
    if instrument {
        ui.painter().rect_filled(rect, 12, PANEL());
    }
    let rows = super::arrangement::header_height(instrument)
        + 56.
        + if app.show_time_tracks { 2. * super::time_tracks::ROW_HEIGHT } else { 0. };
    let reserve = if instrument { 284. } else { 268. };
    let arrangement_limit = (available - reserve).max(rows).min((available - 166.).max(80.));
    let arrangement_height = if app.view.arrangement_collapsed {
        super::arrangement::header_height(instrument)
    } else if app.piano_collapsed {
        available - toolbar
    } else {
        app.view.arrangement_height.min(arrangement_limit)
    }
    .clamp(0.0, available);
    let piano_height = if app.piano_collapsed {
        toolbar.min(available - arrangement_height)
    } else {
        available - arrangement_height
    };
    let (arrangement, piano, divider) = if app.view.arrangement_first {
        let y = rect.top() + arrangement_height;
        (
            Rect::from_min_max(rect.min, pos2(rect.right(), y)),
            Rect::from_min_size(pos2(rect.left(), y + gap), vec2(rect.width(), piano_height)),
            Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), gap)),
        )
    } else {
        let y = rect.top() + piano_height;
        (
            Rect::from_min_size(pos2(rect.left(), y + gap), vec2(rect.width(), arrangement_height)),
            Rect::from_min_max(rect.min, pos2(rect.right(), y)),
            Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), gap)),
        )
    };
    if seeked {
        let gutter = super::arrangement::gutter(arrangement.width(), instrument);
        super::timeline::reveal(
            &mut app.view.arrangement,
            arrangement.width() - gutter,
            app.editor.transport.position,
        );
        super::timeline::reveal(
            &mut app.view.piano,
            piano.width() - super::timeline::GUTTER,
            app.editor.transport.position,
        );
    }
    let position = app.editor.transport.position;
    super::arrangement::show(app, &mut child(ui, arrangement, "arrangement"));
    if position != app.editor.transport.position {
        super::timeline::reveal(
            &mut app.view.piano,
            piano.width() - super::timeline::GUTTER,
            app.editor.transport.position,
        );
    }
    let position = app.editor.transport.position;
    piano_stack(app, &mut child(ui, piano, "piano-stack"));
    if position != app.editor.transport.position {
        let gutter = super::arrangement::gutter(arrangement.width(), instrument);
        super::timeline::reveal(
            &mut app.view.arrangement,
            arrangement.width() - gutter,
            app.editor.transport.position,
        );
        ui.ctx().request_repaint();
    }
    if !app.view.arrangement_collapsed && !app.piano_collapsed {
        let response = ui
            .interact(
                divider.expand2(vec2(0., (5. - gap) / 2.)),
                Id::new("main-divider"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::ResizeVertical);
        if response.double_clicked() {
            app.view.arrangement_height = super::state::ViewState::initial(instrument).arrangement_height;
        } else if response.dragged() {
            app.view.arrangement_height = (arrangement_height
                + response.drag_delta().y * if app.view.arrangement_first { 1.0 } else { -1.0 })
            .clamp(80.0, arrangement_limit);
        }
    }
    if let Some(payload) = DragAndDrop::payload::<DragPayload>(ui.ctx())
        && matches!(*payload, DragPayload::Arrangement | DragPayload::Piano)
    {
        let response = ui.interact(rect, Id::new("arrangement-drop"), Sense::hover());
        if response.contains_pointer() {
            let first = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| p.y < rect.center().y));
            ui.painter().hline(
                rect.x_range(),
                if first { rect.top() } else { rect.bottom() },
                Stroke::new(3.0, crate::ui::theme::accent(ui)),
            );
            if response.dnd_release_payload::<DragPayload>().is_some() {
                app.view.arrangement_first =
                    if matches!(*payload, DragPayload::Arrangement) { first } else { !first };
            }
        }
    }
}
fn piano_stack(app: &mut App, ui: &mut Ui) {
    let rect = ui.max_rect();
    let instrument = app.editor.current_track().is_instrument();
    let height = super::piano::toolbar_height(instrument);
    let toolbar = Rect::from_min_size(rect.min, vec2(rect.width(), height));
    let tabs =
        Rect::from_min_max(pos2(rect.left(), rect.bottom() - if instrument { 40. } else { 30. }), rect.max);
    let rounding =
        if instrument { CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 } } else { CornerRadius::same(4) };
    ui.painter().rect_filled(rect, rounding, PANEL());
    ui.painter().rect_stroke(rect, rounding, Stroke::new(0.5, BORDER()), StrokeKind::Inside);
    super::piano::toolbar(app, &mut child(ui, toolbar, "piano-toolbar"));
    if app.piano_collapsed || tabs.top() <= toolbar.bottom() {
        return;
    }
    let lower = curves::Stack::new(app, tabs.top() - toolbar.bottom());
    let y = tabs.top() - lower.height();
    let height = (y - toolbar.bottom() - if instrument { 34. } else { 54. }).max(0.);
    let span = height / app.view.row_height;
    if height > 0. && !ui.is_sizing_pass() {
        if let Some(center) = app.view.center_pitch {
            app.view.top_pitch = (center as f32 - 0.5 + span * 0.5).clamp(12., 127.);
            if ui.ctx().cumulative_frame_nr() > 0 {
                app.view.center_pitch = None;
            } else {
                ui.ctx().request_repaint();
            }
        } else if let Some(previous) = app.view.piano_span {
            app.view.top_pitch = (app.view.top_pitch + (span - previous) * 0.5).clamp(12., 127.);
        }
        app.view.piano_span = Some(span);
    }
    super::piano::show(
        app,
        &mut child(
            ui,
            Rect::from_min_max(pos2(rect.left(), toolbar.bottom()), pos2(rect.right(), y)),
            "piano",
        ),
    );
    lower.draw(app, ui, Rect::from_min_max(pos2(rect.left(), y), tabs.right_top()));
    let mut tab_ui = child(ui, tabs, "lane-tabs");
    super::lane_tabs::show(app, &mut tab_ui);
}
