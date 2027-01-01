mod geometry;
mod commands;
mod range_selection;
pub use range_selection::{has_notes, delete_related, add_anchors, select_all_parameters, select_note_parameters, selection_available};
mod selection;
mod point_drag;
pub use commands::*;
pub use selection::ParameterSelection;
mod script_selection;
pub use script_selection::{script_points,set_script_points};
use selection::{active_lane, editable_bounds, reconcile, editable};
mod gesture;
mod header;
mod rap;
use super::{child, label, state::CurveTool, theme::*, timeline::*};
use crate::{app::App, model::*};
use eframe::egui::*;
pub use gesture::CurveGesture;
pub use rap::RapGesture;

fn selected_family(app:&App)->Option<crate::synthesis::voice::VoiceFamily> {
    if app.editor.current_track().is_instrument(){return None;}
    app.voice_selection().and_then(|key|app.synthesis.library.entry(&key)).and_then(|entry|entry.family)
        .or_else(||app.voice_inventory().and_then(|voice|voice.configuration.as_ref()).map(|config|config.family))
}

pub(super) fn standard_expression_limit(app:&App, parameter:&Parameter)->Option<f64> {
    use crate::synthesis::voice::VoiceFamily;
    if !matches!(parameter,Parameter::Tension|Parameter::Breathiness|Parameter::Gender) {return None;}
    match selected_family(app) {
        // The adapter carries f32 controls into a strict f64 +/-1.2 check.
        // Round inward so an endpoint selected in the UI remains admissible.
        Some(VoiceFamily::R1Std)=>Some(f64::from(f32::from_bits(1.2_f32.to_bits()-1))),
        Some(VoiceFamily::R2Std)=>Some(2.0),
        _=>None,
    }
}

pub(super) fn accepted_parameter_range(app:&App, parameter:&Parameter)->(f64,f64) {
    if app.editor.current_track().is_instrument(){return parameter.range();}
    let (low,high)=parameter.range();
    standard_expression_limit(app,parameter).map_or((low,high),|limit|(low.max(-limit),high.min(limit)))
}

/// Display/edit capability only; imported curves remain intact for validation.
pub(super) fn parameter_unavailable(app: &App, parameter: &Parameter) -> Option<&'static str> {
    if app.editor.current_track().is_instrument(){return (!matches!(parameter,Parameter::Vibrato|Parameter::Loudness|Parameter::Breathiness)).then_some("Unavailable for this instrument");}
    use crate::synthesis::voice::VoiceFamily;
    match (selected_family(app), parameter) {
        (Some(VoiceFamily::R1Std | VoiceFamily::R2Std), Parameter::ToneShift) =>
            Some("Tone shift is unavailable for this voice"),
        (Some(VoiceFamily::R1Std), Parameter::Voicing) =>
            Some("Voicing is unavailable for this voice"),
        _ => None,
    }
}

pub fn end_frame(app: &mut App, ctx: &Context) {
    gesture::end_frame(app,ctx);
    rap::end_frame(app,ctx);
    if app.parameter_lane.owner.as_ref().is_some_and(|owner| {
        let instrument_pitch = owner.lane == 0 && app.editor.current_track().is_instrument()
            && owner.target == Parameter::Pitch;
        !instrument_pitch && parameter_unavailable(app, &owner.target).is_some()
    }) {
        selection::finish_drag(app,false);
        parameter_clear(app);
    }
    selection::end_frame(app,ctx);
}

pub fn show(app: &mut App, ui: &mut Ui, id: u64) {
    let instrument=app.editor.current_track().is_instrument();
    let Some(mut lane) = app.view.lanes.iter().chain(std::iter::once(&app.view.instrument_lanes.curve))
        .find(|l|l.id==id).cloned() else {return;};
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0, PANEL());
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), if instrument {0.0}else{30.0}));
    let mut header_ui = child(ui, header, ("lane-header", id));
    if !instrument {
        let foreground = lane.foreground.clone();
        header::show(app, &mut header_ui, &mut lane);
        if foreground != lane.foreground || ui.input(|i| i.pointer.primary_clicked()
            && i.pointer.interact_pos().is_some_and(|p| header.contains(p))) {
            selection::activate(app, &lane);
        }
    }
    if instrument {app.view.instrument_lanes.curve=lane.clone();}
    else if let Some(target)=app.view.lanes.iter_mut().find(|l|l.id==id) {*target=lane.clone();}
    let unavailable = parameter_unavailable(app, &lane.foreground);
    let canvas = Rect::from_min_max(pos2(rect.left() + GUTTER, header.bottom()), rect.max);
    if canvas.height() < 5.0 {
        return;
    }
    ui.painter().rect_filled(canvas, 0, if instrument { PANEL() } else { CANVAS() });
    let response = ui.interact(
        canvas,
        Id::new(("parameter-canvas", id)),
        Sense::click_and_drag(),
    );
    super::status_bar::navigation(&response, app, super::status_bar::Surface::Parameter {
        tool: None, point: false, instrument,
    });
    if response.clicked() || response.drag_started() || response.secondary_clicked(){app.editor.track_focus=false;}
    scroll(ui, &response, canvas, &mut app.view.piano,10.0..=500.0, app.preferences.navigation);
    let pan=app.view_pan.drag(ui,super::view_pan::Target::Parameter(id),canvas,
        app.gesture.is_none() && app.group_gesture.is_none());
    app.view.piano.start=(app.view.piano.start-f64::from(pan.x)/f64::from(app.view.piano.beat_width)).max(app.view.piano.min_start);
    grid(
        ui,
        canvas,
        &app.view.piano,
        &app.editor.project.time,
        app.view.step(),
    );
    let (min, max) = geometry::lane_range(app,&lane);
    let y_for =
        |value: f64| canvas.bottom() - ((value - min) / (max - min)) as f32 * canvas.height();
    if canvas.height() >= 20.0 {
        let (low_label, high_label) = geometry::labels(app, &lane.foreground, min, max);
        for (value, text) in [(min, low_label), (max, high_label)] {
            let y = y_for(value).clamp(canvas.top() + 10.0, canvas.bottom() - 10.0);
            if instrument {
                ui.painter().text(pos2(canvas.left()-8.0, y), Align2::RIGHT_CENTER, text, FontId::proportional(12.0), MUTED());
            } else {
                label(ui, pos2(rect.left() + 4.0, y), text, MUTED());
            }
        }
    }
    if instrument {
        if lane.foreground == Parameter::Vibrato && canvas.height() >= 38.0 {
            ui.painter().text(pos2(canvas.left()-8.0, y_for(1.0)), Align2::RIGHT_CENTER,
                "1.0 x", FontId::proportional(12.0), MUTED());
        }
        super::group_geometry::instrument_outline(app, ui.painter(), canvas, true);
    }
    if lane.foreground != Parameter::Rap {ui.painter().hline(
        canvas.x_range(),
        y_for(lane.foreground.default_value()),
        Stroke::new(0.5, GRID()),
    );}
    let Some(reference) = app.editor.active_ref().cloned() else {
        return;
    };
    if matches!(lane.foreground, Parameter::VocalMode(_))
        && app
            .editor
            .group()
            .is_some_and(|g| g.automation(&lane.foreground).is_none())
    {
        ui.painter().text(
            canvas.center(),
            Align2::CENTER_CENTER,
            crate::lformat!(
                "尚未为 \"{}\" 设置参数编辑。\n点击开始编辑此唱法。",
                crate::ui::parameter_label(&lane.foreground)
            ),
            FontId::proportional(12.0),
            MUTED(),
        );
        if response.clicked() {
            app.editor.begin(crate::i18n::t("开始编辑唱法曲线"));
            app.editor
                .group_mut()
                .unwrap()
                .automation_mut(&lane.foreground);
            app.editor.finish();
        }
        return;
    }
    reconcile(app);
    if response.clicked() || response.drag_started() || response.secondary_clicked() {
        selection::activate(app, &lane);
        ui.ctx().memory_mut(|memory| {
            if let Some(id)=memory.focused() {memory.surrender_focus(id);}
        });
    }
    let offset = reference.blick_offset;
    let group_clip = if instrument {
        super::group_geometry::clip_rect(&reference, canvas, &app.view.piano)
    } else { canvas };
    if lane.background == Parameter::Rap {rap::show(app,ui,&response,canvas,false);}
    for (parameter, color, editable) in [
        (&lane.background, MUTED(), false),
        (&lane.foreground, crate::ui::theme::accent(ui), true),
    ] {
        if instrument && !editable {continue;}
        if *parameter == Parameter::Rap {continue;}
        let empty=Automation::default();
        let curve = app.editor.group().unwrap().automation(parameter).unwrap_or(&empty);
        let (low, high) = geometry::range(app,parameter, lane.zoom);
        let map = |(t, v): (i64, f64)| {
            pos2(
                x_at(canvas, &app.view.piano, beats(t.saturating_add(offset))),
                canvas.bottom() - ((v - low) / (high - low)) as f32 * canvas.height(),
            )
        };
        let painter = ui
            .painter()
            .with_clip_rect(group_clip.intersect(ui.clip_rect()));
        let left = painter.clip_rect().left().max(canvas.left());
        let right = painter.clip_rect().right().min(canvas.right());
        if left >= right { continue; }
        let time_at = |x| ticks(beat_at(canvas, &app.view.piano, x)).saturating_sub(offset);
        let from = time_at(left);
        let to = time_at(right);
        let start = curve.points.partition_point(|p| p.0 < from);
        let stop = curve.points.partition_point(|p| p.0 <= to);
        let visible = &curve.points[start..stop];
        let default = parameter.default_value() as f32;
        let sample = |t| map((t, f64::from(curve.sample(t, default))));
        let mut line = vec![sample(from)];
        let mut last = from;
        let mut highlights = Vec::new();
        for time in visible.iter().map(|p| p.0).chain(std::iter::once(to)) {
            if time <= last { continue; }
            let begin_vertex = line.len() - 1;
            if !curve.points.is_empty() && curve.mode != "linear"
                && time > curve.points[0].0 && last < curve.points.last().unwrap().0 {
                let length = (sample(time).x - line.last().unwrap().x).abs();
                let steps = ((length / 3.0).ceil() as usize).min(4096);
                for i in 1..steps {
                    let position = i128::from(last) + (i128::from(time) - i128::from(last)) * i as i128 / steps as i128;
                    line.push(sample(position as i64));
                }
            }
            line.push(sample(time));
            if instrument && editable && unavailable.is_none() && lane.tool == CurveTool::Point {
                let upper = curve.points.partition_point(|p| p.0 <= last);
                if (1..curve.points.len()).contains(&upper)
                    && [curve.points[upper - 1].0, curve.points[upper].0].into_iter()
                        .any(|t| selection::contains(app, id, t)) {
                    highlights.push(Shape::line(line[begin_vertex..].to_vec(), Stroke::new(1.0, TEXT())));
                }
            }
            last = time;
        }
        if editable {
            painter.add(Shape::line(line, Stroke::new(1.0, color)));
            painter.extend(highlights);
        } else {
            painter.extend(Shape::dotted_line(&line, color, 3.0, 0.55));
        }
        if editable && unavailable.is_none() && lane.tool == CurveTool::Point {
            for &point in visible {
                let chosen = selection::contains(app, id, point.0);
                let center = map(point);
                if instrument {
                    painter.circle(center, 3.7, if chosen { TEXT() } else { color }, Stroke::new(1.0, PANEL()));
                } else {
                    painter.circle(center, 2.9, color, Stroke::new(1.0, PANEL()));
                    if chosen {
                        painter.circle_stroke(center, 4.9, Stroke::new(0.8, TEXT().gamma_multiply(0.75)));
                    }
                }
            }
        }
    }
    if let Some(reason) = unavailable {
        ui.painter().rect_filled(Rect::from_min_size(canvas.min,vec2(canvas.width(),30.0)),0,PANEL());
        ui.painter().text(canvas.left_top()+vec2(8.0,15.0),Align2::LEFT_CENTER,
            crate::i18n::t(reason),FontId::proportional(12.0),MUTED());
        response.on_hover_text(crate::i18n::t(reason));
        playhead_line(ui,canvas,&app.view.piano,app.editor.transport.position);
        return;
    }
    if standard_expression_limit(app,&lane.foreground).is_some()
        && let Some(curve)=app.editor.group().and_then(|group|group.automation(&lane.foreground)) {
        let (low,high)=accepted_parameter_range(app,&lane.foreground);
        if curve.points.iter().any(|(_,value)|*value<low||*value>high) {
            ui.painter().text(canvas.left_top()+vec2(8.0,15.0),Align2::LEFT_CENTER,
                crate::i18n::t("This curve contains values outside this voice's supported range"),FontId::proportional(12.0),Color32::LIGHT_RED);
        }
    }
    if lane.foreground == Parameter::Rap {
        let y=canvas.center().y+1.0;
        ui.painter().extend(Shape::dotted_line(&[pos2(canvas.left(),y),pos2(canvas.right(),y)], MUTED(), 2.5, 0.5));
        rap::show(app,ui,&response,canvas,true);
        playhead_line(ui,canvas,&app.view.piano,app.editor.transport.position);
        return;
    }
    let point_from = |p: Pos2, app: &App| {
        let time = super::graph_points::time(app, beat_at(canvas, &app.view.piano, p.x)).max(0).saturating_sub(offset);
        let (allowed_low,allowed_high)=accepted_parameter_range(app,&lane.foreground);
        let value = (min + (canvas.bottom() - p.y) as f64 / canvas.height() as f64 * (max - min))
            .clamp(allowed_low,allowed_high);
        (time, value as f32 as f64)
    };
    let nearest = |p: Pos2, app: &App| {
        let points = &app.editor.automation(&lane.foreground)?.points;
        let local_time = |x| ticks(beat_at(canvas, &app.view.piano, x)).saturating_sub(offset);
        let first = points.partition_point(|a| a.0 < local_time(p.x - 8.));
        let end = local_time(p.x + 8.);
        points[first..].iter().take_while(|a| a.0 <= end).filter_map(|&(t, v)| {
            let point = pos2(x_at(canvas, &app.view.piano, beats(t.saturating_add(offset))), y_for(v));
            let d = point.distance_sq(p);
            (d < 64.).then_some((d, t))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, t)| t)
    };
    let press = response.id.with("primary-modifiers");
    if response.contains_pointer() && let Some(mods) = ui.input(|i| i.events.iter().rev().find_map(|e| match e {
            Event::PointerButton { button: PointerButton::Primary, pressed: true, modifiers, .. } => Some(*modifiers),
            _ => None,
        })) {
        ui.data_mut(|d| { d.insert_temp(press, mods); });
    }
    let mods = if response.clicked() || response.drag_started() {
        ui.data(|d| d.get_temp::<Modifiers>(press)).unwrap_or_else(|| ui.input(|i| i.modifiers))
    } else { ui.input(|i| i.modifiers) };
    let temporary_pencil = instrument && lane.tool == CurveTool::Point && mods.command;
    let tool = if temporary_pencil { CurveTool::Pencil } else { lane.tool };
    if ui.rect_contains_pointer(group_clip) {
        let point = response.hover_pos().is_some_and(|p| nearest(p, app).is_some());
        super::status_bar::navigation(&response, app, super::status_bar::Surface::Parameter {
            tool: Some(tool), point, instrument,
        });
    }
    gesture::interaction(app, ui, &response, canvas, &lane, group_clip, tool);
    let point_click = lane.tool == CurveTool::Point && response.clicked();
    let guarded = point_click && temporary_pencil;
    let double = if point_click && !guarded && let Some(pos) = response.interact_pointer_pos() {
        let scope = response.id.with(("point-click", app.editor.instance, reference.id, lane.foreground.key()));
        let now = ui.input(|i| i.time);
        let (delay, distance) = ui.ctx().options(|o| (o.input_options.max_double_click_delay, o.input_options.max_click_dist));
        ui.data_mut(|d| {
            let pair = d.remove_temp::<(Pos2, f64)>(scope).is_some_and(|(last, at)|
                pos.distance(last) <= distance && now - at <= delay);
            if !pair { d.insert_temp(scope, (pos, now)); }
            pair
        })
    } else { false };
    if (double || guarded)
        && let Some(p) = response.interact_pointer_pos().filter(|p| group_clip.contains(*p))
        && (guarded || nearest(p, app).is_none())
    {
        let (t, value) = point_from(p, app);
        let default = lane.foreground.default_value() as f32;
        app.editor.begin(crate::i18n::t("添加参数控制点"));
        let curve = app.editor.group_mut().unwrap().automation_mut(&lane.foreground);
        if guarded {
            let span = (reference.blick_absolute_begin.saturating_sub(offset))..=reference.visible_end().saturating_sub(offset);
            let guards = [t.saturating_sub(QUARTER / 64), t.saturating_add(QUARTER / 64)]
                .map(|x| (x, f64::from(curve.sample(x, default))));
            for (x, y) in guards {
                if span.contains(&x) && curve.points.binary_search_by_key(&x, |p| p.0).is_err() { curve.insert(x, y); }
            }
        }
        curve.insert(t, value);
        app.editor.finish();
        if instrument { app.editor.selected.clear(); }
        selection::select(app, Some(t), false);
    } else if point_click && (instrument || !mods.alt) && let Some(p) = response.interact_pointer_pos() {
        let hit = nearest(p, app);
        if instrument && hit.is_some() { app.editor.selected.clear(); }
        selection::select(app, hit, mods.shift || (!instrument && mods.command));
    }
    if tool == CurveTool::Point && response.drag_started_by(PointerButton::Primary)
        && let Some(p)=ui.input(|i|i.pointer.press_origin())
        && group_clip.contains(p) && let Some(time)=nearest(p,app) {
        if instrument { app.editor.selected.clear(); }
        app.parameter_lane.related = None;
        let mode = if mods.alt { point_drag::DragMode::Copy }
            else if mods.shift { point_drag::DragMode::Value }
            else if mods.command { point_drag::DragMode::Time }
            else { point_drag::DragMode::Move };
        point_drag::begin(app,id,time,mode);
    }
    if lane.tool == CurveTool::Point && (response.dragged_by(PointerButton::Primary) || response.drag_stopped_by(PointerButton::Primary))
        && let Some(p)=response.interact_pointer_pos() {
        let point=point_from(p,app);point_drag::update(app,id,point);
    }
    if lane.tool == CurveTool::Point && response.drag_stopped_by(PointerButton::Primary) {
        selection::finish_drag(app,true);
    }
    if app.preferences.graph_coordinate_entry && app.gesture.is_none() && !app.editor.is_editing() {
        let hit = ui.ctx().pointer_hover_pos().filter(|p| canvas.intersect(ui.clip_rect()).contains(*p))
            .and_then(|p| nearest(p, app))
            .and_then(|time| {
                let points = &app.editor.automation(&lane.foreground)?.points;
                let (_, value) = points[points.binary_search_by_key(&time, |p| p.0).ok()?];
                let beat = beats(time.checked_add(offset)?);
                Some((time, pos2(x_at(canvas, &app.view.piano, beat), y_for(value)), [beat, value]))
            });
        let scope = response.id.with((reference.id, &reference.group_id, lane.foreground.key(), app.editor.revision));
        super::graph_points::edit(ui, scope, hit, [crate::i18n::t("Beat"), "Y"], true, |&old, _, [x, y]| {
            let (lo, hi) = accepted_parameter_range(app, &lane.foreground);
            if x < 0. || x >= beats(i64::MAX) || !(lo..=hi).contains(&y) { return false; }
            let Some(time) = ticks(x).checked_sub(offset) else { return false; };
            let Some(mut curve) = app.editor.automation(&lane.foreground).cloned() else { return false; };
            let Ok(index) = curve.points.binary_search_by_key(&old, |p| p.0) else { return false; };
            if time != old && curve.points.binary_search_by_key(&time, |p| p.0).is_ok() { return false; }
            if curve.points[index] == (time, y) { return true; }
            curve.points.remove(index);
            curve.insert(time, y);
            app.editor.begin(crate::i18n::t("移动参数控制点"));
            if app.editor.replace_automation_points(&lane.foreground, curve.points).is_err() {
                app.editor.cancel();
                return false;
            }
            app.editor.finish();
            selection::activate(app, &lane);
            selection::select(app, Some(time), false);
            true
        });
    }
    crate::ui::chrome::context_menu(&response, |ui| {
        selection::menu(app,ui);
        if ui.button(crate::i18n::t("清空此参数的控制点")).clicked() {
            app.editor.begin(crate::i18n::t("清空参数"));
            app.editor
                .group_mut()
                .unwrap()
                .automation_mut(&lane.foreground)
                .points
                .clear();
            app.editor.finish();
            ui.close();
        }
    });
    playhead_line(ui, canvas, &app.view.piano, app.editor.transport.position);
}
