use super::{
    theme::*,
    time_edit::{self, Target},
    timeline::*,
};
use crate::{app::App, model::*};
use eframe::egui::*;

pub const ROW_HEIGHT: f32 = 28.0;

pub fn show(app: &mut App, ui: &mut Ui, rect: Rect) {
    for row_index in 0..2 {
        let row = Rect::from_min_size(
            rect.min + vec2(0.0, row_index as f32 * ROW_HEIGHT),
            vec2(rect.width(), ROW_HEIGHT),
        )
        .intersect(rect)
        .intersect(ui.clip_rect());
        if !row.is_positive() {
            continue;
        }
        let response = ui.interact(row, Id::new(("time-track", row_index)), Sense::click());
        let painter = ui.painter().with_clip_rect(row);
        let time = &app.editor.project.time;
        let mut markers = Vec::new();
        let view = &app.view.arrangement;
        let left = ticks(beat_at(rect, view, row.left()));
        let right = ticks(beat_at(rect, view, row.right()));
        let instrument = app.editor.current_track().is_instrument();
        if row_index == 0 {
            let first_bar = time.bar_at(left).0;
            let first = time
                .meter
                .partition_point(|m| m.index <= first_bar)
                .saturating_sub(1);
            let last = time.bar_at(right).0;
            for meter in time.meter[first..].iter().take_while(|m| m.index <= last) {
                let x = x_at(
                    rect,
                    &app.view.arrangement,
                    beats(time.bar_position(meter.index)),
                );
                if let Some(hit) = marker(
                    &painter,
                    pos2(x + 5.0, rect.top() + ROW_HEIGHT / 2.0),
                    &format!("{}/{}", meter.numerator, meter.denominator),
                    true,
                    instrument,
                ) {
                    markers.push((hit, Target::Meter(meter.index)));
                }
            }
        } else {
            let first = time
                .tempo
                .partition_point(|t| t.position <= left)
                .saturating_sub(1);
            for tempo in time.tempo[first..]
                .iter()
                .take_while(|t| t.position <= right)
            {
                let x = x_at(rect, &app.view.arrangement, beats(tempo.position));
                if let Some(hit) = marker(
                    &painter,
                    pos2(x + 5.0, rect.top() + ROW_HEIGHT * 1.5),
                    &format!("{:.2}", tempo.bpm),
                    false,
                    instrument,
                ) {
                    markers.push((hit, Target::Tempo(tempo.position)));
                }
            }
        }
        if response.clicked()
            && !app.view_pan.is_active()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let target = markers
                .iter()
                .rev()
                .find(|(hit, _)| hit.contains(pointer))
                .map(|(_, target)| *target)
                .unwrap_or_else(|| {
                    let beat = beat_at(rect, &app.view.arrangement, pointer.x).max(0.0);
                    if row_index == 0 {
                        Target::Meter(time.bar_at(ticks(beat)).0)
                    } else {
                        Target::Tempo(snap_arrangement_position(
                            app.view.arrangement_step(),
                            time,
                            beat,
                        ))
                    }
                });
            time_edit::open(app, target);
        }
        for (hit, target) in markers {
            let response = ui.interact(hit, Id::new(("time-event", target)), Sense::click_and_drag());
            response.widget_info(|| {
                WidgetInfo::labeled(
                    WidgetType::Button,
                    true,
                    match target {
                        Target::Meter(_) => crate::i18n::t("编辑拍号"),
                        Target::Tempo(_) => crate::i18n::t("编辑曲速"),
                    },
                )
            });
            let keyboard = response.has_focus()
                && ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space));
            let activate=keyboard || response.clicked() || response.drag_stopped_by(PointerButton::Primary);
            if activate && !app.view_pan.is_active() {
                time_edit::open(app, target);
            }
            crate::ui::chrome::context_menu(&response, |ui| event_menu(app, ui, target));
        }
    }
}

fn marker(painter: &Painter, pos: Pos2, text: &str, flag: bool, instrument: bool) -> Option<Rect> {
    let ink = if instrument { MUTED() } else { TEXT() };
    let fill = BUTTON().lerp_to_gamma(ICON_TOOL(), if instrument { 0.045 } else { 0.015 });
    let text = painter.layout_no_wrap(text.into(), FontId::proportional(12.0), ink);
    let width = (text.size().x + 10.0).max(if flag { 30.0 } else { 50.0 });
    let rect = Rect::from_min_size(pos - vec2(5.0, 10.0), vec2(width, 20.0));
    let bounds = Rect::from_min_max(rect.min, rect.max + vec2(if flag { 7.0 } else { 0.0 }, 0.0));
    let hit = bounds.intersect(painter.clip_rect());
    if !hit.is_positive() {
        return None;
    }
    if flag {
        painter.add(Shape::convex_polygon(
            vec![
                rect.left_top(),
                rect.right_top(),
                rect.right_center() + vec2(7.0, 0.0),
                rect.right_bottom(),
                rect.left_bottom(),
            ],
            fill,
            Stroke::NONE,
        ));
    } else {
        painter.rect_filled(rect, 2, fill);
    }
    painter.galley(rect.center() - text.size() * 0.5, text, ink);
    Some(hit)
}

fn event_menu(app: &mut App, ui: &mut Ui, target: Target) {
    let can_delete = match target {
        Target::Meter(index) => index > 0,
        Target::Tempo(position) => position > 0,
    };
    if ui
        .add_enabled(can_delete, Button::new(crate::i18n::t("删除")).min_size(vec2(72.,24.)))
        .clicked()
    {
        super::tempo_input::finish(app);
        app.commit_lyric();
        match target {
            Target::Meter(index) => app.editor.delete_meter(index),
            Target::Tempo(position) => app.editor.delete_tempo(position),
        }
        ui.close();
    }
}
