mod edit;
mod geometry;
use super::{Tool, scene::SceneGroup};
use crate::{
    app::App,
    model::{
        Sv1NoteMode, beats,
        manual_pitch::{Bend, KEY, ManualPitch, Point, Shape as Curve, Vibrato},
    },
    ui::{theme, timeline::x_at},
};
use edit::{Drag, Hit};
use eframe::egui::*;
use geometry::Layout;

#[derive(Clone)]
struct Row {
    id: u64,
    layout: Layout,
    data: ManualPitch,
}
impl Row {
    fn bend(&self) -> Bend {
        let mut b = self.data.bend.clone().unwrap_or_default();
        b.resolve(self.layout.snapped);
        b
    }
    fn vibrato(&self) -> Vibrato {
        self.data.vibrato.unwrap_or(Vibrato {
            length: 0.,
            ..Default::default()
        })
    }
}

#[derive(Default)]
pub(super) struct Overlay {
    rows: Vec<Row>,
    pub captured: bool,
    tip: Option<(Pos2, String)>,
}
impl Overlay {
    pub fn draw(self, app: &App, ui: &Ui, canvas: Rect) {
        let painter = ui.painter_at(canvas);
        let ink = theme::accent(ui).lerp_to_gamma(theme::TEXT(), 0.55);
        for row in self.rows {
            row.layout.paint(
                &app.editor.project.time,
                &row.bend(),
                row.vibrato(),
                &painter,
                ink,
            );
        }
        if let Some((p, text)) = self.tip {
            let galley = painter.layout_no_wrap(text, FontId::proportional(12.), theme::TEXT());
            let pos = pos2(
                (p.x + 6.)
                    .min(canvas.right() - galley.size().x - 5.)
                    .max(canvas.left() + 5.),
                (p.y + 14.)
                    .min(canvas.bottom() - galley.size().y - 5.)
                    .max(canvas.top() + 5.),
            );
            painter.rect_filled(
                Rect::from_min_size(pos, galley.size()).expand(4.),
                3.,
                theme::PANEL(),
            );
            painter.galley(pos, galley, theme::TEXT());
        }
    }
}
fn enabled(app: &App) -> bool {
    if !app.openutau_controls_available()
        || !matches!(app.piano_tool, Tool::NoteSelect | Tool::NoteDraw)
        || app.editor.current_track().is_instrument()
        || app.editor.current_track().is_instrumental()
        || app.editor.is_editing()
        || app.gesture.is_some()
        || app.group_gesture.is_some()
        || app.view_pan.is_active()
        || app.lyric.is_some()
    {
        return false;
    }
    true
}
fn commit(app: &mut App, id: u64, data: ManualPitch) {
    let Ok(value) = serde_json::to_value(&data) else {
        return;
    };
    app.editor.begin("Edit manual pitch");
    if let Some(note) = app
        .editor
        .group_mut()
        .and_then(|g| g.notes.iter_mut().find(|n| n.id == id))
    {
        note.extra.insert(KEY.into(), value);
    }
    app.editor.finish();
}

pub(super) fn interact(
    app: &mut App,
    ui: &mut Ui,
    canvas: Rect,
    response: &Response,
    groups: &[SceneGroup],
) -> Overlay {
    let mut out = Overlay::default();
    let key = response.id.with((
        "manual",
        app.editor.instance,
        app.editor.revision,
        app.editor.track,
        app.editor.reference,
    ));
    let menu = key.with("menu");
    let mut drag = ui.data_mut(|d| d.remove_temp::<Option<Drag>>(key).flatten());
    if !ui.is_enabled() || !enabled(app) {
        return out;
    }
    let Some(group) = groups
        .iter()
        .find(|g| Some(g.reference.id) == app.editor.reference)
    else {
        return out;
    };
    let time = &app.editor.project.time;
    let mut prior = None;
    for n in &group.notes {
        if n.muted() || n.duration <= 0 || group.issues.contains_key(&n.id) {
            continue;
        }
        let Some((start, end)) = group.reference.note_range(n) else {
            continue;
        };
        let pitch = n.transposed(group.reference.pitch_offset);
        let snapped = prior
            .filter(|(t, _)| *t == start)
            .map_or(0., |(_, p): (i64, f64)| (p - pitch) * 100.);
        prior = Some((end, pitch));
        if Sv1NoteMode::from_note(n) != Sv1NoteMode::Manual || !ManualPitch::enabled(&n.extra) {
            continue;
        }
        let x = x_at(canvas, &app.view.piano, beats(start));
        let width = (beats(n.duration) * f64::from(app.view.piano.beat_width)) as f32;
        let row = app.view.row_height;
        if width < 32.0 || row <= super::zoom::MIN_ROW_HEIGHT || app.view.piano.beat_width < 32.0 {
            continue;
        }
        let center = canvas.top() + (app.view.top_pitch + 0.5 - pitch as f32) * row;
        let layout = Layout {
            start,
            duration: n.duration,
            x,
            width,
            center,
            row,
            snapped,
        };
        let active = drag.as_ref().is_some_and(|d| d.note == n.id);
        if !active
            && !n.extra.contains_key(KEY)
            && (x + width + app.view.piano.beat_width < canvas.left()
                || x - app.view.piano.beat_width > canvas.right())
        {
            continue;
        }
        let data = match ManualPitch::read(&n.extra) {
            Ok(d) => d,
            Err(e) => {
                app.status = e;
                continue;
            }
        };
        if !active {
            let first = data.bend.as_ref().map_or(-40., |b| b.points[0].ms);
            let last = data
                .bend
                .as_ref()
                .map_or(40., |b| b.points.last().unwrap().ms);
            if layout.x(layout.position(time, first).min(0.)) > canvas.right()
                || layout.x(layout.position(time, last).max(1.)
                    + data
                        .vibrato
                        .map_or(0., |v| 2. * layout.position(time, v.period)))
                    < canvas.left()
            {
                continue;
            }
        }
        out.rows.push(Row {
            id: n.id,
            layout,
            data,
        });
    }
    let (pointer, press, released, down, cancel, mods) = ui.input(|i| {
        (
            i.pointer.interact_pos(),
            i.pointer.primary_pressed(),
            i.pointer.primary_released(),
            i.pointer.primary_down(),
            i.key_pressed(Key::Escape) || !i.focused,
            i.modifiers,
        )
    });
    let hovered = pointer
        .filter(|p| response.contains_pointer() && canvas.contains(*p))
        .and_then(|p| {
            out.rows.iter().find_map(|row| {
                row.layout
                    .hit(time, &row.bend(), row.vibrato(), p)
                    .map(|h| (row, h, p))
            })
        });
    if response.secondary_clicked()
        && let Some((row, h, at)) = hovered
    {
        ui.data_mut(|d| d.insert_temp(menu, (row.id, h, at)));
    }
    if let Some((id, h, at)) = ui.data(|d| d.get_temp::<(u64, Hit, Pos2)>(menu)) {
        if let Some(row) = out.rows.iter().find(|r| r.id == id) {
            let mut choice = None;
            if response
                .context_menu(|ui| choice = edit::menu(row, h, at, time, ui))
                .is_some()
            {
                out.captured = true;
                if let Some(data) = choice {
                    commit(app, id, data);
                }
                return out;
            }
        }
        ui.data_mut(|d| d.remove::<(u64, Hit, Pos2)>(menu));
    }
    if let Some((row, h, p)) = hovered
        && press
        && drag.is_none()
    {
        drag = Some(Drag::begin(row, h, p, time));
    }
    if let Some(h) = drag
        .as_ref()
        .map(|d| d.hit)
        .or_else(|| hovered.map(|(_, h, _)| h))
    {
        ui.ctx().set_cursor_icon(match h {
            Hit::Depth => CursorIcon::ResizeVertical,
            Hit::Point(_) | Hit::Insert(_) | Hit::Toggle | Hit::Shift => CursorIcon::PointingHand,
            _ => CursorIcon::ResizeHorizontal,
        });
        out.captured = drag.is_some() || !response.dragged();
    }
    if let Some(mut d) = drag
        && let Some(row) = out.rows.iter_mut().find(|r| r.id == d.note)
    {
        d.cancelled |= cancel;
        if !d.cancelled
            && let Some(p) = pointer
        {
            if d.hit != Hit::Toggle
                && (response.dragged_by(PointerButton::Primary)
                    || response.drag_stopped_by(PointerButton::Primary))
            {
                let text = d.update(row.layout, time, p, mods);
                out.tip = Some((p, text));
            }
            if released && (d.hit != Hit::Toggle || response.clicked_by(PointerButton::Primary)) {
                d.finish(row.layout, time);
                if row.data != d.data {
                    commit(app, row.id, d.data.clone());
                    ui.ctx().request_repaint();
                }
            }
            row.data = d.data.clone();
        }
        if down && !released {
            ui.data_mut(|data| data.insert_temp(key, Some(d)));
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Extra, QUARTER, TimeAxis};

    #[test]
    fn flat_manual_note() {
        use crate::model::{Note, Sv1NoteMode};
        let mut n = Note::new(0, QUARTER, 60);
        ManualPitch::initialize(&mut n);
        assert!(!n.extra.contains_key(KEY));
        Sv1NoteMode::Manual.apply(&mut n);
        ManualPitch::initialize(&mut n);
        let data = ManualPitch::read(&n.extra).unwrap();
        assert_eq!(data.vibrato.unwrap().length, 0.);
        assert_eq!(data.bend.unwrap().sample(&[-40., 40.], 500., 15.), 0.);
    }
    #[test]
    fn two_note_edit() {
        let time = TimeAxis::default();
        let l = Layout {
            start: QUARTER,
            duration: QUARTER,
            x: 320.,
            width: 320.,
            center: 100.,
            row: 20.,
            snapped: -200.,
        };
        let mut row = Row {
            id: 2,
            layout: l,
            data: ManualPitch::default(),
        };
        let drag = |row: &mut Row, from: Pos2, to: Pos2| {
            let hit = l
                .hit(&time, &row.bend(), row.vibrato(), from)
                .expect("visible handle");
            let mut d = Drag::begin(row, hit, from, &time);
            d.update(l, &time, to, Modifiers::NONE);
            d.finish(l, &time);
            row.data = d.data;
        };
        drag(&mut row, pos2(294.4, 140.), pos2(210., 180.));
        drag(&mut row, pos2(345.6, 100.), pos2(430., 70.));
        let bend = row.bend();
        assert_eq!(bend.points[0].cents, -200.);
        assert_eq!(bend.points[1].cents, 0.);
        assert!((bend.points[0].ms + 171.875).abs() < 0.01);
        assert!((bend.sample(&[-110., 110.], 320., 0.) + 100.).abs() < 1e-6);
        drag(&mut row, pos2(320., 120.), pos2(330., 80.));
        assert_eq!(row.bend().points.len(), 3);
        drag(&mut row, pos2(330., 80.), pos2(429., 100.));
        assert_eq!(row.bend().points.len(), 2);
        drag(&mut row, pos2(630., 120.), pos2(630., 120.));
        assert_eq!(row.vibrato().length, 75.);
        drag(&mut row, pos2(424., 140.), pos2(460., 140.));
        drag(&mut row, pos2(616., 140.), pos2(580., 140.));
        drag(&mut row, pos2(490., 140.), pos2(490., 121.12));
        assert!((row.vibrato().depth - 72.2).abs() < 0.01);
        drag(&mut row, pos2(512., 160.), pos2(448., 160.));
        assert!((row.vibrato().period - 75.).abs() < 0.01);
        drag(&mut row, pos2(415., 160.), pos2(439., 160.));
        assert!((row.vibrato().shift - 50.).abs() < 0.01);
        drag(&mut row, pos2(400., 150.), pos2(320., 150.));
        assert_eq!(row.vibrato().length, 100.);
        let mut extra = Extra::new();
        extra.insert(KEY.into(), serde_json::json!(row.data));
        assert_eq!(ManualPitch::read(&extra).unwrap(), row.data);
    }
}
