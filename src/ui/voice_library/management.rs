mod details;
mod feedback;
use crate::{
    app::App,
    synthesis::{settings::PhonemeVersion, voice::VoiceCatalogEntry},
};
use eframe::egui::*;

pub(in crate::ui) fn artwork(ui: &Ui, rect: Rect, entry: &VoiceCatalogEntry) {
    super::artwork::paint(ui, rect, entry.icon.as_ref());
}

pub(in crate::ui) fn choose_phonemes(app: &mut App, version: PhonemeVersion) {
    super::paths::choose_phoneme_data(app, version);
}

pub(in crate::ui) fn details(app: &App, ui: &mut Ui, entry: &VoiceCatalogEntry, expand: bool) -> bool {
    details::show(app, ui, entry, expand)
}

pub(in crate::ui) fn version(app: &mut App, ui: &mut Ui, key: crate::synthesis::settings::VoiceSelection) {
    super::duration_key::voice_settings(app, ui, key);
}
