use super::{Control, set};
use crate::{app::App, model::Track};
use eframe::egui::*;

pub(super) fn wheel(ui: &Ui, id: Id, control: Control, value: f64) -> Option<f64> {
    let steps = match control {
        Control::Gain => [1.7, 2., 1., 0.1],
        Control::Pan => [0.07, 0.1, 0.05, 0.01],
    };
    crate::ui::knob::wheel(ui, id, value, control.limits(), steps)
}

#[derive(Clone, Default)]
struct Draft {
    frame: u64,
    source: f64,
    text: String,
}

pub(super) fn entry(
    app: &mut App,
    ui: &mut Ui,
    track: &Track,
    control: Control,
    knob: Id,
    center: Pos2,
    hovered: bool,
    cancel: bool,
) -> bool {
    let id = knob.with("typed");
    let source = control.value(track);
    let ctx = ui.ctx().clone();
    let frame = ctx.cumulative_frame_nr();
    let mut draft =
        ctx.data_mut(|d| d.remove_temp::<Draft>(id)).filter(|d| d.frame + 1 >= frame && d.source == source);
    if cancel
        || !ui.is_enabled()
        || app.dialog_open()
        || !app.preferences.hover_track_mixer
        || !ui.input(|i| i.focused)
    {
        if draft.is_some() {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        return false;
    }
    let opening = draft.is_none();
    if opening && hovered && let Some(text) = crate::ui::typed_number(ui) {
        draft = Some(Draft { frame, source, text });
    }
    let Some(mut draft) = draft else { return false };
    let width = 74.;
    let rect = Rect::from_center_size(center + vec2(-20., 18.), vec2(width, 21.));
    let mut field = crate::ui::child(ui, rect, id.with("box"));
    let escape = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    let accept = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    let edit = field.add_sized(
        rect.size(),
        crate::ui::number_editor(&mut draft.text)
            .id(id)
            .margin(vec2(3., 1.))
            .char_limit(18)
            .font(FontId::proportional(12.))
            .horizontal_align(Align::Center)
            .vertical_align(Align::Center),
    );
    if opening {
        edit.request_focus();
        let mut state = TextEdit::load_state(&ctx, id).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(text::CCursorRange::one(text::CCursor::new(draft.text.chars().count()))));
        state.store(&ctx, id);
        ctx.request_repaint();
    }
    let parsed = draft.text.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite());
    let blur = !opening && edit.lost_focus();
    if escape || blur || accept && parsed.is_some() {
        edit.surrender_focus();
        if !escape && let Some(v) = parsed {
            let (min, max) = control.limits();
            set(app, track, control.key(), v.clamp(min, max).into());
        }
        return false;
    }
    if accept {
        edit.request_focus();
    }
    if parsed.is_none() && !draft.text.is_empty() {
        ui.painter().hline(rect.x_range(), rect.bottom() - 1., Stroke::new(1., ui.visuals().error_fg_color));
    }
    draft.frame = frame;
    ctx.data_mut(|d| d.insert_temp(id, draft));
    true
}
