use crate::{app::App, synthesis::settings::VoiceSelection, ui::resource_manager::key_field};
use eframe::egui::*;

pub(super) fn settings(app: &mut App, ui: &mut Ui) {
    let settings = &app.synthesis.library.settings;
    crate::ui::resource_manager::paths::section(ui, crate::i18n::t("DURATION_MODEL_KEY_R3"));
    if let Some((enabled, value)) = key_field::edit(
        ui,
        "voice-global",
        "覆盖 DUR key",
        settings.duration_key_override_enabled,
        settings.duration_key_override_value,
    ) {
        app.synthesis.set_duration_key_override(enabled, value);
    }
}

pub(super) fn voice_settings(app: &mut App, ui: &mut Ui, selection: VoiceSelection) {
    let (enabled, value) = app
        .synthesis
        .library
        .settings
        .voice_duration_key_override(&selection)
        .map_or((false, 0), |entry| (entry.enabled, entry.value));
    if let Some((enabled, value)) = key_field::edit(
        ui,
        (&selection.database_id, selection.revision),
        "覆盖此版本 DUR key",
        enabled,
        value,
    ) {
        app.synthesis.set_voice_duration_key_override(selection, enabled, value);
    }
}
