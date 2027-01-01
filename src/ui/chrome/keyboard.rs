use super::edit;
use crate::{
    app::App,
    ui::{lanes, piano, shortcuts::Command},
};
use eframe::egui::*;

pub(crate) fn dispatch(app: &mut App, ctx: &Context, transport: bool) {
    let ix = app.editor.current_track().is_instrument();
    let focused = ctx.egui_wants_keyboard_input();
    let edit_notes = !transport
        && !focused
        && !app.view.sidebar_focus
        && !app.editor.selected.is_empty()
        && !app.editor.group_focus
        && !app.editor.track_focus
        && !app.piano_tool.is_pitch()
        && !lanes::parameter_active(app)
        && !crate::ui::phonemes::phoneme_active(app);
    let mut handled_tab = false;
    let commands = ctx.input_mut(|input| {
        let mut commands = Vec::new();
        let mut space = false;
        input.events.retain(|event| {
            if let Event::Key { key, pressed, repeat, modifiers, .. } = event
                && !(focused
                    && !modifiers.command
                    && !modifiers.ctrl
                    && !modifiers.alt
                    && matches!(
                        key,
                        Key::ArrowDown
                            | Key::ArrowLeft
                            | Key::ArrowUp
                            | Key::ArrowRight
                            | Key::Home
                            | Key::End
                            | Key::Enter
                            | Key::Tab
                            | Key::Escape
                            | Key::Backspace
                            | Key::Delete
                    ))
                && let Some(action) = Command::resolve(&app.preferences, *key, *modifiers, ix)
                && action.transport() == transport
            {
                if *key == Key::Tab && matches!(action, Command::NextNote | Command::PreviousNote) {
                    if !edit_notes {
                        return true;
                    }
                    handled_tab = true;
                }
                if *pressed
                    && (!*repeat
                        || matches!(
                            action,
                            Command::SemitoneUp
                                | Command::SemitoneDown
                                | Command::StepLeft
                                | Command::StepRight
                                | Command::NextNote
                                | Command::PreviousNote
                                | Command::Undo
                                | Command::Redo
                        ))
                {
                    commands.push(action);
                }
                space |= *key == Key::Space;
                return false;
            }
            true
        });
        if space {
            input.events.retain(|e| !matches!(e,Event::Text(t) if t==" "));
        }
        commands
    });
    if handled_tab {
        ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
    }
    for action in commands {
        action.perform(app, ctx);
        if app.dialog_open() {
            break;
        }
    }
}

pub fn shortcuts(app: &mut App, ctx: &Context) {
    if app.editor.has_performance_edit() || app.audio_drag.is_some() {
        return;
    }
    if app.view_pan.is_active() {
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            app.view_pan.cancel(ctx);
        }
        return;
    }
    if ctx.text_edit_focused() || app.lyric.is_some() {
        return;
    }
    if app.gesture.is_none() && app.group_gesture.is_none() && edit::clipboard_events(app, ctx) {
        return;
    }
    if matches!(app.gesture, Some(piano::Gesture::Anchor(_))) && piano::anchor_keyboard(app, ctx) {
        return;
    }
    if app.gesture.is_some() || app.group_gesture.is_some() {
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            app.editor.cancel();
            app.gesture = None;
            app.group_gesture = None;
        }
        return;
    }
    if !ctx.egui_wants_keyboard_input()
        && lanes::parameter_active(app)
        && ctx.input(|i| {
            [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown]
                .iter()
                .any(|key| i.key_pressed(*key))
        })
        && lanes::parameter_keyboard(app, ctx)
    {
        return;
    }
    dispatch(app, ctx, false);
}
