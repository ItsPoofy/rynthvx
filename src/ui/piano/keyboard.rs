mod decoration;
mod layout;

use crate::{app::App, ui::track_color::TrackColors};
use eframe::egui::*;
use layout::KeyboardLayout;
pub(super) use layout::white_index;

#[derive(Default)]
pub struct KeyboardAudition {
    captured: bool,
    note: Option<u8>,
    edit_pitch: Option<u8>,
    visible: bool,
}

pub fn begin_keyboard_frame(app: &mut App, ctx: &Context) {
    app.piano_audition.visible = false;
    if blocked(app, ctx) || ctx.input(|i| !i.focused) {
        cancel_audition(app);
    }
}

pub fn end_keyboard_frame(app: &mut App, ctx: &Context) {
    if !app.piano_audition.visible
        || blocked(app, ctx)
        || ctx
            .input(|i| !i.focused || !i.pointer.has_pointer() || !i.pointer.button_down(PointerButton::Primary))
    {
        let was_active = app.piano_audition.note.is_some() || app.piano_audition.edit_pitch.is_some();
        cancel_audition(app);
        if was_active {
            ctx.request_repaint();
        }
    }
}

pub fn cancel_audition(app: &mut App) {
    app.piano_audition.captured = false;
    app.piano_audition.edit_pitch = None;
    app.piano_audition.note = None;
}

pub(super) fn audition_edit(app: &mut App, ctx: &Context, pitch: i32, from: Option<i32>) {
    if app.editor.transport.playing || app.recording.active() || blocked(app, ctx) {
        return;
    }
    if from.is_some() && !app.preferences.audition_dragged_notes {
        return;
    }
    let key = pitch.clamp(0, 127) as u8;
    let previous = app.piano_audition.edit_pitch.map(i32::from).or(from);
    if previous == Some(i32::from(key)) {
        return;
    }
    app.piano_audition.edit_pitch = Some(key);
    app.synthesis.audition_note(key);
}

fn set_note(app: &mut App, note: Option<u8>) {
    if app.piano_audition.note != note {
        app.piano_audition.note = note;
        if let Some(key) = note {
            app.synthesis.audition_key(key);
        }
    }
}

fn blocked(app: &App, ctx: &Context) -> bool {
    app.piano_collapsed
        || app.pending.is_some()
        || app.error.is_some()
        || app.settings
        || app.resources.is_open()
        || app.about
        || app.rename.is_some()
        || app.time_edit.is_some()
        || app.text_dialog()
        || app.midi_import.is_some()
        || app.synthesis.context_import.dialog.is_some()
        || Popup::is_any_open(ctx)
        || app.view_pan.is_active()
}

pub(super) fn show(app: &mut App, ui: &mut Ui, all: Rect, canvas: Rect) {
    app.piano_audition.visible = true;
    let layout = KeyboardLayout::new(
        all,
        canvas,
        app.view.top_pitch,
        app.view.row_height,
        app.editor.current_track().is_instrument(),
    );
    let visible = layout.rect.intersect(ui.clip_rect());
    let response = ui.interact(visible, Id::new("piano-audition-keys"), Sense::drag());
    let (pressed, held, pointer, focused) = ui.input(|i| {
        (
            i.pointer.button_pressed(PointerButton::Primary),
            i.pointer.button_down(PointerButton::Primary),
            i.pointer.interact_pos(),
            i.focused,
        )
    });
    let enabled = ui.is_enabled() && focused && !blocked(app, ui.ctx());
    let note = pointer.filter(|&point| visible.contains(point)).and_then(|point| layout.hit(point));
    if enabled && pressed && response.contains_pointer() && note.is_some() {
        app.piano_audition.captured = true;

        set_note(app, note);
    }
    if app.piano_audition.captured {
        if !enabled || !held {
            cancel_audition(app);
        } else {
            set_note(app, note);
        }
    }
    layout.draw(
        ui,
        app.piano_audition.note.or(app.piano_audition.edit_pitch),
        app.synthesis.midi_notes(),
        super::scale_guide::effective(app),
        TrackColors::new(app.editor.current_track()).accent,
    );
}
