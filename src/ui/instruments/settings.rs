use crate::{
    app::App,
    synthesis::instruments::{InstrumentKeyOverride, InstrumentSettings},
    ui::resource_manager::{key_field, paths},
};
use eframe::egui::*;

pub fn show(app: &mut App, ui: &mut Ui) {
    app.synthesis.instruments.ensure_scan(ui.ctx());
    let mut settings = app.synthesis.library.settings.instruments.clone();
    let before = settings.clone();
    let mut roots = settings.roots();
    let scan = !app.synthesis.instruments.is_scanning() && !roots.is_empty();
    let (changed, rescan) = paths::folders(
        ui,
        crate::i18n::t("Instrument folders"),
        &mut roots,
        false,
        scan,
    );
    if changed {
        settings.sources = roots;
    }
    if rescan {
        app.synthesis.rescan_instruments();
    }
    let room = crate::i18n::t("Room pack file");
    paths::section(ui, room);
    match paths::location(ui, "", settings.room_pack.as_deref(), false) {
        Some(paths::Edit::Browse) => {
            let mut dialog = rfd::FileDialog::new().add_filter(room, &["drirpack"]);
            if let Some(parent) = settings.room_pack.as_deref().and_then(|p| p.parent()) {
                dialog = dialog.set_directory(parent);
            }
            if let Some(path) = dialog.pick_file() {
                match crate::synthesis::instruments::rooms::load(&path) {
                    Ok(_) => settings.room_pack = Some(path),
                    Err(e) => app.error = Some(e),
                }
            }
        }
        Some(paths::Edit::Clear) => settings.room_pack = None,
        None => {}
    }
    ui.add_space(8.);
    if let Some((enabled, value)) = key_field::edit(
        ui,
        "instrument-global",
        "Override auxiliary key",
        settings.key_override_enabled,
        settings.key_override_value,
    ) {
        settings.key_override_enabled = enabled;
        settings.key_override_value = value;
    }
    if settings != before {
        app.synthesis.set_instrument_settings(settings);
    }
    if let Some(error) = &app.synthesis.instruments.scan_error {
        ui.colored_label(Color32::LIGHT_RED, crate::i18n::message(error));
    }
    if app.synthesis.instruments.is_scanning() {
        ui.spinner();
    }
}
pub(super) fn version(app: &mut App, ui: &mut Ui, selection: &crate::model::InstrumentSelection) {
    let settings = &app.synthesis.library.settings.instruments;
    let index = settings.overrides.iter().position(|o| o.instrument == *selection);
    let (enabled, value) = index.map_or((false, 0), |i| {
        let data = &settings.overrides[i];
        (data.enabled, data.value)
    });
    if let Some((enabled, value)) = key_field::edit(
        ui,
        (&selection.database_id, selection.revision),
        "Override this version's auxiliary key",
        enabled,
        value,
    ) {
        let mut settings: InstrumentSettings = settings.clone();
        let data = InstrumentKeyOverride { instrument: selection.clone(), enabled, value };
        if let Some(i) = index {
            settings.overrides[i] = data;
        } else {
            settings.overrides.push(data);
        }
        app.synthesis.set_instrument_settings(settings);
    }
}
