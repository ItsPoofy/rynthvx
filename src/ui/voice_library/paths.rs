use std::path::Path;

use super::{error_label, weak};
use crate::{app::App, i18n::t, synthesis::settings::PhonemeVersion, ui::resource_manager::paths};
use eframe::egui::*;

pub fn settings(app: &mut App, ui: &mut Ui) {
    let settings = &app.synthesis.library.settings;
    let mut roots: Vec<_> = settings
        .database_roots()
        .filter(|(kind, _)| *kind != "R2 AI Flat")
        .map(|(_, p)| p.to_owned())
        .collect();
    let scan = !app.synthesis.library.is_scanning() && settings.has_databases();
    let (changed, rescan) = paths::folders(ui, t("Voicebank folders"), &mut roots, false, scan);
    if changed {
        app.synthesis.set_voice_sources(roots);
    }
    if rescan {
        app.synthesis.rescan_voices();
    }
    paths::section(ui, "R2 AI Flat");
    for models in [false, true] {
        let settings = &app.synthesis.library.settings;
        let label = t(if models { "R2_FLAT_MODELS" } else { "R2_FLAT_DATABASES" });
        let selected = if models { &settings.r2_ai_flat_models } else { &settings.r2_ai_flat_databases };
        if let Some(path) = paths::folder(ui, label, selected.as_deref()) {
            let (databases, model_root) = if models {
                (settings.r2_ai_flat_databases.clone(), path)
            } else {
                (path, settings.r2_ai_flat_models.clone())
            };
            app.synthesis.set_flat_directories(databases, model_root);
        }
    }
    paths::section(ui, t("PHONEME_DATA_BY_VERSION"));
    for version in PhonemeVersion::ALL.into_iter().rev().filter(|v| !PhonemeVersion::BETA.contains(v)) {
        phoneme_path(app, ui, version);
    }
    super::dictionaries::converter(app,ui,t("PHONE_CONVERSION"));
    CollapsingHeader::new(t("BETA_DICTIONARIES"))
        .id_salt("beta-phoneme-directories")
        .default_open(false)
        .show_unindented(ui, |ui| {
            for version in PhonemeVersion::BETA {
                phoneme_path(app, ui, version);
            }
        });
    super::dictionaries::settings(app, ui);
    super::duration_key::settings(app, ui);
    if let Some(error) = app.synthesis.library.settings_error() {
        error_label(ui, error);
    }
}

fn phoneme_path(app: &mut App, ui: &mut Ui, version: PhonemeVersion) {
    if let Some(path) =
        paths::folder(ui, version.label(), app.synthesis.library.settings.phoneme_data.get(version))
    {
        app.synthesis.set_phoneme_data(version, path);
    }
}

pub(super) fn choose_phoneme_data(app: &mut App, version: PhonemeVersion) {
    if let Some(path) = paths::choose_folder(app.synthesis.library.settings.phoneme_data.get(version)) {
        app.synthesis.set_phoneme_data(version, Some(path));
    }
}

pub(crate) fn path_label(ui: &mut Ui, path: Option<&Path>) {
    match path {
        Some(path) => {
            let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
            ui.add(Label::new(RichText::new(name).small().weak()).wrap())
                .on_hover_text(path.display().to_string());
        }
        None => weak(ui, crate::i18n::t("尚未指定")),
    }
}
