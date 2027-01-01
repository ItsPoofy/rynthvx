pub(crate) mod controls;
mod dictionary;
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
    let radius=if instrument {12}else{4};
    ui.painter().rect_filled(rect,radius,palette::tokens().inspector);
    let navigation=instrument && matches!(column,Column::Note|Column::Voice);
    let height=if navigation {68.}else if instrument{44.}else{42.};
    let header=Rect::from_min_size(rect.min,vec2(rect.width(),height));
    let mut drag=header;
    if navigation {
        drag.max.x=(drag.right()-76.).max(drag.left());
        super::instruments::inspector_header(app,&mut child(ui,header,("inspector",column)),column);
    } else {
        let center=header.left_center();
        let x=if instrument{16.}else{41.};
        if !instrument {
            column.icon().paint(ui,Rect::from_center_size(center+vec2(25.,0.),Vec2::splat(20.)),MUTED());
        }
        let name=if instrument {super::instruments::label(column)} else {column.label()};
        ui.painter().text(center+vec2(x,0.),Align2::LEFT_CENTER,name,section_title_font(),TEXT());
    }
    ui.interact(drag,Id::new(("panel-header-drag",column)),Sense::drag())
        .dnd_set_drag_payload(DragPayload::Column(column));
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
            ui.spacing_mut().interact_size.y = if instrument {32.}else{28.};
            ui.spacing_mut().button_padding = vec2(8.,4.);
            ui.visuals_mut().widgets.inactive.weak_bg_fill=BUTTON();
            ui.visuals_mut().widgets.inactive.bg_stroke=Stroke::new(0.5,palette::tokens().divider);
            ui.visuals_mut().widgets.inactive.corner_radius = CornerRadius::same(4);
            if app.editor.current_track().is_instrumental()
                && matches!(column, Column::Note | Column::Voice | Column::Dictionary)
            {
                controls::padded(ui, |ui| {
                    ui.weak(crate::i18n::t("Audio Track"));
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
    ui.painter()
        .rect_stroke(rect,radius,Stroke::new(0.5,BORDER()), StrokeKind::Inside);
}
