use crate::{
    model::{GroupRef, Note, beats},
    ui::{state::Viewport, timeline::x_at},
};
use eframe::egui::*;

use std::ops::Range;

pub(in crate::ui) struct PitchWindows {
    all: Vec<Range<f64>>,
}

impl PitchWindows {
    pub fn new(reference: &GroupRef, notes: &[Note], time: &crate::model::TimeAxis) -> Self {
        let mut ordered = Vec::new();
        for note in notes.iter().filter(|n| !n.muted()) {
            if let Some((start, end)) = reference.note_range(note) {
                let span = time.seconds_at(start) - 0.045..time.seconds_at(end) + 0.045;
                ordered.push(span);
            }
        }
        ordered.sort_unstable_by(|a, b| a.start.total_cmp(&b.start));
        Self {
            all: Self::merge(ordered),
        }
    }

    pub fn visible(&self, from: f64, until: f64) -> &[Range<f64>] {
        let first = self.all.partition_point(|r| r.end <= from);
        let end = self.all.partition_point(|r| r.start < until);
        &self.all[first..end.max(first)]
    }

    fn merge(spans: impl IntoIterator<Item = Range<f64>>) -> Vec<Range<f64>> {
        let mut result: Vec<Range<f64>> = Vec::new();
        for span in spans {
            if let Some(prev) = result.last_mut()
                && span.start <= prev.end
            {
                prev.end = prev.end.max(span.end);
            } else {
                result.push(span);
            }
        }
        result
    }
}

pub fn group_rect(reference: &GroupRef, canvas: Rect, view: &Viewport) -> Rect {
    let left = x_at(canvas, view, beats(reference.blick_absolute_begin));
    let right = if reference.blick_absolute_end < 0 {
        canvas.right()
    } else {
        x_at(canvas, view, beats(reference.blick_absolute_end))
    };
    Rect::from_min_max(pos2(left, canvas.top()), pos2(right, canvas.bottom()))
}
pub fn clip_rect(reference: &GroupRef, canvas: Rect, view: &Viewport) -> Rect {
    group_rect(reference, canvas, view).intersect(canvas)
}
pub fn visible_note_rect(
    note: &Note,
    reference: &GroupRef,
    canvas: Rect,
    view: &Viewport,
    top_pitch: f32,
    row_height: f32,
) -> Option<Rect> {
    let (start, end) = reference.note_range(note)?;
    let (high, low) = note.row(reference.pitch_offset);
    let y = canvas.top() + (top_pitch - high) * row_height;
    let row_height = row_height * (high - low);
    let rect = Rect::from_min_max(
        pos2(x_at(canvas, view, beats(start)), y),
        pos2(x_at(canvas, view, beats(end)), y + row_height),
    )
    .intersect(canvas);
    (rect.is_positive()).then_some(rect)
}

pub fn label_rect(group: Rect, canvas: Rect, width: f32) -> Option<Rect> {
    let width = width.min(group.width());
    let left = group.left().max(canvas.left()).min(group.right() - width);
    let tag = Rect::from_min_size(pos2(left, canvas.top() - 20.0), vec2(width, 20.0));
    (tag.width() > 0.0 && tag.right() > canvas.left() && tag.left() < canvas.right()).then_some(tag)
}

pub fn instrument_outline(app: &crate::app::App, painter: &Painter, canvas: Rect, bottom: bool) {
    let Some(reference) = app.editor.active_ref() else {
        return;
    };
    let span = group_rect(reference, canvas, &app.view.piano);
    if !span.intersects(canvas) {
        return;
    }
    let accent = super::track_color::TrackColors::new(app.editor.current_track()).accent;
    let stroke = Stroke::new(1.0, accent.gamma_multiply(0.66));
    let painter = painter.with_clip_rect(canvas.intersect(painter.clip_rect()));
    let top = span.top() - 4.0;
    let end = if bottom {
        span.bottom()
    } else {
        span.bottom() + 4.0
    };
    let right = if reference.blick_absolute_end < 0 {
        canvas.right() + 4.0
    } else {
        span.right()
    };
    let frame = Rect::from_min_max(pos2(span.left(), top), pos2(right, end));
    painter.rect_stroke(frame, 3, stroke, StrokeKind::Inside);
}
