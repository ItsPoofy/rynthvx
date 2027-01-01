use crate::ui::pitch_pixels::{PixelBucket, flush};
use crate::{app::App, model::ticks, ui::timeline};
use eframe::egui::*;

pub(super) fn draw(app: &App, painter: &Painter, canvas: Rect, origin: f64, curves: &[Vec<f32>], selected: &[Rect]) {
    let clip = canvas.intersect(painter.clip_rect());
    if !clip.is_positive() { return; }
    let seconds_at = |px| app.editor.project.time.seconds_at(ticks(
        timeline::beat_at(canvas, &app.view.piano, px)));
    let first = (((seconds_at(clip.left()) - origin) * 200.).floor().max(0.) as usize)
        .saturating_sub(1);
    let last = (((seconds_at(clip.right()) - origin) * 200.).ceil().max(0.) as usize)
        .saturating_add(2).min(curves.iter().map(|curve| curve.len()).max().unwrap_or(0));
    let coordinates: Vec<_> = (first..last)
        .map(|i| super::x(app, canvas, origin + i as f64 / 200.))
        .collect();
    let pixels_per_point = painter.ctx().pixels_per_point();
    let stroke = Stroke::new(1., Color32::from_rgba_unmultiplied(215, 213, 220, 170));
    for curve in curves {
        let mut line = Vec::with_capacity((last.saturating_sub(first))
            .min((clip.width() * pixels_per_point).ceil() as usize * 4 + 8));
        let mut bucket: Option<PixelBucket> = None;
        for (i, &px) in (first..last.min(curve.len())).zip(&coordinates) {
            if px < clip.left() - 2. || px > clip.right() + 2. { continue; }
            let midi = 69. + 12. * (curve[i] / 440.).log2();
            if !midi.is_finite() {
                flush(&mut bucket, &mut line);
                paint(painter, &mut line, stroke, selected);
                continue;
            }
            let point = pos2(px, canvas.top() + (app.view.top_pitch - midi + 0.5) * app.view.row_height);
            let pixel = (px * pixels_per_point).floor() as i64;
            PixelBucket::sample(&mut bucket, &mut line, pixel, i, point);
        }
        flush(&mut bucket, &mut line);
        paint(painter, &mut line, stroke, selected);
    }
}

fn paint(painter: &Painter, points: &mut Vec<Pos2>, stroke: Stroke, selected: &[Rect]) {
    if points.len() < 2 {
        points.clear();
        return;
    }
    let line = std::mem::take(points);
    let ink = Stroke::new(stroke.width, crate::ui::theme::CANVAS());
    let clipped: Vec<_> = selected.iter()
        .filter(|r| r.left() < line.last().unwrap().x && r.right() > line[0].x)
        .map(|r| {
            let from = line.partition_point(|pt| pt.x < r.left()).saturating_sub(1);
            let to = (line.partition_point(|pt| pt.x <= r.right()) + 1).min(line.len());
            (*r, Shape::line(line[from..to].to_vec(), ink))
        })
        .collect();
    painter.add(Shape::line(line, stroke));
    for (rect, shape) in clipped {
        painter.with_clip_rect(rect.intersect(painter.clip_rect())).add(shape);
    }
}
