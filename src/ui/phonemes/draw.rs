use super::Cell;
use crate::ui::theme::*;
use eframe::egui::*;

pub(super) fn body(painter: &Painter, cell: &Cell, body: Rect, color: Color32) {
    let left = cell.rect.left();
    let right = cell.rect.right();
    if right <= left {
        return;
    }
    let painter = painter.with_clip_rect(body.intersect(painter.clip_rect()));
    let activity = cell.phone.boundary_strength as f32;
    if cell.phone.has_activity {
        let peak = left + (right - left) * cell.phone.boundary_position as f32;
        let height = activity * activity * body.height();
        if peak >= right {
            let x = right - 0.5;
            if x >= body.left() && x <= body.right() {
                painter.vline(x, (body.bottom() - height)..=body.bottom(), Stroke::new(1.0, color));
            }
            return;
        }
        let first = peak.max(body.left());
        let last = right.min(body.right());
        if last <= first {
            return;
        }
        let y = |x: f32| {
            let tail = (right - x) / (right - peak);
            body.bottom() - tail * tail * height
        };
        let visible_fraction = (last - first) / (right - peak);
        let steps = (visible_fraction * (height.max(0.0) * painter.ctx().pixels_per_point()).sqrt())
            .ceil()
            .max(1.0) as usize;
        let mut line = Vec::with_capacity(steps + 2);
        if first == peak {
            line.push(pos2(first, body.bottom()));
        }
        let mut mesh = Mesh::default();
        let fill = color.gamma_multiply(0.16);
        for i in 0..=steps {
            let x = first + (last - first) * i as f32 / steps as f32;
            let top = pos2(x, y(x));
            line.push(top);
            mesh.colored_vertex(top, fill);
            mesh.colored_vertex(pos2(x, body.bottom()), fill);
            if i > 0 {
                let a = (i as u32 - 1) * 2;
                mesh.indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
            }
        }
        painter.add(Shape::mesh(mesh));
        painter.add(Shape::line(line, Stroke::new(1.0, color)));
    } else {
        let y = body.bottom() - (0.5 + 0.5 * cell.phone.strength.clamp(-1.0, 1.0)) * body.height();
        let (fill, edge) = if cell.phone.strength == 0.0 {
            (Color32::from_white_alpha(13), MUTED().gamma_multiply(0.72))
        } else {
            (color.gamma_multiply(0.22), color)
        };
        let level = Rect::from_min_max(pos2(left, y), pos2(right, body.bottom()));
        painter.rect_filled(level, 0, fill);
        painter.hline(left..=right, y, Stroke::new(1., edge));
    }
}
