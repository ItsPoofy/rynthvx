use super::Range;
use crate::ui::theme::*;
use eframe::egui::{
    text::{CCursor, CCursorRange},
    *,
};

#[derive(Clone)]
struct Entry {
    text: String,
    version: u64,
    changed: bool,
    focus: bool,
    frame: u64,
}

pub(super) fn show(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    label: &str,
    version: u64,
    value: f64,
    range: Range,
    format: &dyn Fn(f64) -> String,
    mixed: bool,
    visible: bool,
    hover: bool,
) -> Option<f64> {
    let response = ui.interact(rect, id.with("value"), Sense::click());
    response.widget_info(|| {
        let text = if mixed { crate::i18n::t("多个值").to_owned() } else { format(value) };
        let name = if label.is_empty() { text } else { format!("{label} {text}") };
        WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), name)
    });
    let input = id.with("input");
    let frame = ui.ctx().cumulative_frame_nr();
    let mut entry = ui
        .ctx()
        .data(|d| d.get_temp::<Entry>(input))
        .filter(|e| ui.is_enabled() && e.version == version && e.frame + 1 >= frame);
    let activate = crate::ui::double_click(&response)
        || response.clicked() && !response.clicked_by(PointerButton::Primary);
    if entry.is_none()
        && hover
        && !Popup::is_any_open(ui.ctx())
        && let Some(text) = crate::ui::typed_number(ui)
    {
        entry = Some(Entry { text, version, changed: true, focus: true, frame });
    } else if ui.is_enabled() && activate && entry.is_none() {
        entry = Some(Entry {
            text: if mixed { String::new() } else { range.text(value) },
            changed: false,
            version,
            focus: true,
            frame,
        });
    }
    let mut result = None;
    if let Some(mut entry) = entry {
        let mut child = crate::ui::child(ui, rect, id.with("entry-area"));
        let edit = child
            .add_sized(
                rect.size(),
                crate::ui::number_editor(&mut entry.text)
                    .id(input)
                    .font(FontId::proportional(12.))
                    .horizontal_align(Align::RIGHT)
                    .vertical_align(Align::Center)
                    .margin(vec2(2., 0.))
                    .char_limit(24),
            )
            .labelled_by(response.id);
        let opened = entry.focus;
        if opened {
            edit.request_focus();
            if let Some(mut state) = TextEdit::load_state(ui.ctx(), input) {
                let end = CCursor::new(entry.text.chars().count());
                state.cursor.set_char_range(Some(if entry.changed {
                    CCursorRange::one(end)
                } else {
                    CCursorRange::two(CCursor::new(0), end)
                }));
                state.store(ui.ctx(), input);
            }
            entry.focus = false;
            ui.ctx().request_repaint();
        }
        entry.changed |= edit.changed();
        let escape = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let tab = ui.input(|i| {
            i.key_pressed(Key::Tab) && !i.modifiers.ctrl && !i.modifiers.command && !i.modifiers.alt
        });
        if !opened && (escape || tab || ui.input(|i| i.key_pressed(Key::Enter)) || edit.lost_focus()) {
            if !escape
                && entry.changed
                && let Ok(number) = entry.text.trim().replace(',', ".").parse::<f64>()
                && number.is_finite()
            {
                result = Some(range.quantize(number));
            }
            if !tab {
                edit.surrender_focus();
            }
            ui.ctx().data_mut(|d| d.remove::<Entry>(input));
        } else {
            entry.frame = frame;
            ui.ctx().data_mut(|d| d.insert_temp(input, entry));
        }
    } else {
        ui.ctx().data_mut(|d| d.remove::<Entry>(input));
        if !mixed && (visible || response.hovered()) {
            ui.painter().text(
                rect.right_center(),
                Align2::RIGHT_CENTER,
                format(value),
                FontId::proportional(12.),
                MUTED(),
            );
        }
    }
    result
}
