// Rust translation of OpenUtau NoteEditStates.cs (8ec5dc67).
// Copyright (c) 2018 Jong Wook Kim. See LICENSE-OpenUtau.txt.
use super::*;
use crate::model::TimeAxis;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Hit {
    Point(usize),
    Insert(usize),
    Toggle,
    Start,
    FadeIn,
    FadeOut,
    Depth,
    Period,
    Shift,
}
#[derive(Clone)]
pub(super) struct Drag {
    pub note: u64,
    pub hit: Hit,
    pub data: ManualPitch,
    origin: Pos2,
    initial_shift: f64,
    pub cancelled: bool,
}
impl Drag {
    pub fn begin(row: &Row, mut hit: Hit, origin: Pos2, time: &TimeAxis) -> Self {
        let mut data = row.data.clone();
        if let Hit::Insert(i) = hit {
            let mut b = row.bend();
            b.points.insert(
                i,
                Point {
                    ms: row.layout.ms(time, origin.x),
                    cents: f64::from((row.layout.center - origin.y) / row.layout.row) * 100.,
                    shape: Curve::Smooth,
                },
            );
            data.bend = Some(b);
            hit = Hit::Point(i);
        }
        Self {
            note: row.id,
            hit,
            data,
            origin,
            initial_shift: row.vibrato().shift,
            cancelled: false,
        }
    }
    pub fn update(&mut self, l: Layout, time: &TimeAxis, p: Pos2, m: Modifiers) -> String {
        if let Hit::Point(i) = self.hit {
            let b = self.data.bend.get_or_insert_with(Bend::default);
            b.resolve(l.snapped);
            let last = b.points.len() - 1;
            let mut ms = l.ms(time, p.x).clamp(-3600000., 3600000.);
            if i > 0 {
                ms = ms.max(b.points[i - 1].ms);
            }
            if i < last {
                ms = ms.min(b.points[i + 1].ms);
            }
            let raw = f64::from((l.center - p.y) / l.row);
            let cents = if i == last {
                0.
            } else if i == 0 && b.snap {
                l.snapped
            } else if m.ctrl {
                raw.round() * 100.
            } else if m.alt && m.shift && last > 1 {
                b.points[i + 1].cents
            } else if m.shift && last > 1 && i > 0 {
                b.points[i - 1].cents
            } else {
                raw * 100.
            };
            b.points[i].ms = ms;
            b.points[i].cents = cents.clamp(-12800., 12800.);
            return format!("{ms:.1} ms, {cents:.0} ct");
        }
        let Some(v) = self.data.vibrato.as_mut() else {
            return String::new();
        };
        let pos = l.tick(p.x);
        let percent = |n: f64| n.clamp(0., 100.);
        let value = match self.hit {
            Hit::Start => {
                v.length = percent((1. - pos) * 100.);
                v.length
            }
            Hit::FadeIn => {
                v.fade_in = percent((pos - v.start()) * 10000. / v.length);
                v.fade_out = v.fade_out.min(100. - v.fade_in);
                v.fade_in
            }
            Hit::FadeOut => {
                v.fade_out = percent((1. - pos) * 10000. / v.length);
                v.fade_in = v.fade_in.min(100. - v.fade_out);
                v.fade_out
            }
            Hit::Depth => {
                v.depth = (f64::from((l.base() - p.y) / l.row) * 50.).clamp(5., 200.);
                return format!("{:.1} ct", v.depth);
            }
            Hit::Period => {
                v.period = ((l.ms(time, p.x) - l.ms(time, l.x(v.start()))) / (1. + v.shift / 100.))
                    .clamp(5., 500.);
                return format!("{:.1} ms", v.period);
            }
            Hit::Shift => {
                v.shift = percent(
                    self.initial_shift
                        + (pos - l.tick(self.origin.x)) * 100.
                            / l.position(time, v.period).max(f64::EPSILON),
                );
                v.shift
            }
            _ => return String::new(),
        };
        format!("{value:.0}%")
    }
    pub fn finish(&mut self, l: Layout, time: &TimeAxis) {
        match self.hit {
            Hit::Toggle => {
                let v = self.data.vibrato.get_or_insert(Vibrato {
                    length: 0.,
                    ..Default::default()
                });
                v.length = if v.length > 0. {
                    0.
                } else {
                    Vibrato::default().length
                };
            }
            Hit::Point(i) => {
                if let Some(b) = &mut self.data.bend
                    && i > 0
                    && i + 1 < b.points.len()
                {
                    let at = l.point(time, &b.points[i]);
                    if [i - 1, i + 1]
                        .iter()
                        .any(|&j| l.point(time, &b.points[j]).distance_sq(at) < 64.)
                    {
                        b.points.remove(i);
                    }
                }
            }
            _ => {}
        }
    }
}
pub(super) fn menu(
    row: &Row,
    hit: Hit,
    at: Pos2,
    time: &TimeAxis,
    ui: &mut Ui,
) -> Option<ManualPitch> {
    let mut data = row.data.clone();
    if let Hit::Point(i) | Hit::Insert(i) = hit {
        let mut bend = row.bend();
        if i == 0
            && ui
                .checkbox(&mut bend.snap, "Snap to previous note")
                .changed()
        {
            data.bend = Some(bend);
            ui.close();
            return Some(data);
        }
        if matches!(hit, Hit::Point(_))
            && i > 0
            && i + 1 < bend.points.len()
            && ui.button("Delete point").clicked()
        {
            bend.points.remove(i);
            data.bend = Some(bend);
            ui.close();
            return Some(data);
        }
        let index = if matches!(hit, Hit::Insert(_)) {
            i - 1
        } else {
            i
        };
        if index + 1 < bend.points.len() {
            let mut selected = None;
            ui.menu_button(crate::i18n::t("Shape"), |ui| {
                ui.set_width(156.);
                for (shape, label) in [
                    (Curve::Smooth, "Ease in and out"),
                    (Curve::Linear, "Linear"),
                    (Curve::In, "Ease in"),
                    (Curve::Out, "Ease out"),
                    (Curve::Spline, "Spline"),
                ] {
                    if crate::ui::choice_row(
                        ui,
                        crate::i18n::t(label),
                        bend.points[index].shape == shape,
                    )
                    .clicked()
                    {
                        selected = Some(shape);
                    }
                }
            });
            if let Some(shape) = selected {
                bend.points[index].shape = shape;
                data.bend = Some(bend);
                ui.close();
                return Some(data);
            }
        }
        if matches!(hit, Hit::Insert(_)) && ui.button(crate::i18n::t("Add point")).clicked() {
            ui.close();
            return Some(Drag::begin(row, hit, at, time).data);
        }
    }
    if ui.button(crate::i18n::t("Disable OpenUtau Pitch Editing")).clicked() {
        data.enabled = false;
        ui.close();
        return Some(data);
    }
    None
}
