use super::{
    super::{family_name, language_name, text, weak},
    feedback,
};
use crate::{app::App, synthesis::voice::VoiceCatalogEntry};
use eframe::egui::*;

pub(super) fn show(app: &App, ui: &mut Ui, entry: &VoiceCatalogEntry, expand: bool) -> bool {
    ui.spacing_mut().item_spacing.y = 10.0;
    let selection = entry.selection();
    if entry.incompatible_model().is_some() {
        super::super::error_label(ui, "The model file is invalid or unsupported.");
    } else if let Some(reason) = entry.availability.reason() {
        super::super::error_label(ui, reason);
    }
    let retry = feedback::status(app, ui, &selection);
    if let Some(range) = &entry.pitch_range {
        weak(ui, crate::lformat!("推荐音域  {range}"));
    }
    if let Some(config) = app.synthesis.inventory(&selection).and_then(|voice| voice.configuration.as_ref()) {
        text(
            ui,
            crate::lformat!(
                "支持语言：{}",
                config.supported_languages.iter().map(|s| language_name(s)).collect::<Vec<_>>().join("、")
            ),
        );
        if !config.styles.is_empty() {
            text(ui, crate::lformat!("唱法：{}", config.styles.join(" · ")));
        }
        if !config.speakers.is_empty() {
            text(ui, crate::lformat!("合唱：{} 位成员", config.speakers.len()));
        }
    }
    CollapsingHeader::new(crate::i18n::t("Diagnostics"))
        .id_salt(("voice-diagnostics", entry.revision))
        .open(expand.then_some(true))
        .show(ui, |ui| {
            text(ui, crate::lformat!("声库类型：{}", family_name(entry)));
            if let Some(reason) = entry.incompatible_model() {
                super::super::error_label(ui, reason);
            }
            feedback::diagnostics(app, ui, entry);
        });
    retry
}
