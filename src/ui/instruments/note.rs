use crate::{
    app::App,
    model::RetakeComponent,
    ui::{retakes, theme},
};
use eframe::egui::*;

fn cards(ui: &mut Ui, labels: [(&str, ImageSource<'static>); 3]) -> Option<usize> {
    let width = ((ui.available_width() - 8.0) / 3.0).max(1.0);
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (index, (key, image)) in labels.into_iter().enumerate() {
            let text = crate::i18n::t(key);
            let (rect, response) = ui.allocate_exact_size(vec2(width, 56.0), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), text));
            let left = if index == 0 { 4 } else { 0 };
            let right = if index == 2 { 4 } else { 0 };
            let corners = CornerRadius {
                nw: left,
                sw: left,
                ne: right,
                se: right,
            };
            retakes::card_surface(ui, &response, rect, corners, true);
            Image::new(image)
                .tint(theme::accent(ui).gamma_multiply(0.30))
                .fit_to_exact_size(rect.size())
                .maintain_aspect_ratio(false)
                .corner_radius(corners)
                .paint_at(ui, rect);
            ui.painter()
                .with_clip_rect(ui.clip_rect().intersect(rect))
                .text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    text,
                    FontId::proportional(11.0),
                    retakes::card_ink(true),
                );
            if response.clicked() {
                clicked = Some(index);
            }
        }
    });
    clicked
}

pub fn show(app: &mut App, ui: &mut Ui) {
    super::inspector::section(ui, crate::i18n::t("AI Retakes"), |ui| {
        let enabled = !app.editor.selected.is_empty()
            && app.editor.active_ref().is_some()
            && !app.editor.is_editing();
        let choice = ui
            .add_enabled_ui(enabled, |ui| {
                cards(
                    ui,
                    [
                        (
                            "PITCH",
                            include_image!("../../../assets/icons/rinstx/pitch.svg"),
                        ),
                        (
                            "TIMBRE",
                            include_image!("../../../assets/icons/rinstx/timbre.svg"),
                        ),
                        (
                            "BOTH",
                            include_image!("../../../assets/icons/rinstx/both.svg"),
                        ),
                    ],
                )
            })
            .inner;
        if let Some(i) = choice {
            retakes::create(
                app,
                [
                    RetakeComponent::Pitch,
                    RetakeComponent::Timbre,
                    RetakeComponent::PitchAndTimbre,
                ][i],
            );
        }
        ui.add_space((20.0 - ui.spacing().item_spacing.y).max(0.0));
        if let Ok(Some(selection)) = app.editor.retake_selection() {
            retakes::selector(app, ui, &selection);
        } else {
            retakes::empty_selector(ui, true);
        }
    });
    super::inspector::section(ui, crate::i18n::t("AI Rewrites"), |ui| {
        let choice = ui
            .add_enabled_ui(super::rewrite::enabled(app), |ui| {
                cards(
                    ui,
                    [
                        (
                            "ARTIC.",
                            include_image!("../../../assets/icons/rinstx/arrange.svg"),
                        ),
                        (
                            "DYNAMICS",
                            include_image!("../../../assets/icons/rinstx/dynamics-pattern.svg"),
                        ),
                        (
                            "BOTH",
                            include_image!("../../../assets/icons/rinstx/both.svg"),
                        ),
                    ],
                )
            })
            .inner;
        if let Some(index) = choice {
            use crate::synthesis::instruments::rewrite::Kind;
            super::rewrite::start(
                app,
                ui.ctx(),
                [Kind::Articulation, Kind::Dynamics, Kind::Both][index],
            );
        }
    });
    let reference = app
        .editor
        .active_ref()
        .unwrap_or(&app.editor.current_track().main_ref);
    if crate::synthesis::instruments::players(reference).is_ok_and(|count| count > 1) {
        super::inspector::section(ui, crate::i18n::t("Ensemble Spread"), |ui| {
            super::ensemble::spread(app, ui);
        });
    }
    super::inspector::section(ui, crate::i18n::t("Vibrato"), |ui| {
        super::controls::vibrato(app, ui);
    });
    super::articulation::techniques(app, ui);
    super::articulation::inspector(app, ui);
}
