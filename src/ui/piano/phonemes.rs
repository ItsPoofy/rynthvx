mod unassigned;
use super::scene::SceneGroup;
use crate::{
    app::App,
    model::{GroupRef, Note},
    synthesis::plan::OwnerId,
    ui::group_geometry,
};
use eframe::egui::*;
use std::collections::BTreeMap;

fn readback(
    app: &App,
    reference: &GroupRef,
    note: &Note,
    catalog: &crate::ui::phoneme_alphabet::GroupCatalog,
    mut donors: Option<&mut Vec<Option<crate::model::DonorPhone>>>,
) -> (String, Option<String>) {
    let mut phones = BTreeMap::new();
    let mut error = None;
    for snapshot in app.synthesis.phonemes(OwnerId::new(reference.id)) {
        let Ok(index) =
            snapshot.input.notes.binary_search_by_key(&(note.onset, note.id), |n| (n.onset.0, n.id))
        else {
            continue;
        };
        let source_note = &snapshot.input.notes[index];
        if !crate::ui::phoneme_alphabet::matches(app, reference, note, source_note, &snapshot.input.voice) {
            continue;
        }
        for phone in snapshot.phones.for_note(note.id) {
            if let Some(source) = phone.source.filter(|s| s.note_id == note.id) {
                let token = match crate::ui::phoneme_alphabet::label(
                    app,
                    reference,
                    note,
                    source_note,
                    snapshot.input.voice.dictionary.as_ref(),
                    phone,
                    catalog,
                ) {
                    Ok(value) => value,
                    Err(message) => {
                        error = Some(message);
                        phone.token.to_string()
                    }
                };
                let donor = donors
                    .is_some()
                    .then(|| {
                        let language = crate::model::Language::parse(&phone.language)?;
                        let symbol = phone.donor_symbol.as_deref()?;
                        Some(crate::model::DonorPhone { language, symbol: symbol.into() })
                    })
                    .flatten();
                phones.insert(source.phone_index, (token, donor));
                if let Some(message) = &phone.error
                    && note.onset == source_note.onset.0
                    && note.duration == source_note.duration
                    && note.pitch == source_note.pitch
                    && note.attributes.get("muted") == source_note.attributes.get("muted")
                {
                    error = Some(message.to_string());
                }
            }
        }
    }
    let text = phones
        .into_values()
        .map(|(token, donor)| {
            if let Some(list) = donors.as_deref_mut() {
                list.push(donor);
            }
            token
        })
        .collect::<Vec<_>>()
        .join(" ");
    (text, error)
}

pub(super) fn edit(app: &App, ctx: &Context, reference: &GroupRef, note: &Note) -> super::LyricEdit {
    let mixed =
        app.editor.project.note_advanced_language(app.editor.current_track(), reference, note).is_some();
    let mut donors = Vec::new();
    let text = if !note.phonemes.is_empty() {
        if mixed {
            donors = crate::model::phone_donors(&note.attributes, &note.phonemes).unwrap_or_default();
        }
        note.phonemes.clone()
    } else if let Some(labels) = unassigned::Labels::for_group(app, ctx, reference) {
        labels.text(app, ctx, reference, note).unwrap_or_default()
    } else {
        readback(
            app,
            reference,
            note,
            &crate::ui::phoneme_alphabet::GroupCatalog::new(ctx),
            mixed.then_some(&mut donors),
        )
        .0
    };
    if mixed {
        donors.resize(text.split_whitespace().count(), None);
    }
    super::LyricEdit::new(note.id, text, true, donors)
}

pub(super) fn error(app: &App, reference: &GroupRef, note: &Note) -> Option<String> {
    for snapshot in app.synthesis.phonemes(OwnerId::new(reference.id)) {
        let Some(error) = snapshot.phones.for_note(note.id).find_map(|phone| phone.error.as_ref()) else {
            continue;
        };
        let Ok(i) = snapshot.input.notes.binary_search_by_key(&(note.onset, note.id), |n| (n.onset.0, n.id))
        else {
            continue;
        };
        let n = &snapshot.input.notes[i];
        if crate::ui::phoneme_alphabet::matches(app, reference, note, n, &snapshot.input.voice)
            && note.pitch == n.pitch
            && note.attributes.get("muted") == n.attributes.get("muted")
        {
            return Some(error.to_string());
        }
    }
    None
}
fn label_rect(app: &App, canvas: Rect, reference: &GroupRef, note: &Note) -> Option<Rect> {
    let r = group_geometry::visible_note_rect(
        note,
        reference,
        canvas,
        &app.view.piano,
        app.view.top_pitch,
        app.view.row_height,
    )?;
    let label = Rect::from_min_max(pos2(r.left(), r.top() - app.view.row_height), pos2(r.right(), r.top()))
        .intersect(canvas);
    label.is_positive().then_some(label)
}
pub(super) fn hit<'a, 'p>(
    app: &'p App,
    groups: &'a [SceneGroup],
    canvas: Rect,
    pointer: Pos2,
) -> Option<(&'a GroupRef, &'p Note)> {
    groups.iter().rev().find_map(|group| {
        group
            .notes_in(app, canvas, pointer.x, pointer.x)
            .iter()
            .rev()
            .find(|note| label_rect(app, canvas, &group.reference, note).is_some_and(|r| r.contains(pointer)))
            .map(|note| (group.reference.as_ref(), note))
    })
}
pub(super) fn draw(app: &App, ui: &Ui, canvas: Rect, groups: &[SceneGroup]) {
    let painter = ui.painter().with_clip_rect(canvas.intersect(ui.clip_rect()));
    for group in groups {
        let notes = group.notes_in(app, canvas, canvas.left(), canvas.right());
        if notes.is_empty() {
            continue;
        }
        let catalog = crate::ui::phoneme_alphabet::GroupCatalog::new(ui.ctx());
        let labels = std::cell::OnceCell::new();
        for note in notes {
            let Some(label) = label_rect(app, canvas, &group.reference, note) else {
                continue;
            };
            let (computed, error) =
                match labels.get_or_init(|| unassigned::Labels::for_group(app, ui.ctx(), &group.reference)) {
                    Some(labels) => {
                        let value = note
                            .phonemes
                            .is_empty()
                            .then(|| labels.text(app, ui.ctx(), &group.reference, note))
                            .flatten();
                        (value.unwrap_or_default(), None)
                    }
                    None => readback(app, &group.reference, note, &catalog, None),
                };
            let error = group.issue(note.id).cloned().or(error);
            let value = if error.is_some() {
                "!"
            } else if !note.phonemes.is_empty() {
                note.phonemes.as_str()
            } else {
                &computed
            };
            painter.with_clip_rect(label).text(
                label.left_center() + vec2(8.0, -0.5),
                Align2::LEFT_CENTER,
                crate::ui::phoneme_text::display(value).as_ref(),
                FontId::proportional(13.0),
                if error.is_some() {
                    Color32::LIGHT_RED
                } else if !note.phonemes.is_empty() {
                    super::super::theme::accent(ui)
                } else {
                    Color32::from_gray(184)
                },
            );
            if let Some(error) = error {
                let note_rect = super::canvas::note_rect(
                    note,
                    group.reference.blick_offset,
                    group.reference.pitch_offset,
                    canvas,
                    app,
                );
                ui.interact(
                    label.union(note_rect).intersect(canvas),
                    ui.id().with(("note-phoneme-error", group.reference.id, note.id)),
                    Sense::hover(),
                )
                .on_hover_text(crate::i18n::message(&error));
            }
        }
    }
}
