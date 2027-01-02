pub(crate) mod controls;
mod dictionary;
pub(crate) use dictionary::advanced_reading;
mod note;
mod render;
pub(crate) use note::end_performance_frame;

use super::{
    child,
    state::{Column, DragPayload},
    theme::*,
};
use crate::app::App;
use eframe::egui::*;

pub fn show(app: &mut App, ui: &mut Ui, column: Column) {
    let instrument=app.editor.current_track().is_instrument();
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 4, PANEL());
    let navigation = instrument && matches!(column, Column::Voice | Column::Note);
    let header_height = if navigation {
        68.
    } else {
        42.0
    };
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), header_height));
    if navigation {
        super::instruments::inspector::inspector_header(app, &mut child(ui, header, ("instrument-inspector", column)), column);
    } else {
        let mut header_ui = child(
            ui,
            header.shrink2(vec2(14.0, 2.0)),
            ("panel-header", column),
        );
        header_ui.spacing_mut().interact_size.y = header.height() - 4.0;
        header_ui.horizontal(|ui| {
            let (icon, _) = ui.allocate_exact_size(vec2(20.0, 24.0), Sense::hover());
            (if instrument{super::instruments::icon(column)}else{column.icon()}).paint(
                ui,
                Rect::from_center_size(icon.center(), Vec2::splat(20.0)),
                MUTED(),
            );
            super::section_title(ui, if instrument{super::instruments::label(column)}else{column.label()}, DragPayload::Column(column));
        });
    }
    {
        let drag = if navigation { Rect::from_min_max(header.min, pos2((header.right()-76.).max(header.left()), header.bottom())) } else { header };
        ui.interact(drag,Id::new(("panel-header-drag",column)),Sense::drag())
            .dnd_set_drag_payload(DragPayload::Column(column));
    }
    ui.painter()
        .hline(header.x_range(), header.bottom(), Stroke::new(1.0, EDGE()));
    let mut content = child(
        ui,
        Rect::from_min_max(pos2(rect.left(), header.bottom()), rect.max),
        ("panel-content", column),
    );
    ScrollArea::vertical()
        .id_salt(("panel-scroll", column, instrument))
        .show(&mut content, |ui| {
            controls::constrain(ui);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().interact_size.y = if instrument { 32.0 } else { 28.0 };
            ui.spacing_mut().button_padding = vec2(8.0, 4.0);
            crate::ui::theme::set_widget_corner_radius(ui, 4);
            if app.editor.current_track().is_instrumental()
                && matches!(column, Column::Note | Column::Voice | Column::Dictionary)
            {
                controls::padded(ui, |ui| {
                    ui.weak(crate::i18n::t("An instrumental track is selected. Select a vocal track to edit this setting."));
                });
                return;
            }
            if instrument {
                match column {
                    Column::Voice=>super::instruments::track_panel(app,ui),
                    Column::Note=>super::instruments::note_panel(app,ui),
                    Column::Dictionary=>super::instruments::mixer_panel(app,ui),
                    Column::Effects=>super::instruments::effects_panel(app,ui),
                    Column::Script=>super::scripts::panel(app,ui),
                    Column::Render=>render::show(app,ui),
                    Column::Editor=>{}
                }
                return;
            }
            match column {
                Column::Note => note::show(app, ui),
                Column::Voice => super::voice_library::show(app, ui),
                Column::Render => render::show(app, ui),
                Column::Dictionary => dictionary::show(app, ui, rect.height() - header.height()),
                Column::Effects => super::instruments::effects_panel(app,ui),
                Column::Script => super::scripts::panel(app,ui),
                Column::Editor => {}
            }
        });
    super::card::finish(ui, rect);
}
