// Ported from OpenUtau NotesCanvas, NotesViewModelHitTest and UNote (8ec5dc67).
// Copyright (c) 2018 Jong Wook Kim. See LICENSE-OpenUtau.txt.
use super::*;
use crate::model::TimeAxis;

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub start: i64,
    pub duration: i64,
    pub x: f32,
    pub width: f32,
    pub center: f32,
    pub row: f32,
    pub snapped: f64,
}
impl Layout {
    pub fn tick(self, x: f32) -> f64 {
        f64::from(x - self.x) / f64::from(self.width)
    }
    pub fn x(self, t: f64) -> f32 {
        self.x + self.width * t as f32
    }
    pub fn ms(self, time: &TimeAxis, x: f32) -> f64 {
        (time.seconds_at(
            self.start
                .saturating_add((self.tick(x) * self.duration as f64).round() as i64),
        ) - time.seconds_at(self.start))
            * 1000.
    }
    pub fn position(self, time: &TimeAxis, ms: f64) -> f64 {
        (time.position_at(time.seconds_at(self.start) + ms / 1000.) as f64 - self.start as f64)
            / self.duration as f64
    }
    pub fn point(self, time: &TimeAxis, p: &Point) -> Pos2 {
        pos2(
            self.x(self.position(time, p.ms)),
            self.center - self.row * (p.cents / 100.) as f32,
        )
    }
    pub fn base(self) -> f32 {
        self.center + 2.5 * self.row
    }
    fn toggle(self) -> Pos2 {
        pos2(self.x(1.) - 10., self.center + self.row)
    }
    fn envelope(self, time: &TimeAxis, v: Vibrato) -> ([Pos2; 4], Rect) {
        let start = v.start();
        let y = self.base();
        let top = y - self.row * (v.depth / 50.) as f32;
        let points = [
            pos2(self.x(start), y),
            pos2(self.x(start + v.length * v.fade_in / 10000.), top),
            pos2(self.x(1. - v.length * v.fade_out / 10000.), top),
            pos2(self.x(1.), y),
        ];
        let period = self.position(time, v.period);
        let left = start + period * v.shift / 100.;
        let center = self.center + self.row * 3.;
        let bar = Rect::from_min_max(
            pos2(self.x(left), center - self.row / 6.),
            pos2(self.x(left + period), center + self.row / 6.),
        );
        (points, bar)
    }
    pub fn hit(self, time: &TimeAxis, b: &Bend, v: Vibrato, p: Pos2) -> Option<Hit> {
        let mut last: Option<Pos2> = None;
        for (i, point) in b.points.iter().enumerate() {
            let at = self.point(time, point);
            if (p.x - at.x).abs() < 4. && (p.y - at.y).abs() < 4. {
                if i == 0 && p.x > at.x && at == self.point(time, &b.points[1]) {
                    return Some(Hit::Point(1));
                }
                return Some(Hit::Point(i));
            }
            if let Some(a) = last
                && p.x > a.x
                && p.x < at.x
            {
                if b.points[i - 1].shape != Curve::Spline
                    && (p.y < a.y.min(at.y) - 3. || p.y > a.y.max(at.y) + 3.)
                {
                    break;
                }
                let positions: Vec<_> = b
                    .points
                    .iter()
                    .map(|point| self.position(time, point.ms))
                    .collect();
                let curve = b.segment(&positions, 1., i - 1);
                let dy = self.center - self.row * (curve.y(self.tick(p.x)) / 100.) as f32 - p.y;
                let dx = self.x(curve.x(f64::from((self.center - p.y) / self.row) * 100.)) - p.x;
                let distance = if dx.is_nan() {
                    dy.abs()
                } else {
                    dy.atan2(dx).cos().abs() * dy.abs()
                };
                if distance < 3. {
                    return Some(Hit::Insert(i));
                }
            }
            last = Some(at);
        }
        let near = |at: Pos2, r: f32| (p.x - at.x).abs() < r && (p.y - at.y).abs() < r;
        if near(self.toggle(), 5.) {
            return Some(Hit::Toggle);
        }
        if v.length <= 0. {
            return None;
        }
        let ([start, left, right, _], bar) = self.envelope(time, v);
        if (p.y - bar.center().y).abs() < self.row / 6. {
            if (p.x - bar.right()).abs() < 3. {
                return Some(Hit::Period);
            }
            if bar.contains(p) {
                return Some(Hit::Shift);
            }
        }
        if near(start, 3.) {
            Some(Hit::Start)
        } else if near(left, 3.) {
            Some(Hit::FadeIn)
        } else if near(right, 3.) {
            Some(Hit::FadeOut)
        } else if (p.y - left.y).abs() < 3. && p.x > left.x && p.x < right.x {
            Some(Hit::Depth)
        } else {
            None
        }
    }
    pub fn paint(self, time: &TimeAxis, b: &Bend, v: Vibrato, painter: &Painter, ink: Color32) {
        let clip = painter.clip_rect();
        let stroke = Stroke::new(1., ink);
        let mut prev: Option<Pos2> = None;
        let positions: Vec<_> = b
            .points
            .iter()
            .map(|point| self.position(time, point.ms))
            .collect();
        for (i, point) in b.points.iter().enumerate() {
            let at = self.point(time, point);
            if let Some(a) = prev
                && a.x <= clip.right()
                && at.x >= clip.left()
            {
                let curve = b.segment(&positions, 1., i - 1);
                let mut points = vec![a];
                let mut x = a.x.max(clip.left() - 4.);
                while at.x - a.x >= 5. && x + 4. < at.x && x < clip.right() {
                    x += 4.;
                    points.push(pos2(
                        x,
                        self.center - self.row * (curve.y(self.tick(x)) / 100.) as f32,
                    ));
                }
                points.push(at);
                painter.add(Shape::line(points, stroke));
            }
            painter.circle(
                at,
                2.5,
                if i == 0 && b.snap {
                    ink
                } else {
                    Color32::TRANSPARENT
                },
                stroke,
            );
            prev = Some(at);
        }
        let color = theme::MUTED();
        let pen = Stroke::new(1., color);
        let icon = self.toggle();
        let path = [
            (-6.5, 1.),
            (-6., 1.5),
            (-4.5, 0.),
            (-2., 2.5),
            (0.5, 0.),
            (3., 2.5),
            (6.5, -1.),
            (6., -1.5),
            (4.5, 0.),
            (2., -2.5),
            (-0.5, 0.),
            (-3., -2.5),
        ];
        painter.add(Shape::closed_line(
            path.map(|(x, y)| icon + vec2(x, y)).to_vec(),
            pen,
        ));
        if v.length <= 0. {
            return;
        }
        painter.add(Shape::line(
            vec![
                icon + vec2(-6., 1.),
                icon + vec2(-3., -1.5),
                icon + vec2(-2., 1.5),
                icon + vec2(2., -1.5),
                icon + vec2(3., 1.5),
                icon + vec2(6., -1.),
            ],
            pen,
        ));
        let (points, bar) = self.envelope(time, v);
        painter.add(Shape::line(points.to_vec(), pen));
        for p in &points[..3] {
            painter.circle_filled(*p, 2.5, color);
        }
        painter.rect_stroke(bar.translate(vec2(0., -0.5)), 1, pen, StrokeKind::Middle);
        painter.vline(bar.right() - 2., bar.y_range(), pen);
        let period = self.position(time, v.period);
        let left = points[0].x.max(clip.left());
        let right = points[3].x.min(clip.right());
        if right > left && period > 0. {
            let step = period / 16.;
            let first = ((self.tick(left) - v.start()) / step).floor().max(0.);
            let count = ((self.tick(right) - v.start()) / step - first)
                .ceil()
                .max(1.) as usize;
            let wave = (0..=count)
                .map(|i| {
                    let t = (v.start() + (first + i as f64) * step).min(1.);
                    pos2(
                        self.x(t),
                        self.center - self.row * v.sample(t, period) as f32,
                    )
                })
                .collect();
            painter.add(Shape::line(wave, stroke));
        }
    }
}
