use super::{active_lane, parameter_unavailable, selection};
use crate::{
    app::App,
    model::{Parameter, QUARTER},
};
use std::collections::{BTreeMap, BTreeSet};

fn target(app: &App) -> Parameter {
    if !app.editor.current_track().is_instrument()
        && app.parameter_lane.focused
        && let Some(lane) = active_lane(app)
    {
        lane.foreground.clone()
    } else {
        Parameter::Pitch
    }
}

pub fn selection_available(app: &App) -> bool {
    if app.piano_collapsed
        || app.gesture.is_some()
        || app.editor.is_editing()
        || app.editor.current_track().is_instrumental()
        || app.editor.active_ref().is_none()
        || (!app.editor.current_track().is_instrument() && crate::ui::phonemes::phoneme_active(app))
    {
        return false;
    }
    let parameter = target(app);
    selection::editable(app, &parameter)
        && (app.editor.current_track().is_instrument()
            || parameter_unavailable(app, &parameter).is_none())
}

pub fn has_notes(app: &App) -> bool {
    !app.editor.selected.is_empty()
        && app.editor.active_ref().is_some_and(|reference| {
            app.editor.notes().iter().any(|note| {
                app.editor.selected.contains(&note.id) && reference.note_range(note).is_some()
            })
        })
}

fn note_ranges(app: &App) -> Vec<(i64, i64)> {
    let Some(reference) = app.editor.active_ref() else {
        return Vec::new();
    };
    let mut intervals: Vec<_> = app
        .editor
        .notes()
        .iter()
        .filter(|n| app.editor.selected.contains(&n.id))
        .filter_map(|n| reference.note_range(n))
        .map(|(a, b)| {
            (
                a.saturating_sub(reference.blick_offset),
                b.saturating_sub(reference.blick_offset),
            )
        })
        .collect();
    intervals.sort_unstable();
    intervals
}

fn select(app: &mut App, parameter: Parameter, times: BTreeSet<i64>) {
    let reference = app.editor.active_ref().unwrap();
    let lane = if app.editor.current_track().is_instrument() {
        Some(&app.view.instrument_lanes.curve).filter(|l| l.visible && l.foreground == parameter)
    } else {
        active_lane(app)
            .filter(|l| l.foreground == parameter)
            .or_else(|| {
                app.view
                    .lanes
                    .iter()
                    .find(|l| l.visible && l.foreground == parameter)
            })
    };
    app.parameter_lane.owner = Some(selection::Owner {
        track: app.editor.track,
        reference: reference.id,
        group: reference.group_id.clone(),
        lane: lane.map_or(0, |l| l.id),
        target: parameter,
    });
    app.parameter_lane.related = None;
    app.parameter_lane.others.clear();
    app.parameter_lane.anchor = times.first().copied();
    app.parameter_lane.selected = times;
}

fn points_in(app: &App, target: &Parameter, ranges: &[(i64, i64)]) -> BTreeSet<i64> {
    let mut times = BTreeSet::new();
    if let Some(curve) = app.editor.automation(target) {
        for &(a, b) in ranges {
            let begin = curve.points.partition_point(|p| p.0 < a);
            let end = curve.points.partition_point(|p| p.0 <= b);
            times.extend(curve.points[begin..end].iter().map(|p| p.0));
        }
    }
    times
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Scope {
    All,
    Notes,
}

fn parameters(app: &App) -> Vec<Parameter> {
    if app.editor.current_track().is_instrument() {
        return vec![
            Parameter::Pitch,
            Parameter::Vibrato,
            Parameter::Loudness,
            Parameter::Breathiness,
        ];
    }
    let mut parameters: Vec<_> = Parameter::ALL
        .into_iter()
        .filter(|p| selection::editable(app, p) && parameter_unavailable(app, p).is_none())
        .collect();
    if let Some(group) = app.editor.group() {
        parameters.extend(group.vocal_modes.keys().cloned().map(Parameter::VocalMode));
    }
    parameters
}

fn select_ranges(app: &mut App, ranges: &[(i64, i64)], scope: Scope) {
    let foreground = target(app);
    let mut by_parameter: BTreeMap<_, _> = parameters(app)
        .into_iter()
        .filter_map(|p| {
            let times = points_in(app, &p, ranges);
            (!times.is_empty()).then(|| (super::script_selection::key(&p), times))
        })
        .collect();
    let points = by_parameter
        .remove(&super::script_selection::key(&foreground))
        .unwrap_or_default();
    select(app, foreground, points);
    app.parameter_lane.others = by_parameter;
    app.parameter_lane.related = Some((
        scope,
        app.editor.instance,
        app.editor.revision,
        app.editor.selected.clone(),
    ));
}

pub fn select_all_parameters(app: &mut App) {
    if !selection_available(app) {
        return;
    }
    let reference = app.editor.active_ref().unwrap();
    let range = (
        reference
            .blick_absolute_begin
            .saturating_sub(reference.blick_offset),
        reference
            .visible_end()
            .saturating_sub(reference.blick_offset),
    );
    select_ranges(app, &[range], Scope::All);
}

pub fn select_note_parameters(app: &mut App) {
    if !selection_available(app) {
        return;
    }
    let ranges = note_ranges(app);
    if ranges.is_empty() {
        return;
    }
    select_ranges(app, &ranges, Scope::Notes);
}

pub fn add_anchors(app: &mut App) {
    if !selection_available(app) {
        return;
    }
    let ranges = note_ranges(app);
    if ranges.is_empty() {
        return;
    }
    let parameter = target(app);
    app.editor.begin("Add Anchor Points");
    let curve = app.editor.group_mut().unwrap().automation_mut(&parameter);
    let default = parameter.default_value() as f32;
    let mut times = BTreeSet::new();
    for (a, b) in ranges {
        let duration = b.saturating_sub(a);
        let positions = if duration <= QUARTER / 4 {
            [a + duration / 2; 2]
        } else {
            [a + QUARTER / 8, b - QUARTER / 8]
        };
        let pair = positions.map(|t| (t, curve.sample(t, default)));
        for (time, value) in pair {
            if times.insert(time) && curve.points.binary_search_by_key(&time, |p| p.0).is_err() {
                curve.insert(time, f64::from(value));
            }
        }
    }
    app.editor.finish();
    select(app, parameter, times);
}

pub fn delete_related(app: &mut App) -> bool {
    let Some((scope, editor, revision, selection)) = app.parameter_lane.related.as_ref() else {
        return false;
    };
    if *editor != app.editor.instance
        || *revision != app.editor.revision
        || selection != &app.editor.selected
    {
        super::parameter_clear(app);
        return false;
    }
    if !selection_available(app)
        || !app.parameter_lane.owner.as_ref().is_some_and(|owner| {
            owner.track == app.editor.track
                && Some(owner.reference) == app.editor.reference
                && app
                    .editor
                    .active_ref()
                    .is_some_and(|r| r.group_id == owner.group)
        })
    {
        return false;
    }
    let notes: BTreeSet<_> = app
        .editor
        .notes()
        .iter()
        .filter(|n| {
            app.editor.selected.contains(&n.id)
                && app
                    .editor
                    .active_ref()
                    .is_some_and(|r| r.note_range(n).is_some())
        })
        .map(|n| n.id)
        .collect();
    if *scope == Scope::Notes && notes.is_empty() {
        return false;
    }
    let ranges = if *scope == Scope::Notes && !app.editor.current_track().is_instrument() {
        app.editor.selected_automation_ranges()
    } else {
        Vec::new()
    };
    let mut selected = std::mem::take(&mut app.parameter_lane.others);
    let owner = app.parameter_lane.owner.as_ref().unwrap();
    selected.insert(
        super::script_selection::key(&owner.target),
        std::mem::take(&mut app.parameter_lane.selected),
    );
    super::parameter_clear(app);
    if notes.is_empty() && selected.values().all(BTreeSet::is_empty) {
        return false;
    }
    app.editor.selected.clear();
    app.editor.begin(crate::i18n::t("Delete"));
    let group = app.editor.group_mut().unwrap();
    crate::editor::note_links::delete(&mut group.notes, &notes);
    for (key, times) in selected {
        if times.is_empty() {
            continue;
        }
        let curve = if let Some(mode) = key.strip_prefix("vocalMode_") {
            group.vocal_modes.get_mut(mode)
        } else {
            group.parameters.get_mut(&key)
        };
        let Some(curve) = curve else {
            continue;
        };
        if ranges.is_empty() {
            curve.points.retain(|p| !times.contains(&p.0));
        } else {
            let default = Parameter::ALL
                .iter()
                .find(|p| p.key() == key)
                .map_or(0.0, |p| p.default_value() as f32);
            for &(left, end) in &ranges {
                let right = end - 1;
                let guards = [left, right].map(|x| (x, f64::from(curve.sample(x, default))));
                curve.points.retain(|p| p.0 < left || p.0 >= end);
                for (x, y) in guards {
                    curve.insert(x, y);
                }
            }
        }
    }
    if !ranges.is_empty() {
        group.pitch_controls.retain(|control| {
            let bounds = match control {
                crate::model::PitchControl::Point(p) => Some((p.pos, p.pos)),
                crate::model::PitchControl::Curve(c) => c.range(),
                _ => None,
            };
            !bounds.is_some_and(|(l, r)| ranges.iter().any(|&(a, b)| a <= l && r < b))
        });
    }
    app.editor.finish();
    true
}
