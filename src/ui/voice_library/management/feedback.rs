use super::super::{error_label, text, weak};
use crate::{
    app::App,
    synthesis::{runtime::VoiceState, voice::VoiceCatalogEntry},
};
use eframe::egui::*;
pub(super) fn status(
    app: &App,
    ui: &mut Ui,
    selection: &crate::synthesis::settings::VoiceSelection,
) -> bool {
    if let Some(error) = app.synthesis.voice_error(selection) {
        error_label(ui, error);
        if matches!(app.synthesis.voice_state(selection),VoiceState::Failed(_))
            && ui.button(crate::i18n::t("重试加载")).clicked() {
            return true;
        }
    }
    false
}

pub(super) fn diagnostics(app: &App, ui: &mut Ui, entry: &VoiceCatalogEntry) {
    ui.add(Label::new(entry.directory.display().to_string()).selectable(true).wrap());
    if let Some(voice) = app.synthesis.inventory(&entry.selection()) {
        weak(
            ui,
            crate::lformat!(
                "{} 个文件 · {} 个资源 · {} 棵模块树 · {} 个张量",
                voice.files.len(),
                voice.resource_count,
                voice.graph_count,
                voice.tensor_count
            ),
        );
        if let Some(elapsed) = app.synthesis.load_elapsed(&entry.selection()) {
            weak(
                ui,
                crate::lformat!("加载耗时 {:.2} 秒", elapsed.as_secs_f64()),
            );
        }
    }
    let required = app.synthesis.library.settings.experiments.r2_vocoder
        && entry.family.is_some_and(|family| family.requires_identity());
    if required {
        let active = app.synthesis.inventory(&entry.selection()).and_then(|v| v.preparation()).is_some_and(|v| v.has_vocoder_override());
        text(ui, crate::i18n::t(if active { "VOCODER_OVERRIDE_ACTIVE" } else { "VOCODER_OVERRIDE_PENDING" }));
    }
}

