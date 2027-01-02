mod advanced;
mod instruments;
mod layout;
mod models;
mod phoneme;
mod voices;

use crate::{app::App, i18n::t};
use eframe::egui::*;
use std::path::{Path, PathBuf};

pub(super) fn title_actions(app: &mut App, ui: &mut Ui, available: Rect) {
    if !available.is_positive() {
        return;
    }
    let label = crate::i18n::t("Open Product Manager ↗");
    let text_width = ui
        .painter()
        .layout_no_wrap(
            label.to_owned(),
            TextStyle::Button.resolve(ui.style()),
            ui.visuals().text_color(),
        )
        .size()
        .x;
    let width = (text_width + 2.0 * ui.spacing().button_padding.x).min(available.width());
    let rect = Rect::from_center_size(
        pos2(available.right() - width * 0.5, available.center().y),
        vec2(width, 28.0),
    );
    if ui.put(rect, Button::new(label).truncate()).clicked() {
        app.voice_manager = true;
        app.settings = false;
    }
}

#[derive(Debug, Default, Clone, Copy, Hash, PartialEq, Eq)]
enum Section {
    #[default]
    Voices,
    Instruments,
    Pronunciation,
    Transcription,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::Voices => t("Voices"),
            Self::Instruments => t("Instruments"),
            Self::Pronunciation => t("Language Packs"),
            Self::Transcription => t("Audio to Notes"),
        }
    }
}

pub(super) fn select_tab(ctx: &Context, instruments: bool) {
    let tab = if instruments { Section::Instruments } else { Section::Voices };
    ctx.data_mut(|data| data.insert_temp(Id::new("resource-section"), tab));
}

fn tabs(ui: &mut Ui) -> Section {
    use crate::ui::theme::*;
    let id = Id::new("resource-section");
    let mut active = ui.data(|d| d.get_temp::<Section>(id)).unwrap_or_default();
    let tabs = [
        Section::Voices,
        Section::Instruments,
        Section::Pronunciation,
        Section::Transcription,
    ];
    let labels = tabs.map(|s| {
        ui.painter()
            .layout_no_wrap(s.title().into(), FontId::proportional(12.), TEXT())
    });
    let space = ui.available_width();
    if labels.iter().map(|l| l.size().x + 28.).sum::<f32>() <= space {
        let (rect, base) = ui.allocate_exact_size(vec2(space, 32.), Sense::hover());
        let mut x = rect.left();
        ui.painter()
            .hline(rect.x_range(), rect.bottom(), Stroke::new(1., DIVIDER()));
        for (tab, text) in tabs.into_iter().zip(labels) {
            let r = Rect::from_min_size(
                pos2(x, rect.top()),
                vec2(text.size().x + 28., rect.height()),
            );
            x = r.right();
            let res = ui
                .interact(r, base.id.with(tab), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if res.clicked() {
                active = tab
            }
            let selected = active == tab;
            res.widget_info(|| {
                WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, tab.title())
            });
            if res.hovered() || res.has_focus() {
                ui.painter().rect_filled(r.shrink(1.), 3, BUTTON_HOVER());
            }
            if selected {
                ui.painter()
                    .hline(r.x_range(), r.bottom() - 0.5, Stroke::new(2., accent(ui)));
            }
            let at = r.center() - text.size() * 0.5;
            ui.painter().galley_with_override_text_color(
                at,
                text,
                if selected { TEXT() } else { MUTED() },
            );
        }
    } else {
        dropdown("resource-category")
            .width(space)
            .selected_text(active.title())
            .show_ui(ui, |ui| {
                for tab in tabs {
                    ui.selectable_value(&mut active, tab, tab.title());
                }
            });
    }
    ui.data_mut(|d| d.insert_temp(id, active));
    active
}

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    use super::search::{active, group};
    if active(ui) {
        group(ui, &[t("Open Product Manager ↗")], |ui| {
            if ui.button(t("Open Product Manager ↗")).clicked() {
                app.voice_manager = true;
                app.settings = false;
            }
        });
    }
    let add = t("+ Add Folder");
    let rescan = t("Rescan");
    let selected = if active(ui) { None } else { Some(tabs(ui)) };
    if selected.is_none_or(|tab| tab == Section::Voices) {
        group(ui, &[t("Voices"), add, rescan, "voicebank"], |ui| {
            voices::show(app, ui)
        });
        group(ui, &[t("Phoneme Data"), add], |ui| phoneme::show(app, ui));
        group(ui, &[t("Custom Phoneme Data"), add], |ui| {
            phoneme::custom(app, ui);
        });
        group(
            ui,
            &[
                t("Advanced Overrides"),
                t("Phoneme Data per Version"),
                t("Conversion BIN"),
                t("Force Unified Phoneme Data for Legacy Voices"),
                t("DUR Key (R3)"),
                t("Auxiliary Key"),
            ],
            |ui| advanced::show(app, ui),
        );
    }
    if selected.is_none_or(|tab| tab == Section::Instruments) {
        group(
            ui,
            &[
                t("Instruments"),
                add,
                rescan,
                t("Room Pack"),
                t("Offline Performance (Experimental)"),
            ],
            |ui| instruments::show(app, ui),
        );
    }
    if selected.is_none_or(|tab| tab == Section::Pronunciation) {
        group(
            ui,
            &[
                t("Language Packs"),
                t("Pronunciation Models"),
                t("Target Dictionary Folder"),
                t("+ Add File"),
                add,
                rescan,
                "f0.dnni",
                "R2 STD",
                "Synthesizer V Studio Flat",
                "clf-data2",
            ],
            |ui| models::show(app, ui),
        );
    }
    if selected.is_none_or(|tab| tab == Section::Transcription) {
        group(
            ui,
            &[
                t("Audio to Notes"),
                t("Audio2Score Model Folder"),
                "audio2score.dnni",
                "audio2score-b.bin",
            ],
            |ui| transcription(app, ui),
        );
    }
}

fn transcription(app: &mut App, ui: &mut Ui) {
    use layout::{OverrideAction, override_control};
    super::widgets::section(ui, t("Audio to Notes"));
    let current = app.preferences.audio2score_model_directory.as_deref();
    let mut action = None;
    super::widgets::row(ui, t("Audio2Score Model Folder"), |ui| {
        action = override_control(ui, current);
    });
    match action {
        Some(OverrideAction::Pick) => {
            if let Some(path) = pick_folder(current) {
                app.preferences.audio2score_model_directory = Some(path);
            }
        }
        Some(OverrideAction::Clear) => app.preferences.audio2score_model_directory = None,
        None => {}
    }
}

fn default_folder(app: &mut App, ui: &mut Ui, root: Result<PathBuf, String>) -> Option<PathBuf> {
    use layout::{FolderRow, RowAction, folder_row};
    let path = match root {
        Ok(path) => path,
        Err(error) => {
            crate::ui::resource_manager::error_label(ui, error);
            return None;
        }
    };
    let row = FolderRow {
        is_default: true,
        ..FolderRow::new(&path)
    };
    if let Some(RowAction::Show) = folder_row(ui, row) {
        reveal(app, &path);
    }
    Some(path)
}

fn reveal(app: &mut App, path: &Path) {
    if let Err(error) = rynthvx::platform::open_in_file_manager(path) {
        app.error = Some(error);
    }
}

fn pick_folder(start: Option<&Path>) -> Option<PathBuf> {
    let dialog = rfd::FileDialog::new();
    match start {
        Some(path) => dialog.set_directory(path),
        None => dialog,
    }
    .pick_folder()
}
