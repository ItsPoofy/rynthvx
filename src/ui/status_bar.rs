use crate::{app::App, i18n::control_hint as t};
use eframe::egui::*;

type Hint = (Id, &'static str, Vec<Action>);

#[derive(Clone, Copy)]
struct Wheel {
    owner: Id,
    gesture: &'static str,
    until: f64,
}

fn wheel(ctx: &Context, owner: Option<Id>, navigation: super::settings::Navigation) -> Option<&'static str> {
    let (now, motion) = ctx.input(|i| {
        let motion = i.raw.events.iter().rev().find_map(|event| match *event {
            Event::MouseWheel { modifiers, delta, .. } if delta != Vec2::ZERO =>
                Some(navigation.motion(modifiers)),
            _ => None,
        });
        (i.time, motion)
    });
    let wheel = ctx.data_mut(|data| {
        let pulse = data.get_temp_mut_or_default::<Option<Wheel>>(Id::new("status-wheel"));
        if let (Some(owner), Some(motion)) = (owner, motion) {
            *pulse = Some(Wheel { owner, gesture: navigation.wheel_labels()[motion as usize], until: now + 0.3 });
        }
        *pulse = pulse.filter(|p| Some(p.owner) == owner && now < p.until);
        *pulse
    })?;
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(wheel.until - now));
    Some(wheel.gesture)
}

struct Feedback<'a> {
    input: &'a InputState,
    wheel: Option<&'static str>,
    drag: Option<&'static str>,
}

#[derive(Clone, Copy)]
struct Action {
    gesture: &'static str,
    effect: &'static str,
}

impl Action {
    fn append(self, job: &mut text::LayoutJob, feedback: &Feedback<'_>, font: &FontId, muted: Color32, active: Color32) {
        let input = feedback.input;
        let mut binding = Modifiers::NONE;
        let mut dragged = false;
        let mut spacing = 16.;
        let format = |color| TextFormat::simple(font.clone(), color);
        for part in self.gesture.split(" + ") {
            if spacing == 0. {
                job.append(" + ", 0., format(muted));
            }
            let pressed = match part {
                "Ctrl" | "⌘" => { binding.command = true; input.modifiers.command }
                "Shift" => { binding.shift = true; input.modifiers.shift }
                "Alt" => { binding.alt = true; input.modifiers.alt }
                "Mouse Wheel" => feedback.wheel.is_some(),
                _ if feedback.drag == Some(part) => { dragged = true; true }
                "Enter" => input.key_down(Key::Enter) || input.key_pressed(Key::Enter),
                "Tab" => input.key_down(Key::Tab) || input.key_pressed(Key::Tab),
                "Esc" => input.key_down(Key::Escape) || input.key_pressed(Key::Escape),
                _ => false,
            };
            let label = if part == "Ctrl" && cfg!(target_os = "macos") { "⌘" } else { part };
            job.append(t(label), spacing, format(if pressed { active } else { muted }));
            spacing = 0.;
        }
        let selected = feedback.wheel == Some(self.gesture) || dragged && input.modifiers.matches_exact(binding);
        job.append(": ", 0., format(muted));
        job.append(t(self.effect), 0., format(if selected { active } else { muted }));
    }
}

pub(crate) fn begin(ctx: &Context, enabled: bool) {
    let enabled = enabled && !Popup::is_any_open(ctx) && ctx.input(|i| i.focused);
    let held = enabled && ctx.input(|i| {
        !i.pointer.any_pressed() && (i.pointer.any_down() || i.pointer.is_decidedly_dragging())
    });
    ctx.data_mut(|data| {
        data.insert_temp(Id::new("status-hints"), enabled && !held);
        if !held {
            data.remove::<Hint>(Id::new("status-hint"));
        }
        if !enabled {
            data.remove::<Option<Wheel>>(Id::new("status-wheel"));
        }
    });
}

fn hint(response: &Response, title: &'static str, details: impl FnOnce() -> Vec<Action>) {
    if (response.hovered() || response.contains_pointer())
        && !Popup::is_any_open(&response.ctx)
        && response.ctx.data(|data| data.get_temp::<bool>(Id::new("status-hints")).unwrap_or(false))
    {
        set(&response.ctx, response.id, title, details());
    }
}

fn set(ctx: &Context, owner: Id, title: &'static str, details: Vec<Action>) {
    ctx.data_mut(|data| data.insert_temp(Id::new("status-hint"), (owner, title, details)));
}

fn action(gesture: &'static str, effect: &'static str) -> Action {
    Action { gesture, effect }
}

pub(super) fn lyric_editor(ctx: &Context, phonemes: bool) {
    if !ctx.data(|data| data.get_temp::<bool>(Id::new("status-hints")).unwrap_or(false)) { return; }
    let (title, enter, next, previous) = if phonemes {
        ("Phoneme Editor", "Enter phonemes", "Apply phonemes and go to the next note", "Apply phonemes and go to the previous note")
    } else {
        ("Lyrics Editor", "Enter lyrics", "Apply lyrics and go to the next note", "Apply lyrics and go to the previous note")
    };
    set(ctx, Id::new("lyric-editor"), t(title), vec![action("Enter", enter), action("Tab", next), action("Shift + Tab", previous),
        action("Esc", "Abandon the changes")]);
}

pub(super) fn phoneme_hint(response: &Response, title: &'static str, options: &[(&'static str, &'static str)]) {
    hint(response, t(title), || options.iter().map(|(gesture, effect)| action(gesture, effect)).collect());
}

pub(super) enum Surface {
    Piano { tool: super::piano::Tool, editable: bool },
    Arrangement { instrument: bool },
    Phonemes,
    Parameter { tool: Option<super::state::CurveTool>, point: bool, instrument: bool },
    Dynamics { point: bool },
}

pub(super) fn navigation(response: &Response, app: &App, surface: Surface) {
    use super::{piano::Tool, state::CurveTool};
    let title = match surface {
        Surface::Piano { .. } => "Piano Roll",
        Surface::Arrangement { instrument: true } => "Track",
        Surface::Arrangement { instrument: false } => "Arrangement",
        Surface::Phonemes => "Phoneme Timing",
        Surface::Parameter { instrument: true, .. } => "Automation Lane",
        Surface::Parameter { instrument: false, .. } => "Parameter Panel",
        Surface::Dynamics { .. } => "Dynamics Lane",
    };
    hint(response, t(title), || {
        let mut items = Vec::new();
        let wheel = app.preferences.navigation.wheel_labels();
        if !matches!(surface, Surface::Dynamics { point: true, .. }) {
            items.push(action(wheel[0], "Horizontal Scroll"));
            items.push(action(wheel[1], "Horizontal Zoom"));
        }
        if matches!(surface, Surface::Piano { .. } | Surface::Arrangement { .. }) {
            items.push(action(wheel[2], "Vertical Scroll"));
        }
        if matches!(surface, Surface::Piano { .. } | Surface::Arrangement { .. } | Surface::Phonemes) {
            items.push(action("Drag (middle button)", "2D Scroll"));
        }
        let extra: &[(&'static str, &'static str)] = match surface {
            Surface::Piano { tool: Tool::NoteSelect, editable: true } =>
                &[("Double Click", "Create a note"), ("Ctrl + Drag", "Create a note of any length"),
                    ("Drag", "Area-select notes"), ("Shift + Drag", "Area-select more notes")],
            Surface::Piano { tool: Tool::NoteDraw, editable: true } =>
                &[("Drag", "Create a note of any length")],
            Surface::Piano { tool: Tool::PitchDraw, editable: true } =>
                &[("Drag", "Draw a new curve"), ("Drag (right button)", "Erase drawn curves")],
            Surface::Piano { tool: Tool::PitchErase, editable: true } => &[("Drag", "Erase drawn curves")],
            Surface::Piano { tool: Tool::NoteErase, editable: true } => &[("Click", "Erase a note")],
            Surface::Parameter { tool: Some(CurveTool::Point), point: true, .. } => &[
                ("Click", "Select the point"), ("Shift + Click", "Add this point to the selection"),
                ("Ctrl + Drag", "Move points horizontally"), ("Shift + Drag", "Move points vertically"),
                ("Alt + Drag", "Duplicate and move"),
            ],
            Surface::Parameter { tool: Some(CurveTool::Point), .. } =>
                &[("Double Click", "Create a control point")],
            Surface::Parameter { tool: Some(CurveTool::Pencil), .. } => &[("Drag", "Draw a curve")],
            Surface::Parameter { tool: Some(CurveTool::Line), .. } => &[("Drag", "Draw a straight line")],
            Surface::Dynamics { point: true } => &[("Drag", "Change the dynamic level"), ("Click", "Select the note")],
            _ => &[],
        };
        items.extend(extra.iter().map(|(gesture, effect)| action(gesture, effect)));
        items
    });
}

pub(super) fn note_hint(response: &Response, instrument: bool, edge: bool, selected: bool, has_selection: bool) {
    hint(response, t("Note"), || {
        if edge {
            return vec![action("Drag", "Resize the note"), action("Ctrl + Alt + Drag", "Resize without snapping")];
        }
        let selected = selected || !instrument && response.ctx.input(|i| i.pointer.primary_down());
        let mut items = vec![if selected { action("Ctrl + Click", "Unselect the note") }
            else { action("Click", "Select the note") }];
        if !selected && has_selection {
            items.extend([action("Ctrl + Click", "Add this note to the selection"),
                action("Shift + Click", "Expand the selection up to this note")]);
        }
        if !instrument {
            items.push(action("Double Click", "Edit lyrics"));
        }
        items.extend([
            action("Ctrl + Shift + Drag", "Move vertically"),
            action("Ctrl + Drag", "Move horizontally"),
            action("Ctrl + Alt + Drag", "Move without snapping"),
            action("Alt + Drag", "Duplicate and move"),
        ]);
        items
    });
}

pub(super) fn group_hint(response: &Response, selected: bool, editable: bool, edge: bool) {
    hint(response, t("Group"), || {
        let mut items = vec![if selected { action("Ctrl + Click", "Unselect the group") }
            else { action("Click", "Select and enter the group") }];
        if editable {
            if edge {
                items.extend([action("Drag", "Resize the group"), action("Ctrl + Alt + Drag", "Resize without snapping")]);
            } else {
                items.extend([action("Drag", "Move the group"), action("Ctrl + Alt + Drag", "Move without snapping"),
                    action("Alt + Drag", "Duplicate and move")]);
            }
        }
        items
    });
}

pub(crate) fn show(app: &App, ui: &mut Ui, editor: Option<Rect>, strip: Rect) {
    let hint = ui.ctx().data(|data| data.get_temp::<Hint>(Id::new("status-hint")));
    let instrument = app.editor.current_track().is_instrument();
    let owner = hint.as_ref().filter(|_| !instrument).map(|h| h.0);
    let wheel = wheel(ui.ctx(), owner, app.preferences.navigation);
    let message = if app.synthesis.stats.failed > 0 {
        Some(crate::i18n::message(super::synthesis::status(app)))
    } else if hint.is_none() && !app.status.is_empty() {
        Some(crate::i18n::message(&app.status))
    } else if hint.is_none() && app.synthesis.is_busy() {
        Some(crate::i18n::message(super::synthesis::status(app)))
    } else {
        None
    };
    let font = FontId::proportional(11.5);
    let color = super::theme::MUTED();
    let title_right = strip.right() - 9.;
    let mut title_left = title_right;
    if let Some(title) = app.path.as_ref().and_then(|path| path.file_name()) {
        let galley = ui.painter().layout_no_wrap(title.to_string_lossy().into_owned(), font.clone(), color);
        title_left = (title_right - galley.size().x).max(strip.left() + 9.);
        let bounds = Rect::from_min_max(pos2(title_left, strip.top()), pos2(title_right, strip.bottom()));
        ui.painter().with_clip_rect(bounds).galley(
            pos2(title_right - galley.size().x, strip.center().y - galley.size().y * 0.5), galley, color);
    }
    let Some(editor) = editor else { return; };
    let left = editor.left() + if instrument { 8. } else { 6. };
    let right = editor.right().min(title_left - 10.);
    if right <= left { return; }
    let bounds = Rect::from_min_max(pos2(left, strip.top()), pos2(right, strip.bottom()));
    let mut job = text::LayoutJob::default();
    if let Some(message) = message {
        job.append(&message, 0., TextFormat::simple(font, color));
    } else if let Some((_, title, items)) = hint {
        let active = super::theme::TEXT();
        job.append(title, 0., TextFormat::simple(font.clone(), active));
        ui.input(|input| {
            let drag = if instrument {
                None
            } else if input.pointer.button_down(PointerButton::Middle) {
                Some("Drag (middle button)")
            } else if input.pointer.primary_down() {
                Some("Drag")
            } else if input.pointer.secondary_down() {
                Some("Drag (right button)")
            } else {
                None
            };
            let feedback = Feedback { input, wheel, drag };
            for item in items {
                item.append(&mut job, &feedback, &font, color, active);
            }
        });
    } else { return; }
    job.wrap = text::TextWrapping { max_width: bounds.width(), max_rows: 1, break_anywhere: true, ..Default::default() };
    let p = ui.painter().with_clip_rect(bounds);
    let galley = p.layout_job(job);
    p.galley(pos2(left, strip.center().y - galley.size().y * 0.5), galley, color);
}
