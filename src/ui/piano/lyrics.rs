use super::LyricEdit;
use crate::{app::App, model::*, ui::child};
use eframe::egui::{
    text::{CCursor, CCursorRange},
    *,
};
use std::collections::BTreeSet;
fn field_width(ui: &Ui, text: &str, phonemes: bool) -> f32 {
    let font = if phonemes {
        FontId::proportional(12.0)
    } else {
        TextStyle::Body.resolve(ui.style())
    };
    let width = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
        .x;
    if phonemes {
        (width + 8.0).max(50.0)
    } else {
        (width + 12.0).max(24.0)
    }
}

fn reveal(
    view: &mut crate::ui::state::ViewState,
    canvas: Rect,
    note: &Note,
    reference: &GroupRef,
    field_width: f32,
    phonemes: bool,
) {
    let Some((onset, end)) = reference.note_range(note) else {
        return;
    };
    let scale = f64::from(view.piano.beat_width);
    let margin = 4.0_f32.min(canvas.width() * 0.05);
    let room = f64::from((canvas.width() - 2.0 * margin).max(1.0)) / scale;
    let left = beats(onset);
    let right = (beats(end).max(left + f64::from(field_width) / scale)).min(left + room);
    let gutter = f64::from(margin) / scale;
    if left < view.piano.start + gutter {
        view.piano.start = (left - gutter).max(view.piano.min_start);
    } else if right > view.piano.start + room + gutter {
        view.piano.start = (right - room - gutter).max(view.piano.min_start);
    }
    let rows = canvas.height() / view.row_height;
    let pitch = note.pitch.saturating_add(reference.pitch_offset) as f32;
    let top = pitch + if phonemes { 1.0 } else { 0.0 };
    if top > view.top_pitch {
        view.top_pitch = top.min(127.0);
    } else if pitch < view.top_pitch - rows + 1.0 {
        view.top_pitch = (pitch + rows - 1.0).clamp(12.0, 127.0);
    }
}

pub(super) fn lyric(app: &mut App, ui: &mut Ui, rect: Rect, reference: &GroupRef) {
    let Some(mut edit) = app.lyric.take() else {
        return;
    };
    let Some(note) = app.editor.notes().iter().find(|n| n.id == edit.id) else {
        return;
    };
    let Some(mut r) = crate::ui::group_geometry::visible_note_rect(
        note,
        reference,
        rect,
        &app.view.piano,
        app.view.top_pitch,
        app.view.row_height,
    ) else {
        ui.memory_mut(|m| m.surrender_focus(Id::new(("lyric-input", edit.id))));
        if !ui.input(|i| i.key_pressed(Key::Escape)) {
            app.lyric = Some(edit);
            app.commit_lyric();
        }
        return;
    };
    if edit.phonemes {
        let top = (r.top() - app.view.row_height).max(rect.top());
        r = Rect::from_min_size(
            pos2(r.left(), top),
            vec2(r.width(), app.view.row_height.min(rect.height())),
        );
    }
    let mut visible = if edit.phonemes {
        crate::ui::phoneme_text::display(&edit.text).into_owned()
    } else {
        edit.text.clone()
    };
    let clip = crate::ui::group_geometry::clip_rect(reference, rect, &app.view.piano);
    let width = field_width(ui, &visible, edit.phonemes);
    let width = if edit.phonemes {
        width
    } else {
        r.width().max(width)
    };
    r.max.x = (r.left() + width).min(clip.right());
    let mut edit_ui = child(ui, r, ("lyric", edit.id));
    let input_id = Id::new(("lyric-input", edit.id));
    let ime_id = input_id.with("lyric-ime");
    let mut composing = !edit.focus && ui.data(|d| d.get_temp::<bool>(ime_id).unwrap_or(false));
    let ime_active = ui.input(|i| {
        let mut active = composing;
        for event in &i.events {
            if let Event::Ime(event) = event {
                active = true;
                match event {
                    ImeEvent::Preedit { text, .. } => composing = !text.is_empty(),
                    ImeEvent::Commit(_) => composing = false,
                    _ => {}
                }
            }
        }
        active
    });
    ui.data_mut(|d| {
        if composing {
            d.insert_temp(ime_id, true);
        } else {
            d.remove::<bool>(ime_id);
        }
    });
    let candidate_key = (edit.phonemes && !ime_active)
        .then(|| super::super::phoneme_candidates::input(ui, input_id, edit.focus))
        .flatten();
    let tab_key = ui.input(|i| {
        i.events.iter().find_map(|event| match event {
            Event::Key {
                key: Key::Tab,
                pressed: true,
                modifiers,
                ..
            } if !modifiers.command && !modifiers.ctrl && !modifiers.alt => Some(modifiers.shift),
            _ => None,
        })
    });
    let next_lyric = app.preferences.editor.split_lyrics_by_spaces
        && !edit.phonemes
        && !ime_active
        && ui.memory(|m| m.has_focus(input_id))
        && ui.input_mut(|i| {
            if !i.consume_key(Modifiers::NONE, Key::Space) {
                return false;
            }
            i.events
                .retain(|e| !matches!(e, Event::Text(s) if s == " "));
            true
        });
    let output = TextEdit::singleline(&mut visible)
        .id(input_id)
        .margin(vec2(4.0, 1.0))
        .vertical_align(Align::Center)
        .desired_width(r.width())
        .show(&mut edit_ui);
    let mixed = edit.phonemes
        && app
            .editor
            .project
            .note_advanced_language(app.editor.current_track(), reference, note)
            .is_some();
    let language = crate::ui::phoneme_candidates::language(app, note);
    let xsampa = !note.has_legacy_phonemes()
        && note
            .attributes
            .get("phoneset")
            .and_then(serde_json::Value::as_str)
            == Some("xsampa");
    if edit.phonemes && !mixed {
        crate::ui::phoneme_candidates::spell_check(app, ui, &output, &edit.text, language, xsampa);
    }
    let mut candidates = if edit.phonemes {
        super::super::phoneme_candidates::show_with_key(
            app,
            ui,
            &output,
            &mut visible,
            &edit.text,
            language,
            xsampa,
            mixed.then_some(edit.donors.as_slice()),
            candidate_key,
        )
    } else {
        Default::default()
    };
    if output.response.changed() || candidates.changed {
        if edit.phonemes {
            let caret = output
                .cursor_range
                .map_or(usize::MAX, |r| r.primary.index.into());
            crate::ui::phoneme_text::update(
                &mut edit.text,
                &visible,
                caret,
                candidates.picked.take(),
                mixed.then_some(&mut edit.donors),
            );
        } else {
            edit.text.clone_from(&visible);
        }
    }
    let response = (*output.response).clone();
    if edit.focus {
        response.request_focus();
        if let Some(mut state) = TextEdit::load_state(ui.ctx(), response.id) {
            let end = CCursor::new(visible.chars().count());
            state.cursor.set_char_range(Some(if edit.phonemes {
                CCursorRange::one(end)
            } else {
                CCursorRange::two(CCursor::new(0), end)
            }));
            state.store(ui.ctx(), response.id);
        }
        edit.focus = false;
        ui.ctx().request_repaint();
    }
    let escape = ui.input(|i| i.key_pressed(Key::Escape));
    let tab = next_lyric.then_some(false).or(tab_key);
    let enter = ui.input(|i| i.key_pressed(Key::Enter));
    if candidates.handled || (ime_active && !response.lost_focus()) {
        app.lyric = Some(edit);
    } else if escape {
        response.surrender_focus();
    } else if enter || tab.is_some() || response.lost_focus() {
        let editing_phones = edit.phonemes;
        let previous = edit.id;
        edit.commit(&mut app.editor);
        response.surrender_focus();
        if let Some(backward) = tab {
            let mut notes: Vec<_> = app
                .editor
                .notes()
                .iter()
                .filter(|n| reference.note_range(n).is_some())
                .collect();
            notes.sort_by_key(|n| n.onset);
            if let Some(next) = notes.iter().position(|n| n.id == previous).and_then(|i| {
                let next = if backward {
                    i.checked_sub(1)
                } else {
                    i.checked_add(1)
                };
                next.and_then(|j| notes.get(j))
                    .or_else(|| tab_key.and_then(|_| notes.get(i)))
            }) {
                let next_edit = if editing_phones {
                    super::phonemes::edit(app, ui.ctx(), reference, next)
                } else {
                    LyricEdit::new(next.id, next.lyrics.clone(), false, Vec::new())
                };
                let shown = if editing_phones {
                    crate::ui::phoneme_text::display(&next_edit.text)
                } else {
                    std::borrow::Cow::Borrowed(next_edit.text.as_str())
                };
                let width = field_width(ui, &shown, editing_phones);
                reveal(&mut app.view, rect, next, reference, width, editing_phones);
                app.lyric = Some(next_edit);
                app.editor.selected = BTreeSet::from([next.id]);
            }
        }
    } else {
        app.lyric = Some(edit);
    }
}
