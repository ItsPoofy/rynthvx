use super::{
    child,
    icons::{Icon, IconButton},
    label,
    state::DragPayload,
    theme::*,
    timeline::*,
};
use crate::app::App;
use eframe::egui::*;

pub fn gutter(width: f32, instrument: bool) -> f32 {
    let preferred: f32 = if instrument { 280.0 } else { 250.0 };
    preferred.min(width * 0.36)
}

pub fn header_height(instrument: bool) -> f32 {
    if instrument { 44.0 } else { 42.0 }
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let rect = ui.max_rect();
    let instrument = app.editor.current_track().is_instrument();
    let gutter = gutter(rect.width(), instrument);
    let radius = if instrument { 8 } else { 4 };
    let rounding = CornerRadius { nw: radius, ne: radius, sw: if instrument { 0 } else { radius }, se: if instrument { 0 } else { radius } };
    ui.painter().rect_filled(rect, rounding, if instrument { PANEL() } else { CANVAS() });
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), header_height(instrument)));
    ui.painter().rect_filled(
        header,
        if app.view.arrangement_collapsed {
            CornerRadius::same(radius)
        } else {
            CornerRadius {
                nw: radius,
                ne: radius,
                sw: 0,
                se: 0,
            }
        },
        PANEL(),
    );
    ui.painter()
        .rect_stroke(rect, rounding, Stroke::new(0.5, BORDER()), StrokeKind::Inside);
    let mut bar = child(
        ui,
        Rect::from_min_max(
            header.min + vec2(6.0, 8.0),
            pos2(rect.left() + gutter - 6.0, header.bottom() - 8.0),
        ),
        "arrangement-header",
    );
    bar.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let show_section = !instrument || app.view.arrangement_collapsed || ui.rect_contains_pointer(header);
        if show_section && ui
            .add(
                IconButton::new(
                    if app.view.arrangement_collapsed {
                        Icon::ChevronRight
                    } else if instrument {
                        Icon::ChevronDown
                    } else {
                        Icon::ArrangementFold
                    },
                    crate::i18n::t("展开 / 折叠编排"),
                )
                .size(vec2(12.0, 24.0))
                .icon_size(12.0),
            )
            .clicked()
        {
            app.view.arrangement_collapsed = !app.view.arrangement_collapsed;
        }
        if show_section {
            let label=crate::i18n::t("音轨");
            let width=ui.painter().layout_no_wrap(label.into(),section_title_font(),TEXT()).size().x;
            if ui.available_width()>=width+58. {
                super::section_title(ui,label,DragPayload::Arrangement);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let create = ui.add(
                IconButton::new(Icon::ArrangementAdd, crate::i18n::t("创建音轨"))
                    .size(vec2(23.0, 24.0))
                    .icon_size(17.0),
            );
            Popup::menu(&create).style(super::chrome::menu_style).show(|ui| super::instrumental::create_menu(app, ui));
            if ui
                .add(
                    IconButton::new(Icon::TempoTracks, crate::i18n::t("显示 / 隐藏曲速和拍号轨"))
                        .size(vec2(24.0, 24.0))
                        .icon_size(17.0)
                        .selected(app.show_time_tracks)
                        .background(PANEL()),
                )
                .clicked()
            {
                app.show_time_tracks = !app.show_time_tracks;
            }
        });
    });
    if app.view.arrangement_collapsed {
        return;
    }
    let ruler = Rect::from_min_max(
        pos2(rect.left() + gutter, rect.top()),
        pos2(rect.right(), header.bottom()),
    );
    ui.painter().hline(
        header.left()..=ruler.left(),
        header.bottom(),
        Stroke::new(1.0, EDGE()),
    );
    let time_height = if app.show_time_tracks {
        super::time_tracks::ROW_HEIGHT * 2.0
    } else {
        0.0
    };
    let body = Rect::from_min_max(
        pos2(ruler.left(), header.bottom()),
        rect.max - vec2(0.0, 6.0),
    );
    super::scripts::set_viewport(ui.ctx(),"arrangement",body);
    let pan = app.view_pan.drag(
        ui,
        super::view_pan::Target::Arrangement,
        Rect::from_min_max(ruler.min, body.max),
        app.gesture.is_none() && app.group_gesture.is_none() && app.audio_drag.is_none(),
    );
    app.view.arrangement.start = (app.view.arrangement.start
        - pan.x as f64 / app.view.arrangement.beat_width as f64)
        .max(app.view.arrangement.min_start);
    let response = ui.interact(body, Id::new("arrangement-background"), Sense::click());
    super::status_bar::navigation(&response, app, super::status_bar::Surface::Arrangement { instrument });
    let header_scroll = Rect::from_min_max(
        pos2(rect.left(), header.bottom() + time_height),
        pos2(body.left(), body.bottom()),
    );
    let scroll_id = Id::new("track-scroll");
    let current_scroll = ui.data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or_default();
    let vertical = if app.view_pan.is_active() {
        pan.y
    } else if super::track_header::captures_wheel(app, ui, header_scroll, current_scroll) {
        0.
    } else if ui.rect_contains_pointer(header_scroll) {
        super::timeline::header_scroll(ui, header_scroll.height(), app.preferences.navigation)
    } else {
        scroll(ui, &response, body, &mut app.view.arrangement,2.0..=100.0, app.preferences.navigation)
    };
    let max_scroll =
        (app.editor.project.tracks.len() as f32 * 56.0 - (body.height() - time_height)).max(0.0);
    let scroll = ui.ctx().data_mut(|d| {
        let value = d.get_temp::<f32>(scroll_id).unwrap_or(0.0);
        let value = (value - vertical).clamp(0.0, max_scroll);
        d.insert_temp(scroll_id, value);
        value
    });
    follow_playhead(
        ui,
        Rect::from_min_max(ruler.min, body.max),
        &mut app.view.arrangement,
        app.editor.transport.position,
        app.editor.transport.playing
            && app.preferences.navigation.follow_playback
            && app.gesture.is_none()
            && app.group_gesture.is_none()
            && app.audio_drag.is_none()
            && !app.view_pan.is_active(),
    );
    let grid_step = app.view.arrangement_step();
    let hover_position = loop_region::show(
        ui,
        Id::new("arrangement-ruler"),
        ruler,
        &app.view.arrangement,
        &mut app.editor.transport,
        loop_region::RulerOptions {
            marker_step: grid_step,
            seek_step: grid_step.filter(|_| app.preferences.navigation.snap_playhead),
            enabled: !app.view_pan.is_active()
                && app.gesture.is_none()
                && app.group_gesture.is_none()
                && app.audio_drag.is_none(),
        },
    );
    draw_ruler(
        ui,
        ruler,
        &app.view.arrangement,
        &app.editor.project.time,
        grid_step,
        false,
    );
    grid(
        ui,
        Rect::from_min_max(
            body.min,
            pos2(
                body.right(),
                (body.top() + time_height + app.editor.project.tracks.len() as f32 * 56.0)
                    .min(body.bottom()),
            ),
        ),
        &app.view.arrangement,
        &app.editor.project.time,
        grid_step,
    );
    if app.show_time_tracks {
        for (index, text) in [crate::i18n::t("拍号"), crate::i18n::t("曲速")].into_iter().enumerate() {
            let y = header.bottom() + index as f32 * super::time_tracks::ROW_HEIGHT;
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(rect.left(), y), vec2(gutter, 28.0)),
                0,
                PANEL(),
            );
            let inset = if instrument { 12.0 } else { 16.0 };
            label(ui, pos2(rect.left() + inset, y + 14.0), text, MUTED());
            ui.painter()
                .hline(rect.x_range(), y + 28.0, Stroke::new(1.0, EDGE()));
        }
        super::time_tracks::show(
            app,
            ui,
            Rect::from_min_size(body.min, vec2(body.width(), time_height)).intersect(body),
        );
    }
    let tracks_rect = Rect::from_min_max(
        pos2(rect.left(), header.bottom() + time_height),
        rect.max - vec2(0.0, 6.0),
    );
    super::arrangement_tracks::show(
        app,
        &mut child(ui, tracks_rect, "tracks"),
        ruler.left(),
        scroll,
    );
    ui.painter()
        .vline(ruler.left(), rect.y_range(), Stroke::new(1.0, EDGE()));
    super::scrollbars::horizontal(
        ui,
        "arrangement-scrollbar",
        Rect::from_min_max(
            pos2(ruler.left() + 3.0, rect.bottom() - if instrument { 15.0 } else { 10.0 }),
            rect.max - vec2(2.0, 0.0),
        ),
        &mut app.view.arrangement,
        crate::ui::scrollbars::project_end(ui,&app.editor),
        instrument,
    );
    if let Some(position) = hover_position {
        hover_playhead(ui,Rect::from_min_max(ruler.min,body.max),ruler.bottom(),&app.view.arrangement,position);
    }
    playhead(
        ui,
        Rect::from_min_max(ruler.min, body.max),
        ruler.bottom(),
        &app.view.arrangement,
        app.editor.transport.position,
    );
    super::rendering_hint::show(ui,body,app.synthesis.is_synthesizing(),app.editor.current_track().is_instrument());
}
