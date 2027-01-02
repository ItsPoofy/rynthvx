use super::layout::{FolderRow, RowAction, folder_row, section, text_button};
use crate::synthesis::settings::{PhonemeData, PhonemeSource};
use crate::{app::App, i18n::t, synthesis::settings::DetectedPhonemeData};
use eframe::egui::*;

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    let mut add = false;
    let open = section(ui, "phoneme-data", t("Phoneme Data"), true, |ui| {
        add = text_button(ui, t("+ Add Folder"), true);
    });
    let mut sources = app.synthesis.library.settings.phoneme_sources.clone();
    let mut changed = false;
    if add && let Some(path) = super::pick_folder(None) {
        sources.push(path);
        changed = true;
    }
    if open {
        let default = super::default_folder(app, ui, crate::synthesis::install::phonemes_root());
        let mut remove = None;
        for (index, source) in sources.iter_mut().enumerate() {
            if default.as_deref() == Some(source.as_path()) {
                continue;
            }
            let chips: Vec<&'static str> = DetectedPhonemeData::detect(source.as_path())
                .into_iter()
                .map(DetectedPhonemeData::label)
                .collect();
            let row = FolderRow {
                chips: &chips,
                warning: chips.is_empty().then_some("No phoneme data found"),
                ..FolderRow::new(source.as_path())
            };
            match folder_row(ui, row) {
                Some(RowAction::Show) => super::reveal(app, source.as_path()),
                Some(RowAction::Change) => {
                    if let Some(path) = super::pick_folder(Some(source.as_path())) {
                        *source = path;
                        changed = true;
                    }
                }
                Some(RowAction::Remove) => remove = Some(index),
                None => {}
            }
        }
        if let Some(index) = remove {
            sources.remove(index);
            changed = true;
        }
    }
    if changed {
        app.synthesis.set_phoneme_sources(sources);
    }
}

pub(super) fn custom(app: &mut App, ui: &mut Ui) {
    let default = t("Custom Phoneme Data");
    let mut add = false;
    let open = section(ui, "custom-phonemes", default, true, |ui| {
        add = text_button(ui, t("+ Add Folder"), true);
    });
    let data = &app.synthesis.library.settings.phoneme_data;
    let mut update = None;
    if add && let Some(path) = super::pick_folder(None) {
        let mut title = default.to_owned();
        let mut n = 2;
        while !available(data, &title, None) {
            title = format!("{default} {n}");
            n += 1;
        }
        update.get_or_insert_with(|| data.clone()).add(title, path);
    }
    if open {
        for entry in &data.custom {
            ui.push_id(entry.id, |ui| {
                let id = ui.id().with("dictionary-name");
                let mut title = ui
                    .data_mut(|d| d.remove_temp::<String>(id))
                    .unwrap_or_else(|| entry.title.clone());
                let response = ui.add_sized(
                    vec2(ui.available_width(), 28.0),
                    crate::ui::text_field(&mut title)
                        .char_limit(96)
                        .hint_text(default),
                );
                if response.gained_focus()
                    && let Some(mut state) = TextEdit::load_state(ui.ctx(), response.id)
                {
                    state.cursor.set_char_range(Some(text::CCursorRange::two(
                        text::CCursor::new(0),
                        text::CCursor::new(title.chars().count()),
                    )));
                    state.store(ui.ctx(), response.id);
                }
                let event = folder_row(ui, FolderRow::new(&entry.path));
                if response.has_focus() {
                    ui.data_mut(|d| d.insert_temp(id, title.clone()));
                }
                let title = title.trim();
                let changed = !title.is_empty() && title != entry.title;
                let valid =
                    !changed || available(update.as_ref().unwrap_or(data), title, Some(entry.id));
                if !valid {
                    crate::ui::resource_manager::error_label(ui, t("Dictionary name in use"));
                }
                let rename = changed
                    && valid
                    && response.lost_focus()
                    && !ui.input(|i| i.key_pressed(Key::Escape));
                if matches!(event, Some(RowAction::Remove)) {
                    update.get_or_insert_with(|| data.clone()).remove(entry.id);
                    return;
                }
                let path = match event {
                    Some(RowAction::Show) => {
                        if let Err(error) = rynthvx::platform::open_in_file_manager(&entry.path) {
                            app.error = Some(error);
                        }
                        None
                    }
                    Some(RowAction::Change) => super::pick_folder(Some(&entry.path)),
                    _ => None,
                };
                if (rename || path.is_some())
                    && let Some(row) = update
                        .get_or_insert_with(|| data.clone())
                        .custom
                        .iter_mut()
                        .find(|r| r.id == entry.id)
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
            .any(|s| {
                data.name(s)
                    .is_some_and(|old| old.eq_ignore_ascii_case(name))
            })
}
