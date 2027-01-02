use crate::{
    app::App,
    i18n::t,
    synthesis::settings::{PhonemeSource, VoiceSelection},
    ui::resource_manager::paths,
};
use eframe::egui::*;

pub(in crate::ui) fn converter(app: &mut App, ui: &mut Ui, label: &str) {
    let path = app.synthesis.library.settings.phone_conversion.as_deref();
    match paths::location(ui, label, path, false) {
        Some(paths::Edit::Browse) => {
            let mut picker = rfd::FileDialog::new().add_filter("BIN", &["bin"]);
            if let Some(dir) = path.and_then(std::path::Path::parent) {
                picker = picker.set_directory(dir);
            }
            if let Some(file) = picker.pick_file() {
                app.synthesis.set_phone_conversion(Some(file));
            }
        }
        Some(paths::Edit::Clear) => app.synthesis.set_phone_conversion(None),
        None => {}
    }
}

pub(in crate::ui) fn choice(app: &mut App, ui: &mut Ui, voice: &VoiceSelection) {
    let settings = &app.synthesis.library.settings;
    let data = &settings.phoneme_data;
    let Some(entry) = app.synthesis.library.entry(voice) else {
        return;
    };
    let Some(family) = entry.family else { return };
    let default = settings.default_phonemes(&voice.database_id, family, voice.revision);
    let automatic = default.map_or_else(
        || t("Not specified").to_owned(),
        |v| format!("{} · {}", t("Automatic"), v.label()),
    );
    let original = data.selected(&voice.database_id, voice.revision);
    let mut chosen = original;
    let label = chosen.and_then(|s| data.name(s)).unwrap_or(&automatic);
    ui.label(t("Phoneme data"));
    ComboBox::from_id_salt(("voice-phonemes", &voice.database_id, voice.revision))
        .selected_text(label)
        .width(ui.available_width().min(366.))
        .wrap()
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut chosen, None, &automatic);
            let mut custom = false;
            for source in data.sources() {
                let Some(path) = data.path(source) else {
                    continue;
                };
                if !custom && matches!(source, PhonemeSource::Custom(_)) {
                    custom = true;
                    ui.separator();
                }
                if let Some(name) = data.name(source) {
                    ui.selectable_value(&mut chosen, Some(source), name)
                        .on_hover_text(path.display().to_string());
                }
            }
        });
    let needs_converter = settings.converts_phones(&voice.database_id, family, voice.revision);
    if chosen != original {
        let mut next = data.clone();
        next.select(voice.clone(), chosen);
        app.synthesis.replace_phoneme_data(next);
    } else if needs_converter {
        converter(app, ui, t("PHONE_CONVERSION"));
    }
}
