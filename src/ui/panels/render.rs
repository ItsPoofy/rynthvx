mod form;
mod tracks;
use super::controls::*;
use crate::{
    app::App,
    model::Extra,
    synthesis::{audio::AudioFileFormat, runtime::ExportRequest},
};
use eframe::egui::*;

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    let mut config = app.editor.project.render_config.clone();
    let instrument = app.editor.current_track().is_instrument();
    let export_clicked = form::show(app, ui, &mut config, instrument);
    let mut changed = Vec::new();
    section(ui, crate::i18n::t("音轨"), |ui| {
        changed = tracks::show(ui, &app.editor.project.tracks, &mut config, instrument);
    });
    section(ui, crate::i18n::t("格式"), |ui| {
        format_fields(
            ui,
            &mut config,
            app.editor.project.tracks.iter().any(|t| !t.is_instrument() && !t.is_instrumental()),
        );
    });
    if config != app.editor.project.render_config || !changed.is_empty() {
        app.editor.begin(crate::i18n::t("渲染设置"));
        app.editor.project.render_config = config;
        for (index, enabled) in changed {
            app.editor.project.tracks[index].extra.insert("renderEnabled".into(), enabled.into());
        }
        app.editor.finish();
    }
    if export_clicked {
        start_export(app);
    }
    ui.collapsing(crate::i18n::t("合成状态"), |ui| super::super::synthesis::render_status(app, ui));
}

fn format_fields(ui: &mut Ui, config: &mut Extra, voice: bool) {
    numeric(
        ui,
        config,
        "numChannels",
        crate::i18n::t("声道"),
        &[(1, crate::i18n::t("单声道")), (2, crate::i18n::t("立体声"))],
    );
    if voice || config.get("aspirationFormat").and_then(|v| v.as_str()).is_some_and(|v| v != "noAspiration")
    {
        render_choice(
            ui,
            config,
            "aspirationFormat",
            "气声输出",
            &[
                ("noAspiration", "Combined"),
                ("separateAspiration", "Separate files"),
                ("onlyMain", "Primary only"),
                ("onlyAspiration", "Aspiration only"),
            ],
        );
    }
    let current = config.get("audioFormat").and_then(serde_json::Value::as_str).unwrap_or("wav");
    let formats = AudioFileFormat::ALL.map(|format| (format.id(), format.label()));
    let mut format = current;
    ui.weak(crate::i18n::t("文件格式"));
    combo(ui, "audio-file-format", &mut format, &formats);
    let flac = format == "flac";
    let opus = format == "opus";
    let mp3 = format == "mp3";
    if format != current {
        let selected = format.to_owned();
        if flac && config.get("bitDepth").and_then(serde_json::Value::as_u64) == Some(32) {
            config.insert("bitDepth".into(), 24.into());
        }
        if opus || (mp3 && config.get("sampleRate").and_then(serde_json::Value::as_u64) == Some(96000)) {
            config.insert("sampleRate".into(), 48000.into());
        }
        config.insert("audioFormat".into(), selected.into());
    }
    let depths =
        [(16, crate::i18n::t("16 位")), (24, crate::i18n::t("24 位")), (32, crate::i18n::t("32 位浮点"))];
    numeric(ui, config, "bitDepth", crate::i18n::t("位深度"), if flac { &depths[..2] } else { &depths });
    let rates = [(44100, "44100 Hz"), (48000, "48000 Hz"), (96000, "96000 Hz")];
    numeric(
        ui,
        config,
        "sampleRate",
        crate::i18n::t("采样率"),
        if opus {
            &rates[1..2]
        } else if mp3 {
            &rates[..2]
        } else {
            &rates
        },
    );
    if voice || config.get("labExport").and_then(|v| v.as_str()).is_some_and(|v| v != "none") {
        render_choice(
            ui,
            config,
            "labExport",
            "Phoneme labels (.lab)",
            &[
                ("none", "无"),
                ("withAudio", "Audio + phoneme labels"),
                ("labelsOnly", "Phoneme labels only"),
            ],
        );
    }
}

fn start_export(app: &mut App) {
    let settings = &app.synthesis.library.settings;
    let detected = settings.audio_converter_auto.then(AudioFileFormat::detect_converter).flatten();
    let converter = if settings.audio_converter_auto { detected.as_deref() } else { settings.audio_converter.as_deref() };
    let request = match ExportRequest::from_project(
        &app.editor.project,
        app.path.as_deref(),
        converter,
    ) {
        Ok(request) => request,
        Err(message) => {
            app.synthesis.export_result = Some(Err(message));
            return;
        }
    };
    let existing: Vec<_> =
        request.paths().filter(|path| path.exists()).map(|path| path.display().to_string()).collect();
    if !existing.is_empty()
        && rfd::MessageDialog::new()
            .set_title(crate::i18n::t("覆盖音频文件"))
            .set_description(crate::lformat!("以下文件已存在，是否覆盖？\n{}", existing.join("\n")))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            != rfd::MessageDialogResult::Yes
    {
        return;
    }
    app.synthesis.export_project(request, app.editor.revision);
}

fn render_choice(ui: &mut Ui, config: &mut Extra, field: &str, label: &str, choices: &[(&str, &str)]) {
    ui.weak(crate::i18n::t(label));
    let current = match config.get(field) {
        None => choices[0].0,
        Some(value) => value.as_str().unwrap_or(""),
    };
    let options: Vec<_> = choices.iter().map(|&(key, title)| (key, crate::i18n::t(title))).collect();
    let mut selection = current;
    combo(ui, field, &mut selection, &options);
    if selection != current {
        config.insert(field.into(), selection.to_owned().into());
    }
}

fn numeric(ui: &mut Ui, config: &mut Extra, key: &str, label: &str, values: &[(u64, &str)]) {
    ui.weak(label);
    let mut value = config.get(key).and_then(serde_json::Value::as_u64).unwrap_or(values[0].0);
    let before = value;
    combo(ui, key, &mut value, values);
    if value != before {
        config.insert(key.into(), value.into());
    }
}
