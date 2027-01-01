use crate::{synthesis::parameters::ParameterSpec, ui::theme::*};
use eframe::egui::{
    text::{CCursor, CCursorRange},
    *,
};

#[derive(Clone)]
struct Entry {
    text: String,
    focus: bool,
    revision: u64,
    frame: u64,
}

#[derive(Clone, Copy)]
struct Drag {
    origin: Pos2,
    travel: f32,
    revision: u64,
    frame: u64,
}

pub(super) fn show(
    ui: &mut Ui,
    id: Id,
    label_id: Id,
    spec: ParameterSpec,
    original: f32,
    revision: u64,
) -> Option<f32> {
    let frame = ui.ctx().cumulative_frame_nr();
    let caption = crate::i18n::t(spec.label);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::hover());
    let split = rect.right() - 24.0_f32.min(rect.width() * 0.28);
    let value_rect = Rect::from_min_max(rect.min, pos2(split, rect.bottom()));
    let upper = Rect::from_min_max(pos2(split, rect.top()), rect.right_center());
    let lower = Rect::from_min_max(pos2(split, rect.center().y), rect.max);
    let input = id.with("entry");
    let mut entry = ui
        .data(|d| d.get_temp::<Entry>(input))
        .filter(|e| ui.is_enabled() && e.revision == revision && e.frame + 1 >= frame);
    let active = entry.is_some();
    let sense = if active { Sense::hover() } else { Sense::click_and_drag() };
    let body = ui
        .interact(value_rect, id.with("value"), sense)
        .on_hover_cursor(if active { CursorIcon::Text } else { CursorIcon::ResizeVertical })
        .labelled_by(label_id);
    let arrows = [ui.interact(upper, id.with("up"), sense), ui.interact(lower, id.with("down"), sense)];
    let base = palette::tokens().inspector.lerp_to_gamma(BORDER(), 0.42);
    let hovered = body.hovered() || arrows.iter().any(Response::hovered);
    ui.painter().rect(
        rect,
        4,
        if active {
            BORDER()
        } else if hovered {
            base.lerp_to_gamma(BORDER(), 0.36)
        } else {
            base
        },
        Stroke::new(
            if active || body.has_focus() { 1. } else { 0.5 },
            if active || body.has_focus() { MUTED() } else { BORDER() },
        ),
        StrokeKind::Inside,
    );
    for (index, response) in arrows.iter().enumerate() {
        let up = index == 0;
        let can_step = if up { original < spec.limit } else { original > -spec.limit };
        response.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Button,
                ui.is_enabled() && !active && can_step,
                format!("{caption} {:+} {}", if up { spec.step } else { -spec.step }, spec.unit),
            )
        });
        let center = pos2(response.rect.center().x - 5., rect.center().y + if up { -3.5 } else { 3.5 });
        let dy = if up { 1.7 } else { -1.7 };
        let ink = if !active && can_step && (response.hovered() || response.has_focus()) {
            TEXT()
        } else {
            base.lerp_to_gamma(MUTED(), if can_step { 0.4 } else { 0.2 })
        };
        ui.painter().add(Shape::line(
            vec![center + vec2(-3.4, dy), center - vec2(0., dy), center + vec2(3.4, dy)],
            Stroke::new(1.65, ink),
        ));
    }

    let mut changed = None;
    let mut shown = original;
    if ui.is_enabled() && !active {
        let grip = id.with("drag");
        let mut drag = ui
            .data(|d| d.get_temp::<Drag>(grip))
            .filter(|d| d.revision == revision && d.frame + 1 >= frame);
        let (press, point, down, released) = ui.input(|i| {
            (
                i.pointer.button_pressed(PointerButton::Primary),
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.pointer.button_released(PointerButton::Primary),
            )
        });
        if press
            && let Some(point) = point
            && let Some(response) =
                [&body, &arrows[0], &arrows[1]].into_iter().find(|r| r.is_pointer_button_down_on())
        {
            response.request_focus();
            drag = Some(Drag { origin: point, travel: 0., revision, frame });
        }
        let mut moved = false;
        if let (Some(d), Some(point)) = (&mut drag, point) {
            d.frame = frame;
            d.travel = d.travel.max(point.distance(d.origin));
            let steps = ((d.origin.y - point.y) * spec.limit / 60.).round();
            shown = (original + steps).clamp(-spec.limit, spec.limit);
            moved = steps != 0. || d.travel > 3.;
            if released && moved {
                changed = Some(shown);
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                drag = None;
                shown = original;
            }
        }
        ui.data_mut(|d| {
            if let Some(value) = drag.filter(|_| down) {
                d.insert_temp(grip, value);
            } else {
                d.remove::<Drag>(grip);
            }
        });
        if !moved {
            if crate::ui::double_click(&body)
                || body.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::F2))
            {
                entry = Some(Entry { text: format!("{original:.0}"), focus: true, revision, frame });
            } else if arrows[0].clicked() || arrows[1].clicked() {
                changed = Some(
                    (original + if arrows[0].clicked() { spec.step } else { -spec.step })
                        .clamp(-spec.limit, spec.limit),
                );
            } else if body.has_focus() {
                let delta = ui.input(|i| {
                    i32::from(i.key_pressed(Key::ArrowUp)) - i32::from(i.key_pressed(Key::ArrowDown))
                });
                if delta != 0 {
                    changed = Some((original + delta as f32 * spec.step).clamp(-spec.limit, spec.limit));
                }
            }
        }
        ui.input(|input| {
            use accesskit::{Action, ActionData};
            let up = input.num_accesskit_action_requests(body.id, Action::Increment);
            let down = input.num_accesskit_action_requests(body.id, Action::Decrement);
            if up != down {
                changed =
                    Some((original + (up as f32 - down as f32) * spec.step).clamp(-spec.limit, spec.limit));
            }
            for request in input.accesskit_action_requests(body.id, Action::SetValue) {
                if let Some(ActionData::NumericValue(value)) = request.data
                    && value.is_finite()
                {
                    changed = Some((value as f32).round().clamp(-spec.limit, spec.limit));
                }
            }
        });
    }
    body.widget_info(|| WidgetInfo::slider(ui.is_enabled(), f64::from(shown), caption));
    ui.ctx().accesskit_node_builder(body.id, |node| {
        use accesskit::Action;
        node.set_min_numeric_value(f64::from(-spec.limit));
        node.set_max_numeric_value(f64::from(spec.limit));
        node.set_numeric_value_step(f64::from(spec.step));
        if ui.is_enabled() && !active {
            node.add_action(Action::SetValue);
            if shown < spec.limit {
                node.add_action(Action::Increment);
            }
            if shown > -spec.limit {
                node.add_action(Action::Decrement);
            }
        }
    });
    if let Some(mut edit) = entry {
        let mut child = crate::ui::child(ui, value_rect.shrink2(vec2(5., 2.)), input.with("region"));
        let response = child
            .add_sized(
                child.max_rect().size(),
                crate::ui::number_editor(&mut edit.text)
                    .id(input)
                    .frame(eframe::egui::Frame::NONE)
                    .vertical_align(Align::Center)
                    .char_limit(16)
                    .font(FontId::proportional(14.))
                    .margin(vec2(2., 0.)),
            )
            .labelled_by(label_id);
        let opened = edit.focus;
        if opened {
            response.request_focus();
            if let Some(mut state) = TextEdit::load_state(ui.ctx(), input) {
                state.cursor.set_char_range(Some(CCursorRange::two(
                    CCursor::new(0),
                    CCursor::new(edit.text.chars().count()),
                )));
                state.store(ui.ctx(), input);
            }
            edit.focus = false;
            ui.ctx().request_repaint();
        }
        let escape = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if !opened && (escape || ui.input(|i| i.key_pressed(Key::Enter)) || response.lost_focus()) {
            if !escape
                && let Ok(value) = edit.text.trim().parse::<f32>()
                && value.is_finite()
            {
                changed = Some(value.round().clamp(-spec.limit, spec.limit));
            }
            response.surrender_focus();
            ui.data_mut(|d| d.remove::<Entry>(input));
        } else {
            edit.frame = frame;
            ui.data_mut(|d| d.insert_temp(input, edit));
        }
    } else {
        ui.painter().with_clip_rect(ui.clip_rect().intersect(value_rect)).text(
            value_rect.left_center() + vec2(7.5, 0.),
            Align2::LEFT_CENTER,
            format!("{shown:.0} {}", spec.unit),
            FontId::proportional(14.),
            MUTED().lerp_to_gamma(TEXT(), 0.38),
        );
    }
    changed.filter(|v| *v != original)
}
