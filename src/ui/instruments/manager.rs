use crate::{app::App, i18n::t, synthesis::instruments::Entry, ui::resource_manager::error_label};
use eframe::egui::*;

pub(in crate::ui) fn artwork(ui: &Ui, rect: Rect, entry: Option<&Entry>) {
    super::selector::artwork(ui, rect, entry);
}

pub(in crate::ui) fn details(app: &App, ui: &mut Ui, entry: &Entry) {
    let data = &app.synthesis.instruments;
    let mut reasons = Vec::new();
    if entry.auxiliary.is_none() {
        reasons.push("Instrument auxiliary model is not installed in the selected version directory");
    }
    for item in data.catalog.unavailable.iter().filter(|e| e.selection == entry.selection) {
        reasons.extend(item.errors.iter().map(String::as_str));
    }
    if super::current(app).is_some_and(|e| e.selection == entry.selection) {
        reasons.extend(
            app.editor
                .current_track()
                .references()
                .filter_map(|r| data.errors.get(&r.id).map(String::as_str)),
        );
    }
    reasons.sort_unstable();
    reasons.dedup();
    for reason in reasons {
        error_label(ui, reason);
    }
    ui.collapsing(t("Diagnostics"), |ui| {
        ui.add(Label::new(entry.main.display().to_string()).wrap().selectable(true));
        if let Some(file) = &entry.auxiliary {
            ui.add(Label::new(file.display().to_string()).wrap().selectable(true));
        }
        if let Some([lo, hi]) = entry.pitch_range {
            ui.weak(format!("MIDI {lo}–{hi}"));
        }
    });
}

pub(in crate::ui) fn version(app: &mut App, ui: &mut Ui, key: &crate::model::InstrumentSelection) {
    super::settings::version(app, ui, key);
}
