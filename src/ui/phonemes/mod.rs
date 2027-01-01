mod draw;
mod interaction;
mod preview;
mod tooltip;
use crate::{
    app::App,
    model::beats,
    synthesis::{
        plan::{OwnerId, OwnerInput},
        rendered::RenderedPhone,
    },
    ui::{icons::Icon, theme::*, timeline::*},
};
use eframe::egui::*;
pub use interaction::{PhonemeGesture, end_frame};
use std::{collections::BTreeSet, sync::Arc};

#[derive(Clone)]
struct Cell {
    phone: RenderedPhone,
    input: Arc<OwnerInput>,
    rect: Rect,
    editable: bool,
}
pub fn show(app: &mut App, ui: &mut Ui) {
    let rect = ui.max_rect();
    let(canvas,response)=crate::ui::graph_surface::canvas(ui,rect,Some(Icon::LanePhonemes),"phoneme-canvas");
    super::status_bar::navigation(&response, app, super::status_bar::Surface::Phonemes);
    if response.clicked() || response.drag_started() {
        app.editor.track_focus=false;
        crate::ui::lanes::parameter_deactivate(app);
        app.phoneme_focus=Some((app.editor.track,app.editor.reference));
    }
    scroll(ui, &response, canvas, &mut app.view.piano,10.0..=500.0, app.preferences.navigation);
    let pan=app.view_pan.drag(ui,crate::ui::view_pan::Target::Phonemes,canvas,
        app.gesture.is_none() && app.group_gesture.is_none());
    app.view.piano.start=(app.view.piano.start-f64::from(pan.x)/f64::from(app.view.piano.beat_width)).max(app.view.piano.min_start);
    grid(
        ui,
        canvas,
        &app.view.piano,
        &app.editor.project.time,
        app.view.step(),
    );
    let labels = Rect::from_min_size(canvas.min, vec2(canvas.width(), 32.0));
    ui.painter()
        .hline(canvas.x_range(), labels.bottom(), Stroke::new(0.7, EDGE()));
    let mut cells = Vec::new();
    let pointer = ui.input(|i|i.pointer.hover_pos()).filter(|p|canvas.contains(*p));
    let mut info = None;
    let mut seen = BTreeSet::new();
    let color = crate::ui::track_color::TrackColors::new(app.editor.current_track()).accent;
    for reference in app.editor.current_track().visible_references() {
        let active = app.editor.reference == Some(reference.id);
        let catalog = crate::ui::phoneme_alphabet::GroupCatalog::new(ui.ctx());
        let standard=app.synthesis.resolve_voice(app.editor.current_track(),reference).ok().flatten()
            .and_then(|key|app.synthesis.library.entry(&key)).and_then(|entry|entry.family)
            .is_some_and(|family|family.is_standard());
        let Some(group) = app.editor.project.group(&reference.group_id) else { continue; };
        let from = crate::model::ticks(beat_at(canvas, &app.view.piano, canvas.left()));
        let until = crate::model::ticks(beat_at(canvas, &app.view.piano, canvas.right()));
        for snapshot in app.synthesis.phonemes(OwnerId::new(reference.id)) {
            let input = &snapshot.input;
            let (begin,limit)=input.publication_bounds();
            if until <= begin.0 || limit.is_some_and(|end| from >= end.0) { continue; }
            let preview = preview::prepare(app, ui, &group.notes, snapshot, catalog.for_group(app, reference));
            let seconds = |t| input.tempo.seconds_at(crate::synthesis::plan::GlobalBlick(t));
            for (phone, activity) in preview.visible(seconds(from), seconds(until)) {
                let Some(source) = phone.source else { continue; };
                let Some((now, old)) = preview.indices(source.note_id) else { continue; };
                let note = &group.notes[now];
                if reference.note_range(note).is_none() { continue; }
                let original = &input.notes[old];
                if !crate::ui::phoneme_alphabet::matches(app,reference,note,original,&input.voice) { continue; }
                let start = input.tempo.position_at(phone.start_seconds).0;
                let end = input.tempo.position_at(phone.end_seconds).0;

                if end <= begin.0 || limit.is_some_and(|limit|start>=limit.0) {
                    continue;
                }
                if !seen.insert((reference.id, source.note_id, source.phone_index)) {
                    continue;
                }
                let r = Rect::from_min_max(
                    pos2(x_at(canvas, &app.view.piano, beats(start)), canvas.top()),
                    pos2(x_at(canvas, &app.view.piano, beats(end)), canvas.bottom()),
                );
                if !r.intersects(canvas) {
                    continue;
                }
                let mut phone = phone.clone();
                let attributes = note.attributes.get("phonemes").and_then(|v| v.get(source.phone_index));
                if activity && !phone.has_activity {
                    if let Some(position) = attributes.and_then(|v| v.get("position")).and_then(|v| v.as_f64()) {
                        phone.boundary_position = position.clamp(0.0, 1.0);
                    }
                    if let Some(strength) = attributes.and_then(|v| v.get("activity")).and_then(|v| v.as_f64()) {
                        phone.boundary_strength = strength.clamp(0.0, 1.0);
                    }
                }
                phone.has_activity = activity;
                match crate::ui::phoneme_alphabet::label(app, reference, note, original,
                    input.voice.dictionary.as_ref(), &phone, &catalog) {
                    Ok(value) => phone.token = value,
                    Err(error) => phone.error = Some(Arc::from(error)),
                }
                let editable = active && !standard && phone.error.is_none();
                let painter = ui
                    .painter()
                    .with_clip_rect(canvas.intersect(ui.clip_rect()));
                painter.rect_filled(r.shrink2(vec2(0.5,0.0)), CornerRadius { nw:4, ne:4, sw:0, se:0 }, Color32::from_white_alpha(14));
                if pointer.is_some_and(|p| r.contains(p)) && (active || info.is_none()) {
                    info = Some((cells.len(),reference,note,catalog.for_group(app,reference).cloned()));
                    if active {painter.rect_filled(r,0,Color32::WHITE.gamma_multiply(0.04));}
                }
                let label = r.intersect(labels);
                painter
                    .with_clip_rect(label.intersect(ui.clip_rect()))
                    .text(
                        label.center(),
                        Align2::CENTER_CENTER,
                        crate::ui::phoneme_text::label(&phone.token),
                        FontId::proportional(13.0),
                        if active && !note.phonemes.is_empty() { color } else { MUTED() },
                    );
                let cell = Cell {
                    phone,
                    input: input.clone(),
                    rect: r,
                    editable,
                };
                let activity_edited = attributes.is_some_and(|row| ["activity","position"].iter().any(|key| row.get(*key).is_some_and(|v| v.is_number())));
                draw::body(
                    &painter,
                    &cell,
                    Rect::from_min_max(pos2(canvas.left(), labels.bottom()), canvas.max),
                    if active && (!cell.phone.has_activity || activity_edited) { color } else { MUTED() },
                );
                cells.push(cell);
            }
        }
    }
    let painter = ui.painter().with_clip_rect(canvas.intersect(ui.clip_rect()));
    let mut hovered = None;
    for cell in &cells {
        let r = cell.rect;
        for x in [r.left(), r.right()] {
            painter.vline(x, canvas.y_range(), Stroke::new(1., PANEL()));
        }
        if cell.editable && pointer.is_some_and(|p| r.contains(p)) {
            hovered = Some(r);
        }
    }
    if let Some(r) = hovered {
        for x in [r.left(), r.right()] {
            painter.vline(x, canvas.y_range(), Stroke::new(1., TEXT()));
        }
    }
    if let Some((index,reference,note,table)) = info
        && response.hovered() && !ui.input(|i|i.pointer.any_down())
        && app.gesture.is_none() && !Popup::is_any_open(ui.ctx()) && !app.view_pan.is_active()
    {
        tooltip::show(app, &response, &cells[index].phone, reference, note, table.as_deref());
    }
    interaction::show(app, ui, &response, canvas, &cells);
    playhead_line(ui, canvas, &app.view.piano, app.editor.transport.position);
}

pub fn phoneme_active(app:&App)->bool {
    app.view.phonemes && app.phoneme_focus==Some((app.editor.track,app.editor.reference))
}
pub fn phoneme_deactivate(app:&mut App) { app.phoneme_focus=None; }
