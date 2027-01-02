use super::widgets::{button_width, row_sized, section};
use crate::app::App;
use eframe::egui::*;

pub(super) fn rocoflex(app: &mut App, ui: &mut Ui) {
    section(ui, "Rocoflex");
    let status = crate::ui::rocoflex::status(app).to_owned();
    let browse = crate::i18n::t("ROCOFLEX_BROWSE");
    let unload = crate::i18n::t("ROCOFLEX_UNLOAD");
    let status_width = ui
        .painter()
        .layout_no_wrap(
            status.clone(),
            TextStyle::Body.resolve(ui.style()),
            crate::ui::theme::TEXT(),
        )
        .size()
        .x
        .ceil()
        + 2.0;
    let controls_width = status_width
        + button_width(ui, browse)
        + button_width(ui, unload)
        + 2.0 * ui.spacing().item_spacing.x;
    row_sized(
        ui,
        crate::i18n::t("ROCOFLEX_EXECUTABLE"),
        None,
        controls_width.min(ui.available_width()),
        |ui| {
            if ui.button(crate::i18n::t("ROCOFLEX_BROWSE")).clicked() {
                crate::ui::rocoflex::choose_executable(app, ui.ctx());
            }
            if ui
                .add_enabled(
                    crate::ui::rocoflex::can_unload(app),
                    Button::new(crate::i18n::t("ROCOFLEX_UNLOAD")),
                )
                .clicked()
            {
                crate::ui::rocoflex::unload(app, ui.ctx());
            }
            ui.add(Label::new(status.clone()).truncate())
                .on_hover_text(status);
            None
        },
    );
    if super::search::last_visible(ui)
        && let Some(error) = crate::ui::rocoflex::diagnostic(app)
    {
        ui.label(RichText::new(crate::i18n::message(error)).color(crate::ui::theme::MUTED()));
    }
}

pub(super) fn audio_converter(app: &mut App, ui: &mut Ui) {
    let choose = crate::i18n::t("Choose File\u{2026}");
    let automatic = crate::i18n::t("Find Automatically");
    let controls_width =
        button_width(ui, choose) + button_width(ui, automatic) + ui.spacing().item_spacing.x;
    row_sized(
        ui,
        crate::i18n::t("Audio Converter (FFmpeg)"),
        None,
        controls_width,
        |ui| {
            if ui.button(automatic).clicked() {
                app.synthesis.set_audio_converter(None, true);
            }
            if ui.button(choose).clicked()
                && let Some(path) = rfd::FileDialog::new().set_title("FFmpeg").pick_file()
            {
                app.synthesis.set_audio_converter(Some(path), false);
            }
            None
        },
    );
    let configured = &app.synthesis.library.settings.audio_converter;
    let detected = if configured.is_none() {
        crate::synthesis::audio::AudioFileFormat::detect_converter()
    } else {
        None
    };
    if super::search::last_visible(ui)
        && let Some(path) = configured.as_ref().or(detected.as_ref())
    {
        ui.add(Label::new(path.display().to_string()).wrap());
    }
}
