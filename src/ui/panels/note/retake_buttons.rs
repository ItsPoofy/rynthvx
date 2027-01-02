use crate::{
    model::RetakeComponent,
    ui::{icons::Icon, theme::*},
};
use eframe::egui::*;

pub(super) fn show(
    ui: &mut Ui,
    duration_unavailable: Option<&str>,
    pitch_unavailable: Option<&str>,
) -> Option<RetakeComponent> {
    let width = ((ui.available_width() - 4.0) * 0.5).max(1.0);
    let mut clicked = None;
    ui.spacing_mut().item_spacing = Vec2::splat(4.0);
    for row in [
        [RetakeComponent::All, RetakeComponent::Duration],
        [RetakeComponent::Pitch, RetakeComponent::Timbre],
    ] {
        ui.horizontal(|ui| {
            for component in row {
                let reason = if component == RetakeComponent::Duration {
                    duration_unavailable
                } else if component == RetakeComponent::Pitch {
                    pitch_unavailable
                } else {
                    None
                };
                let response = ui
                    .add_enabled_ui(reason.is_none(), |ui| button(ui, width, component))
                    .inner;
                if response.clicked() {
                    clicked = Some(component);
                } else if let Some(reason) = reason {
                    response.on_disabled_hover_text(crate::i18n::message(reason));
                }
            }
        });
    }
    clicked
}

fn button(ui: &mut Ui, width: f32, component: RetakeComponent) -> Response {
    let enabled = ui.is_enabled();
    let label = match component {
        RetakeComponent::All | RetakeComponent::PitchAndTimbre => crate::i18n::t("All"),
        RetakeComponent::Duration => crate::i18n::t("Timing"),
        RetakeComponent::Pitch => crate::i18n::t("Pitch"),
        RetakeComponent::Timbre => crate::i18n::t("Timbre"),
    };
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, 88.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    let hovered = response.hovered() && enabled;
    ui.painter().rect(
        rect,
        3,
        if response.is_pointer_button_down_on() {
            BUTTON_ACTIVE()
        } else if hovered {
            BUTTON_HOVER()
        } else {
            BORDER()
        },
        Stroke::new(0.6, BUTTON()),
        StrokeKind::Inside,
    );
    let ink = if enabled { TEXT() } else { MUTED() };
    let center = pos2(rect.center().x, rect.top() + 36.0);
    let icon = match component {
        RetakeComponent::All | RetakeComponent::PitchAndTimbre => Icon::RetakeAll,
        RetakeComponent::Duration => Icon::RetakeTiming,
        RetakeComponent::Pitch => Icon::RetakePitch,
        RetakeComponent::Timbre => Icon::RetakeTimbre,
    };
    icon.paint(ui, Rect::from_center_size(center, Vec2::splat(28.)), ink);
    ui.painter().text(
        pos2(center.x, rect.top() + 70.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.0),
        ink,
    );
    response.on_hover_text(crate::lformat!("Retake {label}"))
}
