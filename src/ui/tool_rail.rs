use super::{icons::Icon, state::Column, theme::*};
use crate::app::App;
use eframe::egui::*;

pub fn width(instrument: bool) -> f32 {
    if instrument { 58. } else { 44. }
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let instrument = app.editor.current_track().is_instrument();
    let rect = ui.max_rect();
    if !instrument {
        ui.painter().rect_filled(rect, 4, PANEL());
        ui.painter().rect_stroke(rect, 4, Stroke::new(0.5, BORDER()), StrokeKind::Inside);
    }
    let lab = !instrument && app.rocoflex.provider.is_some();
    let count = Column::PANELS.len() + 2 + usize::from(lab);
    let cell = ((rect.height() - 22.) / count as f32).clamp(32., 48.);
    let mut viewport = super::child(ui, rect, "tool-rail-buttons");
    ScrollArea::vertical()
        .id_salt("tool-rail-scroll")
        .auto_shrink([false, false])
        .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(&mut viewport, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.set_width(rect.width());
            ui.add_space(if instrument { 8. } else { 6. });
            for panel in Column::PANELS {
                let mixer = instrument && panel == Column::Dictionary;
                let selected = if mixer {
                    app.instrument_mixer
                } else {
                    app.view.columns.contains(&panel) && !app.view.auto_hidden.contains(&panel)
                };
                let (icon, label) = if instrument {
                    (super::instruments::icon(panel), super::instruments::label(panel))
                } else {
                    (panel.icon(), panel.label())
                };
                if button(ui, cell, instrument, icon, label, selected) {
                    if mixer {
                        app.instrument_mixer = !app.instrument_mixer;
                    } else {
                        app.view.toggle(panel);
                    }
                }
            }
            if lab
                && button(
                    ui,
                    cell,
                    false,
                    Icon::Retake,
                    crate::i18n::t("VOICE_LAB"),
                    app.voice_finetuning.open,
                )
            {
                app.voice_finetuning.open = !app.voice_finetuning.open;
            }
            let (divider, _) = ui.allocate_exact_size(vec2(rect.width(), 12.), Sense::hover());
            if !instrument {
                ui.painter().hline(
                    divider.shrink2(vec2(6., 0.)).x_range(),
                    divider.center().y,
                    Stroke::new(0.5, EDGE()),
                );
            }
            if button(ui, cell, instrument, Icon::Cloud, crate::i18n::t("Manage Resources"), false) {
                app.resources.all();
            }
            if button(ui, cell, instrument, Icon::Settings, crate::i18n::t("设置"), false) {
                app.settings = true;
            }
        });
}

fn button(
    ui: &mut Ui,
    height: f32,
    instrument: bool,
    icon: Icon,
    label: &'static str,
    selected: bool,
) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, selected, label));
    let center = r.center() - vec2(if instrument { 1. } else { 0. }, 0.);
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(
            Rect::from_center_size(center, Vec2::splat((height - 4.).min(36.))),
            if instrument { 8 } else { 4 },
            BUTTON_HOVER(),
        );
    }
    let ink = if selected {
        if instrument { TEXT() } else { accent(ui) }
    } else if response.hovered() {
        TEXT()
    } else {
        MUTED().lerp_to_gamma(BACKGROUND(), if instrument { 0.26 } else { 0.10 })
    };
    icon.paint_selected(ui, Rect::from_center_size(center, Vec2::splat(20.)), ink, selected);
    let response = response.on_hover_text(label);
    response.clicked() || response.secondary_clicked()
}
