use super::{App, MidiImportMode};
use eframe::egui::Context;

impl App {
    pub(super) fn project_import_choice_dialog(&mut self, ctx: &Context) {
        if self.project_import_choice.is_none() {
            return;
        }
        let Some(choice) = crate::ui::prompt::project_import(ctx) else {
            return;
        };
        let Some(path) = self.project_import_choice.take() else {
            return;
        };
        match choice {
            crate::ui::prompt::ImportChoice::Cancel => {}
            crate::ui::prompt::ImportChoice::NewProject => {
                self.import_project_path(path, MidiImportMode::NewProject, ctx);
            }
            crate::ui::prompt::ImportChoice::NewTracks => {
                self.import_project_path(path, MidiImportMode::Tracks, ctx);
            }
        }
    }
}
