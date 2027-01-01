use crate::{
    app::App,
    i18n::t,
    synthesis::settings::{PhonemeData, PhonemeSource, VoiceSelection},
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

pub(super) fn settings(app: &mut App, ui: &mut Ui) {
    let default = t("Custom Phoneme Data");
    paths::section(ui, default);
    let data = &app.synthesis.library.settings.phoneme_data;
    let mut update = None;
    ui.horizontal_wrapped(|ui| {
        if let Some(path) = paths::add_folder(ui) {
            let mut title = default.to_owned();
            let mut n = 2;
            while !available(data, &title, None) {
                title = format!("{default} {n}");
                n += 1;
            }
            update.get_or_insert_with(|| data.clone()).add(title, path);
        }
    });
    for entry in &data.custom {
        ui.push_id(entry.id, |ui| {
            let id = ui.id().with("dictionary-name");
            let mut title = ui.data_mut(|d| d.remove_temp::<String>(id)).unwrap_or_else(|| entry.title.clone());
            let (response, event) = paths::named_folder(ui, &mut title, &entry.path);
            if response.has_focus() {
                ui.data_mut(|d| d.insert_temp(id, title.clone()));
            }
            let title = title.trim();
            let changed = !title.is_empty() && title != entry.title;
            let valid = !changed || available(update.as_ref().unwrap_or(data), title, Some(entry.id));
            if !valid {
                super::error_label(ui, t("Dictionary name in use"));
            }
            let rename = changed && valid && response.lost_focus() && !ui.input(|i| i.key_pressed(Key::Escape));
            if matches!(event, Some(paths::Edit::Clear)) {
                update.get_or_insert_with(|| data.clone()).remove(entry.id);
                return;
            }
            let path = event.and_then(|_| paths::choose_folder(Some(&entry.path)));
            if (rename || path.is_some())
                && let Some(row) =
                    update.get_or_insert_with(|| data.clone()).custom.iter_mut().find(|r| r.id == entry.id)
            {
                if rename {
                    row.title = title.to_owned();
                }
                if let Some(folder) = path {
                    row.path = folder;
                }
            }
        });
    }
    if let Some(next) = update {
        app.synthesis.replace_phoneme_data(next);
    }
}

fn available(data: &PhonemeData, name: &str, editing: Option<u64>) -> bool {
    !name.eq_ignore_ascii_case(t("Automatic"))
        && !data
            .sources()
            .filter(|s| Some(*s) != editing.map(PhonemeSource::Custom))
            .any(|s| data.name(s).is_some_and(|old| old.eq_ignore_ascii_case(name)))
}

pub(in crate::ui) fn choice(app: &mut App, ui: &mut Ui, voice: &VoiceSelection) {
    let settings = &app.synthesis.library.settings;
    let data = &settings.phoneme_data;
    let Some(entry) = app.synthesis.library.entry(voice) else { return };
    let Some(family) = entry.family else { return };
    let default = settings.default_phonemes(&voice.database_id, family, voice.revision);
    let automatic =
        default.map_or_else(|| t("尚未指定").to_owned(), |v| format!("{} · {}", t("Automatic"), v.label()));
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
                let Some(path) = data.path(source) else { continue };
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
