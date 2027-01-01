use super::{
    settings::{Motion, Navigation},
    state::Viewport,
};
use crate::model::{TimeAxis, beats, ticks};
use eframe::egui::*;

mod drawing;
pub mod loop_region;
pub use drawing::{draw_ruler, grid, hover_playhead, playhead, playhead_line};

pub const GUTTER: f32 = 48.0;

fn grid_step(view: &Viewport, step: f64) -> f64 {
    let spacing = f64::from(view.beat_width) * step;
    let skipped = (5.0 / spacing).log2().ceil().max(0.0) as i32;
    step * 2.0_f64.powi(skipped)
}

pub fn snap_arrangement_position(step: Option<f64>, time: &TimeAxis, beat: f64) -> i64 {
    let beat = beat.max(0.0);
    let position = ticks(beat);
    let Some(step) = step else { return position };
    let (bar, start) = time.bar_at(position);

    [ticks((beat / step).round() * step), start, time.bar_position(bar.saturating_add(1))]
        .into_iter()
        .min_by_key(|candidate| candidate.abs_diff(position))
        .unwrap()
}
pub fn x_at(rect: Rect, view: &Viewport, beat: f64) -> f32 {
    rect.left() + ((beat - view.start) * view.beat_width as f64) as f32
}
pub fn beat_at(rect: Rect, view: &Viewport, x: f32) -> f64 {
    view.start + (x - rect.left()) as f64 / view.beat_width as f64
}

pub fn reveal(view: &mut Viewport, width: f32, position: i64) {
    let visible = f64::from(width.max(1.0)) / f64::from(view.beat_width);
    let beat = beats(position).max(view.min_start);

    if beat < view.start {
        view.start = beat;
    } else if beat > view.start + visible {
        view.start = (beat - visible).max(view.min_start);
    }
}

pub fn follow_playhead(ui: &Ui, rect: Rect, view: &mut Viewport, position: i64, playing: bool) {
    if !playing || rect.width() <= 12.0 {
        return;
    }

    let interacting = ui.input(|input| {
        input.pointer.any_down()
            || (input.pointer.hover_pos().is_some_and(|p| rect.contains(p))
                && input.raw.events.iter().any(|event| matches!(event, Event::MouseWheel { .. })))
    });
    if interacting {
        return;
    }
    let visible = f64::from(rect.width() - 8.0) / f64::from(view.beat_width);
    let position = beats(position).max(view.min_start);
    let relative = position - view.start;
    if relative < 0.0 || relative >= visible {
        view.start = (view.start + (relative / visible).floor() * visible).max(view.min_start);
    }
}

fn wheel_distance(unit: MouseWheelUnit, delta: f32, page: f32, line: f32) -> f32 {
    delta
        * match unit {
            MouseWheelUnit::Point => 1.0,
            MouseWheelUnit::Line => line,
            MouseWheelUnit::Page => page,
        }
}

pub fn scroll(
    ui: &Ui,
    response: &Response,
    rect: Rect,
    view: &mut Viewport,
    zoom: std::ops::RangeInclusive<f32>,
    options: Navigation,
) -> f32 {
    if !response.contains_pointer() || !ui.is_enabled() {
        return 0.0;
    }
    ui.input(|i| {
        let mut vertical = 0.0;
        for event in &i.raw.events {
            let Event::MouseWheel { unit, delta, modifiers, .. } = *event else { continue };
            let dx = wheel_distance(unit, delta.x, rect.width(), rect.width() * 0.09375);
            let dy = wheel_distance(unit, delta.y, rect.height(), 24.0);
            let mut shift = dx;
            match options.motion(modifiers) {
                Motion::Zoom if delta.y != 0. => {
                    let x = i.pointer.hover_pos().map_or(rect.center().x, |p| p.x);
                    let anchor = beat_at(rect, view, x);
                    let factor = 1.0 + options.signed(Motion::Zoom, dy) / 128.0;
                    view.beat_width = (view.beat_width * factor).clamp(*zoom.start(), *zoom.end());
                    view.start =
                        (anchor - f64::from((x - rect.left()) / view.beat_width)).max(view.min_start);
                    continue;
                }
                Motion::Horizontal => {
                    shift += wheel_distance(unit, delta.y, rect.width(), rect.width() * 0.09375);
                }
                Motion::Vertical => {
                    if options.diagonal || dy.abs() >= dx.abs() {
                        vertical += dy;
                        if !options.diagonal {
                            shift = 0.0;
                        }
                    }
                }
                _ => {}
            }
            view.start = (view.start
                - f64::from(options.signed(Motion::Horizontal, shift) / view.beat_width))
            .max(view.min_start);
        }
        options.signed(Motion::Vertical, vertical)
    })
}

pub fn header_scroll(ui: &Ui, height: f32, options: Navigation) -> f32 {
    ui.input(|i| {
        options.signed(
            Motion::Vertical,
            i.raw
                .events
                .iter()
                .map(|event| match event {
                    Event::MouseWheel { unit, delta, .. } => wheel_distance(*unit, delta.y, height, 24.0),
                    _ => 0.0,
                })
                .sum(),
        )
    })
}
