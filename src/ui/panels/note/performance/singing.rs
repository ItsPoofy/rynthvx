use super::{editable, segments};
use crate::{
    app::App,
    i18n::t,
    model::EntityId,
    ui::panels::{controls, dictionary},
};
use eframe::egui::Ui;
use std::{collections::BTreeSet, sync::Arc};

struct Selection {
    revision: u64,
    reference: Option<EntityId>,
    track: EntityId,
    notes: BTreeSet<EntityId>,
    groups: BTreeSet<(EntityId, EntityId)>,
    count: usize,
    automatic: Option<bool>,
    setting: Option<bool>,
    mixed: bool,
    preview: Option<String>,
}

impl Selection {
    fn read(app: &App) -> Self {
        let editor = &app.editor;
        let mut seen = BTreeSet::new();
        let mut automatic = None;
        let mut mixed_auto = false;
        let mut first = None;
        let mut mixed = false;
        let mut preview = None;
        let project = &editor.project;
        let groups = if editor.group_focus {
            editor.selected_groups.clone()
        } else {
            BTreeSet::new()
        };
        for (track, reference, note) in editor.pronunciation_selection() {
            let Some(id) = project.note_advanced_language(track, reference, note) else {
                continue;
            };
            if !seen.insert(note.id) && groups.is_empty() {
                continue;
            }
            if groups.is_empty() && editor.selected.len() == 1 {
                preview = Some(id.to_owned());
            }
            let word = crate::synthesis::score::dictionary_spelling(&note.lyrics);
            let auto = crate::model::automatic_pronunciation(&note.attributes, id, word);
            mixed_auto |= automatic.is_some_and(|current| current != auto);
            automatic.get_or_insert(auto);
            let setting = crate::model::advanced_note_options(&note.attributes, id, word)
                .1
                .unwrap_or_else(|| dictionary::singing_default(app, track, reference, id));
            mixed |= first.is_some_and(|value| value != setting);
            first.get_or_insert(setting);
            if groups.is_empty() && seen.len() == editor.selected.len() {
                break;
            }
        }
        Self {
            revision: editor.revision,
            reference: editor.reference,
            track: editor.track,
            notes: editor.selected.clone(),
            groups,
            count: seen.len(),
            automatic: if mixed_auto { None } else { automatic },
            setting: first,
            mixed,
            preview,
        }
    }
}

pub(in crate::ui::panels::note) fn selection_controls(app: &mut App, ui: &mut Ui) {
    if app.editor.selected.is_empty()
        && !(app.editor.group_focus && !app.editor.selected_groups.is_empty())
    {
        return;
    }
    let key = ui.make_persistent_id((
        "singing-adjustments",
        app.editor.instance,
        app.preferences.auto_pronunciation_adjustments,
        app.synthesis.library.dictionary_revision,
    ));
    let selected = ui
        .data_mut(|d| d.get_temp::<Arc<Selection>>(key))
        .filter(|s| {
            s.revision == app.editor.revision
                && s.track == app.editor.track
                && s.reference == app.editor.reference
                && s.notes == app.editor.selected
                && if app.editor.group_focus {
                    s.groups == app.editor.selected_groups
                } else {
                    s.groups.is_empty()
                }
        })
        .unwrap_or_else(|| {
            let value = Arc::new(Selection::read(app));
            ui.data_mut(|d| d.insert_temp(key, value.clone()));
            value
        });
    if selected.count == 0 {
        return;
    }
    controls::section(ui, t("RNNI Language Adjustments"), |ui| {
        let can_edit = editable(app, ui);
        let mut auto = selected.automatic.unwrap_or(false);
        let toggle = eframe::egui::Checkbox::new(&mut auto, t("Auto"))
            .indeterminate(selected.automatic.is_none());
        if ui.add_enabled(can_edit, toggle).changed() {
            app.commit_lyric();
            app.editor.set_pronunciation_auto(auto);
        }
        let manual = can_edit && !auto && selected.automatic == Some(false);
        ui.label(t("Singing adjustments"));
        let buttons = [(true, t("On")), (false, t("关闭"))].map(|(value, label)| {
            (
                label,
                !selected.mixed && selected.setting == Some(value),
                None,
            )
        });
        let response = ui
            .add_enabled_ui(manual, |ui| segments(ui, "singing", &buttons))
            .inner;
        if let Some(index) = response {
            app.commit_lyric();
            app.editor
                .set_selected_pronunciation_adjustments(Some(index == 0));
        }
        if selected.mixed {
            ui.weak(t("多个值"));
        }
        if let Some(id) = selected.preview.as_deref() {
            ui.separator();
            dictionary::advanced_reading(app, ui, id, manual);
        } else if !selected.groups.is_empty() {
            ui.weak(crate::lformat!(
                "Notes in selected groups: {}",
                selected.count
            ));
        }
    });
}
