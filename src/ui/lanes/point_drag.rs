use crate::{app::App, ui::piano::Gesture};

pub(super) struct PointDrag {
    fixed: Vec<(i64, f64)>,
    points: Vec<(i64, f64)>,
    indices: Vec<usize>,
    range: (f64, f64),
    origin: (i64, f64),
    delta: i128,
    mode: DragMode,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DragMode {
    Move,
    Value,
    Time,
    Copy,
}

pub(super) fn begin(app: &mut App, lane: u64, time: i64, mode: DragMode) {
    if app.gesture.is_some() || app.editor.is_editing() {
        return;
    }
    if !app.parameter_lane.selected.contains(&time) {
        super::selection::select(app, Some(time), false);
    }
    let Some(owner) = &app.parameter_lane.owner else { return };
    let Some(curve) = app.editor.automation(&owner.target) else { return };
    if let Err(error) = app.editor.check_automation_target(&owner.target).and_then(|_| curve.validate()) {
        app.error = Some(error);
        return;
    }
    let Ok(hit) = curve.points.binary_search_by_key(&time, |p| p.0) else { return };
    let origin = curve.points[hit];
    let selection = &app.parameter_lane.selected;
    let mut fixed = Vec::with_capacity(if mode == DragMode::Copy {
        curve.points.len()
    } else {
        curve.points.len().saturating_sub(selection.len())
    });
    let mut points = Vec::with_capacity(selection.len());
    let mut indices = Vec::with_capacity(selection.len());
    let mut range = (f64::INFINITY, f64::NEG_INFINITY);
    for (index, &p) in curve.points.iter().enumerate() {
        let selected = selection.contains(&p.0);
        if mode == DragMode::Copy || !selected {
            fixed.push(p);
        }
        if selected {
            indices.push(index);
            points.push(p);
            range.0 = range.0.min(p.1);
            range.1 = range.1.max(p.1);
        }
    }
    app.editor.begin(crate::i18n::t("移动参数控制点"));
    app.parameter_lane.drag = Some(PointDrag { fixed, points, indices, range, origin, delta: 0, mode });
    app.gesture = Some(Gesture::Parameter { lane });
}

pub(super) fn update(app: &mut App, lane: u64, point: (i64, f64)) {
    if !matches!(app.gesture,Some(Gesture::Parameter {lane:active,..}) if active==lane) {
        return;
    }
    let (Some(owner), Some((begin, end))) =
        (&app.parameter_lane.owner, super::selection::editable_bounds(app))
    else {
        return;
    };
    let (low, high) = super::accepted_parameter_range(app, &owner.target);
    let bounded = super::standard_expression_limit(app, &owner.target).is_some();
    let Some(drag) = &mut app.parameter_lane.drag else { return };
    let (Some(first), Some(last)) = (drag.points.first(), drag.points.last()) else { return };
    let time = if drag.mode == DragMode::Value { drag.origin.0 } else { point.0 };
    let lower = i128::from(begin) - i128::from(first.0);
    let upper = i128::from(end) - i128::from(last.0);
    if lower > upper || low - drag.range.0 > high - drag.range.1 {
        return;
    }
    let delta = (i128::from(time) - i128::from(drag.origin.0)).clamp(lower, upper);
    let value = (point.1 - drag.origin.1).clamp(low - drag.range.0, high - drag.range.1);
    let mode = drag.mode;
    let shifted = |time| (i128::from(time) + delta) as i64;
    let changed = |original| {
        if mode == DragMode::Time {
            return original;
        }
        let v = f64::from((original + value) as f32);
        if bounded { v.clamp(low, high) } else { v }
    };

    if mode == DragMode::Copy && delta == 0 {
        if drag.delta == 0 {
            return;
        }
        match app.editor.replace_automation_points(&owner.target, drag.fixed.clone()) {
            Ok(_) => {
                drag.delta = 0;
                app.parameter_lane.selected = drag.points.iter().map(|p| p.0).collect();
            }
            Err(error) => {
                app.error = Some(error);
                super::selection::finish_drag(app, false);
            }
        }
        return;
    }

    if delta == drag.delta
        && value.is_finite()
        && let Some(group) = app.editor.group_mut()
    {
        let curve = group.automation_mut(&owner.target);
        if drag.indices.iter().zip(&drag.points).all(|(&i, p)| {
            changed(p.1).is_finite() && curve.points.get(i).is_some_and(|current| current.0 == shifted(p.0))
        }) {
            for (&i, p) in drag.indices.iter().zip(&drag.points) {
                curve.points[i].1 = changed(p.1);
            }
            return;
        }
    }

    let mut points = Vec::with_capacity(drag.fixed.len() + drag.points.len());
    let mut indices = Vec::with_capacity(drag.points.len());
    let mut stationary = drag.fixed.iter().copied().peekable();
    for &(t, y) in &drag.points {
        let to = shifted(t);
        while let Some(p) = stationary.next_if(|p| p.0 < to) {
            points.push(p);
        }
        if stationary.peek().is_some_and(|p| p.0 == to) {
            return;
        }
        indices.push(points.len());
        points.push((to, changed(y)));
    }
    points.extend(stationary);
    match app.editor.replace_automation_points(&owner.target, points) {
        Ok(_) => {
            drag.delta = delta;
            drag.indices = indices;
            app.parameter_lane.selected = drag.points.iter().map(|p| shifted(p.0)).collect();
        }
        Err(error) => {
            app.error = Some(error);
            super::selection::finish_drag(app, false);
        }
    }
}
