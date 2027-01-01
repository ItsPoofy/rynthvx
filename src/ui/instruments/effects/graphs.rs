use crate::{
    synthesis::effects::equalizer::{Kind, Parameters},
    ui::theme::*,
};
use eframe::egui::*;
use rustfft::num_complex::Complex64;
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};

fn frequency(t: f32) -> f64 {
    (24.0_f64.ln() + f64::from(t.clamp(0., 1.)) * (19000.0_f64 / 24.0).ln()).exp()
}
fn position(f: f64) -> f32 {
    ((f.max(24.) / 24.).ln() / (19000.0_f64 / 24.0).ln()) as f32
}
fn response([a, b, c, m0, m1, m2]: [f64; 6], z: Complex64) -> f64 {
    let a11 = 2. * a - 1.;
    let a12 = -2. * b;
    let a21 = 2. * b;
    let a22 = 1. - 2. * c;
    let determinant = (z - a11) * (z - a22) - a12 * a21;
    let s1 = ((z - a22) * (2. * b) + a12 * (2. * c)) / determinant;
    let s2 = (a21 * (2. * b) + (z - a11) * (2. * c)) / determinant;
    let out = m0 + m1 * b + m2 * c + s1 * (m1 * a + m2 * b) + s2 * (-m1 * b + m2 * (1. - c));
    20. * out.norm().max(1e-12).log10()
}

const SAMPLES: usize = 161;
type Curve = ([[u32; 3]; 4], Arc<[f64; SAMPLES]>);

fn transfer_curve(ui: &Ui, id: Id, bands: &[Parameters; 4]) -> Arc<[f64; SAMPLES]> {
    let key = bands.map(|p| [p.frequency.to_bits(), p.gain.to_bits(), p.q.to_bits()]);
    if let Some((old, curve)) = ui.data(|d| d.get_temp::<Curve>(id))
        && old == key
    {
        return curve;
    }
    static UNIT_CIRCLE: OnceLock<[Complex64; SAMPLES]> = OnceLock::new();
    let z = UNIT_CIRCLE.get_or_init(|| {
        std::array::from_fn(|i| {
            Complex64::from_polar(
                1.,
                std::f64::consts::TAU * frequency(i as f32 / (SAMPLES - 1) as f32) / 48000.,
            )
        })
    });
    let coefficients = bands.map(|p| p.coefficients(48000).map(f64::from));
    let curve = Arc::new(std::array::from_fn(|i| coefficients.iter().map(|&c| response(c, z[i])).sum()));
    ui.data_mut(|d| d.insert_temp(id, (key, curve.clone())));
    curve
}
#[derive(Clone)]
struct Drag {
    index: usize,
    frequency: f64,
    gain: f64,
    frame: u64,
}
pub(super) fn equalizer(
    ui: &mut Ui,
    value: &mut Value,
    coordinate_entry: bool,
    app: &crate::app::App,
    instrument: bool,
) -> usize {
    let selected_id = ui.make_persistent_id("eq-band");
    let drag_id = selected_id.with("drag");
    let mut selected = ui.ctx().data(|d| d.get_temp::<usize>(selected_id)).unwrap_or(1).min(3);
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), if instrument { 128. } else { 148. }),
        Sense::hover(),
    );
    let area = rect.shrink2(vec2(7., 8.));
    let frame = ui.ctx().cumulative_frame_nr();
    let mut drag = ui.ctx().data(|d| d.get_temp::<Drag>(drag_id)).filter(|d| d.frame + 1 >= frame);
    let mut parameters: [Parameters; 4] = std::array::from_fn(|i| {
        let v = if i == 0 { &value["lowShelf"] } else { &value["filters"][i - 1] };
        Parameters {
            kind: if i == 0 { Kind::LowShelf } else { Kind::Peak },
            frequency: super::number(v, "freq", 25.) as f32,
            gain: super::number(v, "gain", 0.) as f32,
            q: if i == 0 { 1. } else { super::number(v, "q", 0.71) as f32 },
        }
    });
    if let Some(d) = &drag {
        parameters[d.index].frequency = d.frequency as f32;
        parameters[d.index].gain = d.gain as f32;
    }
    let y = |gain: f32| area.center().y - gain / 48.0 * area.height();
    let mut hit = None;
    for (i, p) in parameters.iter_mut().enumerate() {
        let point = pos2(lerp(area.x_range(), position(f64::from(p.frequency))), y(p.gain));
        let r = ui.interact(
            Rect::from_center_size(point, Vec2::splat(18.)).intersect(rect),
            selected_id.with(i),
            Sense::click_and_drag(),
        );
        if coordinate_entry && r.hovered() {
            hit = Some((i, point, [f64::from(p.frequency), f64::from(p.gain)]));
        }
        if r.clicked() || r.drag_started() {
            selected = i;
        }
        if r.dragged()
            && let Some(pointer) = r.interact_pointer_pos()
        {
            let f = frequency((pointer.x - area.left()) / area.width());
            let gain = f64::from(((area.center().y - pointer.y) / area.height() * 48.).clamp(-24., 24.));
            drag = Some(Drag { index: i, frequency: f, gain, frame });
            p.frequency = f as f32;
            p.gain = gain as f32;
        }
        if r.drag_stopped()
            && let Some(d) = drag.take()
        {
            let v = if i == 0 { &mut value["lowShelf"] } else { &mut value["filters"][i - 1] };
            v["freq"] = json!(d.frequency as f32);
            v["gain"] = json!(d.gain as f32);
        }
        if r.double_clicked() {
            let v = if i == 0 { &mut value["lowShelf"] } else { &mut value["filters"][i - 1] };
            v["gain"] = json!(0.0);
        }
    }
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        drag = None;
    }
    ui.ctx().data_mut(|d| {
        d.insert_temp(selected_id, selected);
        if let Some(v) = drag {
            d.insert_temp(drag_id, v);
        } else {
            d.remove::<Drag>(drag_id);
        }
    });
    let painter = ui.painter().with_clip_rect(rect);
    graph_background(&painter, rect, instrument);
    if ui.is_enabled() && ui.is_rect_visible(rect) && app.editor.transport.playing {
        let time = app.editor.project.time.seconds_at(app.editor.transport.position);
        let ink = if instrument { accent(ui).linear_multiply(0.12) } else { accent(ui) };
        super::spectrum::paint(ui, &painter, rect, app, time, ink);
    }
    for (f, label) in [(100., "100"), (1000., "1K"), (10000., "10K")] {
        let x = lerp(area.x_range(), position(f));
        painter.vline(x, rect.y_range(), Stroke::new(0.5, BORDER()));
        painter.text(
            pos2(x + 4., rect.bottom() - 5.),
            Align2::LEFT_BOTTOM,
            label,
            FontId::proportional(9.),
            MUTED(),
        );
    }
    let color = if ui.is_enabled() { TEXT() } else { MUTED() };
    if ui.is_rect_visible(rect) {
        let db = transfer_curve(ui, selected_id.with("transfer"), &parameters);
        let curve: Vec<Pos2> = db
            .iter()
            .enumerate()
            .map(|(i, &gain)| pos2(lerp(area.x_range(), i as f32 / (SAMPLES - 1) as f32), y(gain as f32)))
            .collect();
        fill_curve(&painter, &curve, y(0.), accent(ui).linear_multiply(0.10));
        painter.add(Shape::line(curve, Stroke::new(1., color)));
    }
    for (i, p) in parameters.iter().enumerate() {
        let point = pos2(lerp(area.x_range(), position(f64::from(p.frequency))), y(p.gain));
        painter.circle_filled(point, 7., if i == selected && ui.is_enabled() { TEXT() } else { MUTED() });
        if i == 0 {
            painter.line_segment([point - vec2(3., 0.), point + vec2(3., 0.)], Stroke::new(1., CANVAS()));
            painter.line_segment([point - vec2(1., 3.), point + vec2(2., 0.)], Stroke::new(1., CANVAS()));
        } else {
            painter.text(point, Align2::CENTER_CENTER, i.to_string(), FontId::proportional(10.), CANVAS());
        }
    }
    if coordinate_entry {
        crate::ui::graph_points::edit(
            ui,
            selected_id.with("coordinates"),
            hit,
            ["Hz", "dB"],
            true,
            |&i, old, [hz, db]| {
                if !(24.0..=19000.0).contains(&hz) || !(-24.0..=24.0).contains(&db) {
                    return false;
                }
                let p = parameters[i];
                if old != [f64::from(p.frequency), f64::from(p.gain)] {
                    return false;
                }
                selected = i;
                ui.ctx().data_mut(|d| d.insert_temp(selected_id, i));
                let band = if i == 0 { &mut value["lowShelf"] } else { &mut value["filters"][i - 1] };
                if hz != old[0] {
                    band["freq"] = json!(hz as f32);
                }
                if db != old[1] {
                    band["gain"] = json!(db as f32);
                }
                true
            },
        );
    }
    selected
}
fn graph_background(painter: &Painter, rect: Rect, instrument: bool) {
    painter.rect(
        rect,
        4,
        if instrument { PANEL().lerp_to_gamma(BUTTON(), 0.48) } else { CANVAS() },
        Stroke::new(0.5, BUTTON()),
        StrokeKind::Inside,
    );
}
pub(super) fn fill_curve(painter: &Painter, points: &[Pos2], base: f32, ink: Color32) {
    if points.len() < 2 {
        return;
    }
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(points.len() * 2);
    for (i, &point) in points.iter().enumerate() {
        mesh.colored_vertex(point, ink);
        mesh.colored_vertex(pos2(point.x, base), ink);
        if i > 0 {
            let n = 2 * i as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n, n - 1, n + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

#[derive(Clone, Default)]
struct History {
    end: Option<f64>,
    samples: std::collections::VecDeque<(f64, [f32; 2])>,
}
pub(super) fn compressor(
    ui: &mut Ui,
    threshold: f32,
    seconds: Option<f64>,
    instrument: bool,
    meter: impl FnOnce(&Ui, f64) -> [f32; 2],
) -> Option<f32> {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), if instrument { 184. } else { 148. }),
        Sense::hover(),
    );
    let painter = ui.painter().with_clip_rect(rect);
    graph_background(&painter, rect, instrument);
    let y = |db: f32| rect.top() + rect.height() * ((12. - db) / 82.).clamp(0., 1.);
    let id = ui.make_persistent_id("compressor-threshold");
    let draft = id.with("drag");
    let mut dragging = ui.data(|d| d.get_temp::<(f32, f32)>(draft));
    let shown = dragging.map_or(threshold, |(_, db)| db);
    let line =
        Rect::from_center_size(pos2(rect.center().x, y(shown)), vec2(rect.width(), 8.)).intersect(rect);
    let response =
        ui.interact(line, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
    let mut commit = None;
    if response.drag_started() {
        dragging = Some((threshold, threshold));
        response.request_focus();
    }
    if let Some((base, db)) = &mut dragging
        && let Some(delta) = response.total_drag_delta()
    {
        *db = (*base - 82. * delta.y / rect.height()).clamp(-70., 12.);
    }
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        dragging = None;
    }
    if response.drag_stopped() {
        commit = dragging.take().map(|(_, db)| db);
    }
    if response.clicked() {
        response.request_focus();
    }
    if response.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(id, EventFilter { vertical_arrows: true, ..Default::default() })
        });
        let delta = ui.input_mut(|i| {
            let m = i.modifiers;
            let step = if m.shift { 0.1 } else { 1. };
            if i.consume_key(m, Key::ArrowUp) {
                step
            } else if i.consume_key(m, Key::ArrowDown) {
                -step
            } else {
                0.
            }
        });
        if delta != 0. {
            commit = Some((threshold + delta).clamp(-70., 12.));
        }
    }
    let shown = commit.or(dragging.map(|(_, db)| db)).unwrap_or(threshold);
    ui.data_mut(|d| {
        if let Some(v) = dragging {
            d.insert_temp(draft, v);
        } else {
            d.remove::<(f32, f32)>(draft);
        }
    });
    response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), shown as f64, crate::i18n::t("Thresh.")));
    let mut reduction = Vec::new();
    if ui.is_rect_visible(rect) {
        let history_id = id.with("history");
        let interval = 1. / 30.;
        let span = 4.;
        let mut sample = None;
        if let Some(t) = seconds.filter(|t| t.is_finite())
            && ui.is_enabled()
        {
            let last = ui.data(|d| d.get_temp::<Option<f64>>(history_id.with("last")).flatten());
            if last.is_none_or(|s| t < s || t - s >= interval) {
                sample = Some((t, meter(ui, t)));
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(34));
        }
        let points = ui.data_mut(|d| {
            let h = d.get_temp_mut_or_default::<History>(history_id);
            if seconds.is_none() || !ui.is_enabled() {
                h.end = None;
                h.samples.clear();
            }
            if let Some((t, db)) = sample {
                if h.end.is_some_and(|s| t < s || t - s > 0.25) {
                    h.samples.clear();
                }
                h.end = Some(t);
                while h.samples.front().is_some_and(|(s, _)| t - s > span) {
                    h.samples.pop_front();
                }
                h.samples.push_back((t, db));
            }
            let end = h.end;
            let points = h
                .samples
                .iter()
                .map(|(t, v)| {
                    let x = rect.right() - rect.width() * ((end.unwrap_or(*t) - t) / span) as f32;
                    reduction.push(pos2(x, y(v[1])));
                    pos2(x, y(v[0]))
                })
                .collect::<Vec<_>>();
            d.insert_temp(history_id.with("last"), end);
            points
        });
        fill_curve(
            &painter,
            &points,
            rect.bottom(),
            if instrument { accent(ui).linear_multiply(0.12) } else { accent(ui) },
        );
    }
    if ui.is_enabled() {
        let limit = reduction.first().map_or(rect.right(), |p| p.x);
        painter.hline(rect.left()..=limit, y(0.), Stroke::new(1., accent(ui)));
        if reduction.len() >= 2 {
            painter.add(Shape::line(reduction, Stroke::new(1., accent(ui))));
        }
    }
    painter.hline(
        rect.x_range(),
        y(shown),
        Stroke::new(1., if response.hovered() || response.has_focus() { TEXT() } else { MUTED() }),
    );
    commit.filter(|v| *v != threshold)
}
