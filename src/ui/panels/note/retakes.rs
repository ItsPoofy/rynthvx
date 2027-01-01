use crate::{app::App, model::RetakeComponent, ui::retakes};
use eframe::egui::*;

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    let reason = retakes::unavailable(app, RetakeComponent::All);
    let duration = if reason.is_none() { retakes::unavailable(app, RetakeComponent::Duration) } else { None };
    let buttons = ui.add_enabled_ui(reason.is_none(), |ui| super::retake_buttons::show(ui, duration));
    if let Some(reason) = reason {
        buttons.response.on_hover_text(reason);
    }
    if let Some(component) = buttons.inner {
        retakes::create(app, component);
    }
    ui.add_space((12.0 - ui.spacing().item_spacing.y).max(0.0));
    match app.editor.retake_selection() {
        Ok(Some(selection)) => retakes::selector(app, ui, &selection),
        Ok(None) => retakes::empty_selector(ui, false),
        Err(error) => {
            ui.weak(crate::i18n::message(&error));
        }
    }
}
