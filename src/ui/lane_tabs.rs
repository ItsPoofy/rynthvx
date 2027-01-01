use super::{
    icons::{Icon, IconButton},
    piano::Gesture,
    state::Lane,
    theme::*,
};
use crate::app::App;
use eframe::egui::*;

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    if app.editor.current_track().is_instrument() {
        super::instruments::lanes::tabs(app, ui);
        return;
    }
    let experiments_available = app.voice_inventory().and_then(|v| v.configuration.as_ref()).is_some();
    for lane in &mut app.view.lanes {
        if !lane.foreground.is_visible()
            || (!experiments_available
                && matches!(lane.foreground, crate::model::Parameter::Experimental { .. }))
        {
            lane.foreground = crate::model::Parameter::Pitch;
        }
        if !lane.background.is_visible()
            || (!experiments_available
                && matches!(lane.background, crate::model::Parameter::Experimental { .. }))
        {
            lane.background = crate::model::Parameter::Loudness;
        }
    }
    let mut close = None;
    let reveal = ui.data_mut(|d| d.remove_temp::<u64>(Id::new("new-parameter-tab")));
    ui.style_mut().always_scroll_the_only_direction = true;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        let width = (ui.available_width() - 31.).max(1.);
        ScrollArea::horizontal()
            .id_salt("lane-tabs-scroll")
            .max_width(width)
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    if tab(ui, Icon::Phonemes, crate::i18n::t("音素时值"), app.view.phonemes, None)
                        .0
                        .clicked()
                    {
                        app.view.phonemes = !app.view.phonemes;
                        if app.view.phonemes {
                            reveal_lane(ui, None);
                        }
                    }
                    for lane in &mut app.view.lanes {
                        let (response, closed) = tab(
                            ui,
                            Icon::Curve,
                            &format!(
                                "{}/{}",
                                crate::ui::parameter_label(&lane.foreground),
                                crate::ui::parameter_label(&lane.background)
                            ),
                            lane.visible,
                            Some(lane.id),
                        );
                        if reveal == Some(lane.id) {
                            response.scroll_to_me(Some(Align::Center));
                        }
                        if closed {
                            close = Some(lane.id);
                        } else if response.clicked()
                            || response.secondary_clicked()
                            || response.drag_started_by(PointerButton::Primary)
                        {
                            lane.visible = !lane.visible;
                            if lane.visible {
                                reveal_lane(ui, Some(lane.id));
                            }
                        }
                    }
                });
            });
        if add_button(ui, app.view.lanes.len() < 16).clicked() {
            let lane = Lane::new();
            ui.data_mut(|d| d.insert_temp(Id::new("new-parameter-tab"), lane.id));
            reveal_lane(ui, Some(lane.id));
            app.view.lanes.push(lane);
        }
    });
    if let Some(id) = close {
        close_lane(app, ui, id);
    }
}
pub(super) fn reveal_lane(ui: &Ui, id: Option<u64>) {
    ui.data_mut(|d| d.insert_temp(Id::new("show-new-lane"), id));
    ui.ctx().request_repaint();
}

fn close_lane(app: &mut App, ui: &Ui, id: u64) {
    app.view.lanes.retain(|lane| lane.id != id);
    if matches!(app.gesture, Some(Gesture::Parameter { lane, .. }) if lane == id)
        || matches!(&app.gesture,Some(Gesture::Curve(g)) if g.lane==id)
    {
        app.editor.finish();
        app.gesture = None;
    }
    ui.ctx().request_repaint();
}
fn add_button(ui: &mut Ui, enabled: bool) -> Response {
    ui.add_enabled(
        enabled,
        IconButton::new(Icon::TabAdd, crate::i18n::t("新增参数区域"))
            .size(vec2(30.0, 26.0))
            .icon_size(14.0),
    )
}

pub(crate) fn tab(
    ui: &mut Ui,
    icon: Icon,
    text: &str,
    active: bool,
    lane: Option<u64>,
) -> (Response, bool) {
    let color = if active { TEXT() } else { MUTED() };
    let galley = ui.painter().layout_no_wrap(text.into(), FontId::proportional(12.0), color);
    let inset = if lane.is_some() { 36.0 } else { 38.0 };
    let close_width = if lane.is_some() { 24.0 } else { 0.0 };
    let (rect, _) =
        ui.allocate_exact_size(vec2(galley.size().x + inset + close_width, 27.0), Sense::hover());
    let label_rect = Rect::from_min_max(rect.min, rect.max - vec2(close_width, 0.0));
    let id = ui.id().with(("lane-tab", lane));
    let response = ui.interact(label_rect, id, Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, active, text));
    if response.hovered() {
        ui.painter().rect_filled(label_rect, 0, BUTTON());
    }
    icon.paint(
        ui,
        Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), Vec2::splat(16.0)),
        color,
    );
    ui.painter().galley(pos2(rect.left() + 29.0, rect.center().y - galley.size().y / 2.0), galley, color);
    let mut closed = false;
    if lane.is_some() {
        let close_rect =
            Rect::from_min_max(pos2(label_rect.right(), rect.top()), rect.max).shrink2(vec2(2.0, 3.0));

        let close = ui.interact(close_rect, id.with("close"), Sense::click());
        close.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, crate::lformat!("关闭{text}")));
        if close.hovered() {
            ui.painter().rect_filled(close_rect, 3, BUTTON_HOVER());
        }
        if ui.rect_contains_pointer(rect) || close.has_focus() {
            Icon::Close.paint(
                ui,
                Rect::from_center_size(close_rect.center(), Vec2::splat(12.0)),
                if close.hovered() { TEXT() } else { MUTED() },
            );
        }
        closed = close.clicked();
        close.on_hover_cursor(CursorIcon::Default).on_hover_text(crate::i18n::t("关闭参数区域"));
    }
    ui.painter().vline(rect.right(), rect.top() + 5.0..=rect.bottom() - 5.0, Stroke::new(1.0, EDGE()));
    (response.on_hover_cursor(CursorIcon::Default), closed)
}

pub(crate) fn instrument_tab(ui: &mut Ui, icon: Icon, text: &str, active: bool) -> Response {
    let ink = if active { TEXT() } else { MUTED().lerp_to_gamma(PANEL(), 0.25) };
    let galley = ui.painter().layout_no_wrap(text.into(), FontId::proportional(13.5), ink);
    let height = ui.max_rect().height().min(40.0);
    let (r, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 44.0, height), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, active, text));
    if response.hovered() {
        ui.painter().rect_filled(r.shrink(2.0), 4, BUTTON());
    }
    icon.paint(ui, Rect::from_center_size(pos2(r.left() + 19.0, r.center().y), Vec2::splat(16.0)), ink);
    ui.painter().galley(pos2(r.left() + 32.0, r.center().y - galley.size().y / 2.0), galley, ink);
    ui.painter().vline(r.right(), r.top() + 6.0..=r.bottom() - 6.0, Stroke::new(0.75, EDGE()));
    response
}
