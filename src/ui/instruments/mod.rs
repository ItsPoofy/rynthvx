pub mod dynamics;
pub mod lanes;
mod effects;
mod ensemble;
pub(crate) use effects::room::{apply_link as link_room_settings,linked as room_settings_linked};
mod controls;
pub(super) mod inspector;
pub use inspector::inspector_header;
mod smart;
pub(crate) use smart::articulations as effective_articulations;
pub mod articulation;
pub mod bindings;
pub use articulation::toolbar as articulation_toolbar;
pub(super) mod manager;
mod mixer;
mod note;
pub mod rewrite;
mod panel;
mod selector;
mod settings;
pub mod visuals;
use crate::{
    app::App,
    ui::{icons::Icon, state::Column},
};
pub use effects::show as effects_panel;
pub use mixer::dialog as mixer_dialog;
pub use mixer::show as mixer_panel;
pub use note::show as note_panel;
pub use panel::show as track_panel;
pub use selector::{popup, waveform_picker};
pub use settings::show as settings;

pub fn label(column: Column) -> &'static str {
    crate::i18n::t(match column {
        Column::Voice => "Track",
        Column::Note => "Note",
        Column::Dictionary => "Mic Mixer",
        Column::Effects => "Effects",
        Column::Render => "Render",
        _ => return column.label(),
    })
}
pub fn icon(column: Column) -> Icon {
    match column {
        Column::Voice => Icon::Instrument,
        Column::Dictionary => Icon::MicMixer,
        Column::Effects => Icon::Effects,
        _ => column.icon(),
    }
}
pub(crate) fn current(app: &App) -> Option<&crate::synthesis::instruments::Entry> {
    app.synthesis
        .instruments
        .for_track(app.editor.current_track())
}

fn unavailable_versions(
    ui: &mut eframe::egui::Ui,
    instruments: &crate::synthesis::instruments::Instruments,
    database_id: &str,
) {
    let mut revisions = std::collections::HashSet::new();
    for failure in &instruments.catalog.unavailable {
        if failure.incompatible_model().is_none() && failure.selection.database_id == database_id
            && instruments.entry(&failure.selection).is_none()
            && revisions.insert(failure.selection.revision)
        {
            let label = format!("{} · {}", failure.selection.revision, crate::i18n::t("加载失败"));
            ui.add_enabled(false, eframe::egui::Button::selectable(false, label));
        }
    }
}
fn native_label(key: &str) -> &str {
    let value = crate::i18n::t(key);
    for prefix in ["Articulation_", "Technique_", "Mic_", "Reverb_", "Effects_"] {
        if let Some(value) = value.strip_prefix(prefix) {
            return value;
        }
    }
    value
}
