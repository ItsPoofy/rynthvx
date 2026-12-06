use crate::{
    app::App,
    model::{GroupRef, Note},
};
use eframe::egui::{Color32, CornerRadius, Painter, Rect, Shape, Stroke, pos2};

pub(super) struct Marks {
    pub names: Vec<String>,
    pub incoming_slur: bool,
    pub outgoing_slur: Option<usize>,
}

pub(super) fn for_group(app: &App, reference: &GroupRef, notes: &[Note]) -> Vec<Marks> {
    let mut marks: Vec<_> = notes
        .iter()
        .map(|note| Marks {
            names: crate::ui::instruments::effective_articulations(app, reference.id, note),
            incoming_slur: false,
            outgoing_slur: None,
        })
        .collect();
    let eligible: Vec<_> = notes
        .iter()
        .enumerate()
        .filter(|(_, note)| {
            !note.muted() && note.duration > 0 && note.onset.checked_add(note.duration).is_some()
        })
        .map(|(index, _)| index)
        .collect();
    let rows: Vec<_> = eligible
        .iter()
        .map(|&index| {
            let note = &notes[index];
            (
                note.onset,
                note.onset + note.duration,
                f64::from(note.pitch),
            )
        })
        .collect();
    for (left, right) in crate::synthesis::instruments::connected_pairs(&rows) {
        let left = eligible[left];
        let right = eligible[right];
        if marks[left].names.iter().any(|name| name == "Slur") {
            marks[left].outgoing_slur = Some(right);
            marks[right].incoming_slur = true;
        }
    }
    marks
}

pub(super) fn corners(marks: &Marks, rect: Rect) -> CornerRadius {
    let round = (rect.height() * 0.5).round().clamp(2.0, 255.0) as u8;
    CornerRadius {
        nw: if marks.incoming_slur { round } else { 2 },
        sw: if marks.incoming_slur { round } else { 2 },
        ne: if marks.outgoing_slur.is_some() {
            round
        } else {
            2
        },
        se: if marks.outgoing_slur.is_some() {
            round
        } else {
            2
        },
    }
}

pub(super) fn connection(painter: &Painter, left: Rect, right: Rect, color: Color32) {
    let radius = (left.height() * 0.5)
        .min(left.width() * 0.5)
        .min(right.width() * 0.5);
    if radius <= 0.0 {
        return;
    }
    let edge = (left.right() + right.left()) * 0.5;
    let points = [
        pos2(left.right() - radius, left.center().y),
        pos2(edge, left.center().y),
        pos2(edge, right.center().y),
        pos2(right.left() + radius, right.center().y),
    ];
    painter.add(Shape::CubicBezier(
        eframe::egui::epaint::CubicBezierShape::from_points_stroke(
            points,
            false,
            Color32::TRANSPARENT,
            Stroke::new(left.height(), color),
        ),
    ));
}
