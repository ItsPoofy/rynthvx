use crate::{
    app::App,
    i18n::{message, t},
    ui::resource_manager::paths,
};
use eframe::egui::{Button, Color32, Ui};
use std::path::{Path, PathBuf};

fn choose(folder: bool, current: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new();
    if let Some(dir) = current.and_then(|p| if folder { Some(p) } else { p.parent() }) {
        dialog = dialog.set_directory(dir);
    }
    if folder {
        dialog.pick_folder()
    } else {
        dialog.add_filter("RNNI", &["rnni"]).pick_file()
    }
}

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    paths::section(ui, t("Pronunciation models"));
    if let Some(path) = paths::folder(ui, t("Target clf-data2 folder"), app.synthesis.library.dictionary_target())
        && let Err(error) = app.synthesis.set_dictionary_target(path)
    {
        app.error = Some(error);
    }
    let mut change = None;
    ui.horizontal_wrapped(|ui| {
        for (folder, label) in [(false, "Add File…"), (true, "Add Folder...")] {
            if ui.button(t(label)).clicked()
                && let Some(path) = choose(folder, None)
            {
                change = Some((None, Some(path)));
            }
        }
        if ui
            .add_enabled(
                !app.synthesis.library.scanning_dictionaries(),
                Button::new(t("Rescan")),
            )
            .clicked()
        {
            app.synthesis.rescan_dictionaries();
        }
    });
    match app.synthesis.library.dictionary_sources() {
        Ok(sources) => for path in sources {
            match paths::location(ui,"",Some(path),false) {
                Some(paths::Edit::Browse)=>{
                    let folder=!path.extension().is_some_and(|e|e.eq_ignore_ascii_case("rnni"));
                    if let Some(new)=choose(folder,Some(path)) {
                        change=Some((Some(path.clone()),Some(new)));
                    }
                }
                Some(paths::Edit::Clear)=>change=Some((Some(path.clone()),None)),
                None=>{}
            }
        }
        Err(e)=>{ui.colored_label(Color32::LIGHT_RED,message(e));}
    }
    if let Some((remove, add)) = change
        && let Err(error) = app
            .synthesis
            .set_dictionary_source(remove.as_deref(), add.as_deref())
    {
        app.error = Some(error);
    }
    if app.synthesis.library.scanning_dictionaries() {
        ui.spinner();
    }
    for error in app.synthesis.library.dictionary_errors() {
        ui.colored_label(Color32::LIGHT_RED, message(error));
    }
    for model in app.synthesis.library.dictionary_models() {
        ui.push_id(&model.id, |ui| {
            ui.collapsing(model.label(), |ui| {
                crate::ui::voice_library::path_label(ui, Some(&model.path));
                if !model.has_target() {
                    ui.weak(t("No matching clf-data2 target dictionary"));
                }
                let languages: Vec<_> = model.required_languages().map(|l|t(l.label())).collect();
                ui.weak(format!("{} · {}",t("Required voice languages"),languages.join(" · ")));
            });
        });
    }
}
