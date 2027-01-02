use crate::{app::App, synthesis::voice::VoiceArtwork};
use eframe::egui::*;
use std::path::Path;

fn cache_key(voice: &str, path: &Path) -> Id {
    Id::new(("custom-character-image", voice, path))
}

fn read(path: &Path) -> Result<VoiceArtwork, String> {
    let artwork = VoiceArtwork::from_file(path.to_owned()).map_err(|error| error.to_string())?;
    let bytes = match &artwork {
        VoiceArtwork::File { bytes, .. } | VoiceArtwork::Embedded { bytes, .. } => bytes,
    };
    image::load_from_memory(bytes).map_err(|error| error.to_string())?;
    Ok(artwork)
}

fn forget(ctx: &Context, voice: &str, path: &Path) {
    let cached = ctx.data_mut(|data| {
        let key = cache_key(voice, path);
        let cached = data.get_temp::<Result<VoiceArtwork, String>>(key);
        data.remove::<Result<VoiceArtwork, String>>(key);
        cached
    });
    if let Some(Ok(artwork)) = cached {
        let uri = match &artwork {
            VoiceArtwork::File { uri, .. } | VoiceArtwork::Embedded { uri, .. } => uri,
        };
        ctx.forget_image(uri);
    }
}

pub(crate) fn selected(
    app: &App,
    ctx: &Context,
    voice: &str,
) -> Option<Result<VoiceArtwork, String>> {
    let path = app.preferences.voice_character_images.get(voice)?;
    let key = cache_key(voice, path);
    if let Some(cached) = ctx.data(|data| data.get_temp::<Result<VoiceArtwork, String>>(key)) {
        return Some(cached);
    }
    let result = read(path);
    ctx.data_mut(|data| data.insert_temp(key, result.clone()));
    Some(result)
}

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    let Some(voice) = app.voice_selection() else {
        ui.weak(crate::i18n::t(
            "Select a voice to change its character image.",
        ));
        return;
    };
    crate::ui::panels::controls::checkbox(
        ui,
        &mut app.preferences.display_background_image,
        crate::i18n::t("Show Character Image"),
    );
    let path = app
        .preferences
        .voice_character_images
        .get(&voice.database_id)
        .cloned();
    if let Some(path) = &path {
        ui.add(Label::new(path.file_name().unwrap_or_default().to_string_lossy()).truncate())
            .on_hover_text(path.display().to_string());
    } else {
        ui.weak(crate::i18n::t("Voice Default"));
    }
    ui.horizontal(|ui| {
        if ui.button(crate::i18n::t("Change...")).clicked() {
            app.commit_lyric();
            if let Some(chosen) = rfd::FileDialog::new()
                .add_filter("PNG", &["png"])
                .pick_file()
            {
                match read(&chosen) {
                    Ok(artwork) => {
                        if let Some(previous) = &path {
                            forget(ui.ctx(), &voice.database_id, previous);
                        }
                        ui.ctx().data_mut(|data| {
                            data.insert_temp(
                                cache_key(&voice.database_id, &chosen),
                                Ok::<_, String>(artwork),
                            )
                        });
                        app.preferences
                            .voice_character_images
                            .insert(voice.database_id.clone(), chosen);
                    }
                    Err(error) => app.error = Some(error),
                }
            }
        }
        if ui
            .add_enabled(path.is_some(), Button::new(crate::i18n::t("Reset")))
            .clicked()
        {
            if let Some(previous) = &path {
                forget(ui.ctx(), &voice.database_id, previous);
            }
            app.preferences
                .voice_character_images
                .remove(&voice.database_id);
        }
    });
    if let Some(Err(error)) = selected(app, ui.ctx(), &voice.database_id) {
        ui.colored_label(Color32::LIGHT_RED, crate::i18n::message(&error));
    }
}
