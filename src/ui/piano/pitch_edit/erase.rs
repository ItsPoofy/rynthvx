use crate::model::{PitchControl, pitch::PitchCurve};
use eframe::egui::{Pos2, Rect};

pub(super) struct Stroke {
    pointer: Pos2,
    previous: Option<f32>,
}

pub(super) struct Motion {
    left: f32,
    right: f32,
}

impl Stroke {
    pub(super) fn new(pointer: Pos2) -> Self {
        Self { pointer, previous: None }
    }

    pub(super) fn advance(&mut self, pointer: Pos2, clip: Rect) -> Option<Motion> {
        let x = pointer.x.floor().clamp(clip.left(), clip.right());
        if self.pointer == pointer {
            return None;
        }
        self.pointer = pointer;
        let previous = self.previous.replace(x);
        if previous == Some(x) {
            return None;
        }
        let start = previous.unwrap_or(x);
        Some(Motion { left: start.min(x), right: start.max(x) })
    }
}

pub(super) fn cut(controls: &mut Vec<PitchControl>, motion: Motion, x_at: impl Fn(i64) -> f32) {
    let Motion { left, right } = motion;
    let mut index = 0;
    while index < controls.len() {
        let PitchControl::Curve(curve) = &mut controls[index] else {
            index += 1;
            continue;
        };
        let Some((first, last)) = curve.range() else {
            index += 1;
            continue;
        };
        let (first, last) = (x_at(first), x_at(last));
        if right <= first || left >= last || !curve.valid() {
            index += 1;
            continue;
        }

        let screen = |i: &(i64, f64)| x_at(curve.pos + i.0);
        let (prefix, suffix, separate) = if left < first {
            (0, curve.points.partition_point(|p| screen(p) <= right), false)
        } else if right >= last {
            (
                curve.points.partition_point(|p| screen(p) < left),
                curve.points.partition_point(|p| screen(p) < right),
                false,
            )
        } else {
            (
                curve.points.partition_point(|p| screen(p) <= left),
                curve.points.partition_point(|p| screen(p) < right),
                true,
            )
        };
        if separate {
            let tail = curve.points.split_off(suffix);
            if prefix > suffix {
                curve.points.extend_from_slice(&tail[..prefix - suffix]);
            } else {
                curve.points.truncate(prefix);
            }
            let right = PitchCurve {
                id: (uuid::Uuid::new_v4().as_u128() as u64).to_string(),
                pos: curve.pos,
                pitch: curve.pitch,
                points: tail,
                extra: curve.extra.clone(),
            };
            controls.insert(index + 1, PitchControl::Curve(right));
            index += 2;
        } else {
            curve.points.drain(prefix..suffix);
            if curve.points.is_empty() {
                controls.remove(index);
            } else {
                index += 1;
            }
        }
    }
}
