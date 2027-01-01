use crate::{
    model::RetakeComponent,
    ui::{icons::Icon, retakes},
};
use eframe::egui::*;

pub(super) fn show(ui: &mut Ui, duration_unavailable: Option<&str>) -> Option<RetakeComponent> {
    let width = ((ui.available_width() - 4.0) * 0.5).max(1.0);
    let mut clicked = None;
    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
    for row in [
        [RetakeComponent::All, RetakeComponent::Duration],
        [RetakeComponent::Pitch, RetakeComponent::Timbre],
    ] {
        ui.horizontal(|ui| {
            for component in row {
                let reason = if component == RetakeComponent::Duration {
                    duration_unavailable
                } else {
                    None
                };
                let response = ui
                    .add_enabled_ui(reason.is_none(), |ui| button(ui, width, component))
                    .inner;
                if response.clicked() {
                    clicked = Some(component);
                } else if let Some(reason) = reason {
                    response.on_disabled_hover_text(crate::i18n::message(&reason));
                }
            }
        });
    }
    clicked
}

fn button(ui: &mut Ui, width: f32, component: RetakeComponent) -> Response {
    let (label, icon) = match component {
        RetakeComponent::All | RetakeComponent::PitchAndTimbre => ("全部", Icon::RetakeAll),
        RetakeComponent::Duration => ("时值", Icon::RetakeTiming),
        RetakeComponent::Pitch => ("音高", Icon::RetakePitch),
        RetakeComponent::Timbre => ("音色", Icon::RetakeTimbre),
    };
    let label = crate::i18n::t(label);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 88.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    retakes::card_surface(ui, &response, rect, CornerRadius::same(3), false);
    let ink = retakes::card_ink(false);
    icon.paint(
        ui,
        Rect::from_center_size(pos2(rect.center().x, rect.top() + 36.0), Vec2::splat(28.0)),
        ink,
    );
    ui.painter().text(
        pos2(rect.center().x, rect.top() + 70.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.0),
        ink,
    );
    response.on_hover_text(crate::lformat!("重录{label}采样"))
}
