use crate::{app::App, editor::tuning::Scope, model::tuning::Tuning, ui::modify_dialogs};
use std::io::Read;

const MAX_TUNING_BYTES: u64 = 1024 * 1024;

pub fn import(app: &mut App) {
    match choose(&app.editor.tuning().cloned().unwrap_or_default()) {
        Ok(Some(tuning)) => {
            let tuning = remember(&mut app.preferences.custom_tunings, tuning);
            let scope = active_scope(app);
            modify_dialogs::open_scale(app, scope, tuning);
        }
        Ok(None) => {}
        Err(error) => app.error = Some(error),
    }
}

pub(super) fn active_scope(app: &App) -> Scope {
    let track = app.editor.current_track();
    if track.tuning.is_some() || track.bypass_tuning {
        Scope::Track
    } else {
        Scope::Project
    }
}

pub(super) fn remember(presets: &mut Vec<Tuning>, mut tuning: Tuning) -> Tuning {
    let name = tuning.name.clone();
    let mut suffix = 2;
    while let Some(existing) = presets.iter().find(|preset| preset.name == tuning.name) {
        if *existing == tuning {
            return existing.clone();
        }
        tuning.name = format!("{name} ({suffix})");
        suffix += 1;
    }
    presets.push(tuning.clone());
    tuning
}

pub(super) fn choose(current: &Tuning) -> Result<Option<Tuning>, String> {
    let Some(path) = rfd::FileDialog::new()
        .add_filter(crate::i18n::t("Tuning Files"), &["scl", "kbm", "syx"])
        .pick_file()
    else {
        return Ok(None);
    };
    let file = std::fs::File::open(&path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX_TUNING_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_TUNING_BYTES {
        return Err("Tuning file exceeds 1 MiB".into());
    }
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let tuning = if extension == "syx" {
        crate::midi::tuning::read_mts(&bytes)?
    } else {
        let text = std::str::from_utf8(&bytes)
            .map_err(|error| error.to_string())?
            .trim_start_matches('\u{feff}');
        match extension.as_str() {
            "scl" => Tuning::scl(text)?,
            "kbm" => current.clone().with_kbm(text)?,
            _ => return Err("Choose a Scala scale, keyboard mapping or MIDI tuning file".into()),
        }
    };
    Ok(Some(tuning))
}

pub fn export_mpe(app: &mut App) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("MIDI", &["mid"])
        .save_file()
    else {
        return;
    };
    match crate::midi::export::encode_tuned(&app.editor.project, true)
        .and_then(|data| crate::storage::atomic_write(&path, &data))
    {
        Ok(()) => {}
        Err(error) => app.error = Some(error),
    }
}
