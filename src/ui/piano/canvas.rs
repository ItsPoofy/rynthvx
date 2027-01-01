use super::{
    Gesture,
    gestures::{pitch_at, start_gesture, update_gesture},
    lyrics::lyric,
    scene,
};
use crate::{
    app::App,
    model::*,
    ui::{theme::*, timeline::*},
};
use eframe::egui::*;
use std::collections::BTreeSet;

pub fn note_rect(note: &Note, offset: i64, pitch_offset: i32, rect: Rect, app: &App) -> Rect {
    let x = x_at(rect, &app.view.piano, beats(note.onset + offset));
    let y = rect.top() + (app.view.top_pitch - (note.pitch + pitch_offset) as f32) * app.view.row_height;
    Rect::from_min_size(
        pos2(x, y),
        vec2((beats(note.duration) * app.view.piano.beat_width as f64) as f32, app.view.row_height),
    )
}
pub(crate) fn reveal_reference(ctx: &Context, id: EntityId, begin: i64, end: i64) {
    ctx.data_mut(|d| d.insert_temp(Id::new("reveal-piano-reference"), (id, begin, end)));
}
pub fn show(app: &mut App, ui: &mut Ui) {
    let all = ui.max_rect();
    let instrument = app.editor.current_track().is_instrument();
    if ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| all.contains(p))) {
        app.editor.group_focus = false;
        app.editor.track_focus = false;
    }
    ui.painter().rect_filled(all, 0, PANEL());
    let ruler = Rect::from_min_max(
        pos2(all.left() + GUTTER, all.top()),
        pos2(all.right(), all.top() + if instrument { 18.0 } else { 34.0 }),
    );
    let canvas =
        Rect::from_min_max(pos2(ruler.left(), ruler.bottom() + super::header_height(instrument)), all.max);
    crate::ui::scripts::set_viewport(ui.ctx(), "piano", canvas);
    if canvas.height() < 8.0 {
        return;
    }
    if !ui.is_sizing_pass()
        && canvas.width() > 0.
        && let Some(beat) = app.view.opening_note.take()
    {
        let view = &mut app.view.piano;
        let span = f64::from(canvas.width() / view.beat_width);
        if beat >= view.start + span - 0.5 {
            view.start = (beat - 1.0_f64.min(span * 0.25)).max(view.min_start);
        }
    }
    if let Some((id, begin, end)) =
        ui.data_mut(|d| d.remove_temp::<(EntityId, i64, i64)>(Id::new("reveal-piano-reference")))
        && app.editor.reference == Some(id)
    {
        let view = &mut app.view.piano;
        let width = f64::from(canvas.width() / view.beat_width);
        if beats(end) <= view.start || beats(begin) >= view.start + width {
            view.start = beats(begin).max(view.min_start);
        }
    }
    let pan = app.view_pan.drag(
        ui,
        crate::ui::view_pan::Target::Piano,
        Rect::from_min_max(all.min, canvas.max - vec2(6.0, 0.0)),
        app.gesture.is_none() && app.group_gesture.is_none(),
    );
    app.view.piano.start = (app.view.piano.start - pan.x as f64 / app.view.piano.beat_width as f64)
        .max(app.view.piano.min_start);
    let response = ui.interact(canvas, Id::new("piano-canvas"), Sense::click_and_drag());
    let editable = !app.editor.current_track().is_instrumental();
    super::super::status_bar::navigation(&response, app, super::super::status_bar::Surface::Piano {
        tool: app.piano_tool, editable,
    });
    if response.clicked() || response.secondary_clicked() || response.drag_started() {
        app.editor.track_focus = false;
        crate::ui::lanes::parameter_deactivate(app);
        crate::ui::phonemes::phoneme_deactivate(app);
    }
    let vertical = if matches!(app.gesture, Some(Gesture::Pitch(_) | Gesture::Anchor(_))) {
        0.0
    } else if app.view_pan.is_active() {
        pan.y
    } else {
        scroll(ui, &response, canvas, &mut app.view.piano, 10.0..=500.0, app.preferences.navigation)
    };
    app.view.top_pitch = (app.view.top_pitch + vertical / app.view.row_height).clamp(12.0, 127.0);
    follow_playhead(
        ui,
        Rect::from_min_max(ruler.min, canvas.max),
        &mut app.view.piano,
        app.editor.transport.position,
        app.editor.transport.playing
            && app.preferences.navigation.follow_playback
            && app.gesture.is_none()
            && app.group_gesture.is_none()
            && app.audio_drag.is_none()
            && !app.view_pan.is_active(),
    );
    let groups = scene::snapshot(app, ui);
    super::background::draw(app, ui, canvas, &groups);
    super::keyboard::show(app, ui, all, canvas);
    super::scale_guide::draw_tonic_lines(app, ui, canvas);
    grid(
        ui,
        Rect::from_min_max(pos2(ruler.left(), ruler.bottom()), canvas.max),
        &app.view.piano,
        &app.editor.project.time,
        app.view.step(),
    );
    super::portrait::paint(app, ui, canvas);
    let hover_position = loop_region::show(
        ui,
        Id::new("piano-ruler"),
        ruler,
        &app.view.piano,
        &mut app.editor.transport,
        loop_region::RulerOptions {
            marker_step: app.view.snap.then_some(app.view.step()),
            seek_step: (app.view.snap && app.preferences.navigation.snap_playhead)
                .then_some(app.view.step()),
            enabled: !app.view_pan.is_active()
                && app.gesture.is_none()
                && app.group_gesture.is_none()
                && app.audio_drag.is_none(),
        },
    );
    draw_ruler(ui, ruler, &app.view.piano, &app.editor.project.time, app.view.step(), instrument);
    if !app.editor.current_track().is_instrumental()
        && app.group_gesture.is_none()
        && !app.view_pan.is_active()
    {
        if matches!(app.piano_tool, super::Tool::PitchDraw | super::Tool::PitchErase) {
            super::pitch_edit::interaction(app, ui, &response, canvas);
        } else if app.piano_tool == super::Tool::PitchAnchor {
            super::pitch_anchor::interaction(app, ui, &response, canvas);
        } else if instrument && app.piano_tool == super::Tool::NoteErase {
            if response.hovered() && !app.dialog_open() && !Popup::is_any_open(ui.ctx()) {
                crate::ui::edit_cursor::Tool::Eraser.show(ui.ctx());
            }
            if response.clicked_by(PointerButton::Primary)
                && let Some(point) = response.interact_pointer_pos()
                && let Some((reference, note)) = scene::hit_note(app, &groups, canvas, point)
            {
                app.commit_lyric();
                app.editor.select_reference(app.editor.track, reference.id);
                app.editor.selected = BTreeSet::from([note.id]);
                app.editor.delete_selected();
            }
        } else {
            interaction(app, ui, &response, canvas, &groups);
        }
        if app.piano_tool.is_pitch() && app.preferences.graph_coordinate_entry {
            super::pitch_anchor::coordinates::show(app, ui, canvas);
        }
    }
    let groups = scene::snapshot(app, ui);
    super::background_notes::draw(app, ui, canvas);
    super::rendered::waveforms(app, ui, canvas, &groups);
    scene::draw_notes(app, ui, canvas, &groups);
    crate::ui::recording::preview(app, ui, canvas);
    if !app.editor.current_track().is_instrument() {
        super::phonemes::draw(app, ui, canvas, &groups);
    }
    super::rendered::pitch(app, ui, canvas, &groups);
    super::pitch_edit::draw(app, ui, canvas, &groups);
    super::pitch_anchor::draw(app, ui, canvas);
    super::retakes::show(app, ui, canvas, &groups);
    scene::headers(app, ui, canvas, &groups);
    if app.editor.current_track().is_instrument() {
        crate::ui::instruments::articulation_toolbar(app, ui, canvas);
    }
    if let Some(Gesture::Select { origin, .. }) = &app.gesture
        && let Some(p) = ui.input(|i| i.pointer.interact_pos())
    {
        let r = Rect::from_two_pos(*origin, p).intersect(canvas);
        ui.painter().rect_filled(r, 0, crate::ui::theme::accent(ui).gamma_multiply(0.12));
        ui.painter().rect_stroke(r, 0, Stroke::new(1.0, crate::ui::theme::accent(ui)), StrokeKind::Inside);
    }
    if let Some(position) = hover_position {
        hover_playhead(
            ui,
            Rect::from_min_max(ruler.min, canvas.max),
            ruler.bottom(),
            &app.view.piano,
            position,
        );
    }
    playhead(
        ui,
        Rect::from_min_max(ruler.min, canvas.max),
        ruler.bottom(),
        &app.view.piano,
        app.editor.transport.position,
    );
    if !app.editor.current_track().is_instrument()
        && !app.piano_tool.is_pitch()
        && let Some(reference) = app.editor.active_ref().cloned()
    {
        lyric(app, ui, canvas, &reference);
    }
    crate::ui::scrollbars::horizontal(
        ui,
        "piano-scrollbar",
        Rect::from_min_max(
            pos2(canvas.left() + 3.0, all.bottom() - if instrument { 14.0 } else { 12.0 }),
            all.max - vec2(8.0, 0.0),
        ),
        &mut app.view.piano,
        crate::ui::scrollbars::project_end(ui,&app.editor),
        instrument,
    );
    crate::ui::scrollbars::vertical(
        ui,
        Rect::from_min_max(pos2(canvas.right() - 12.0, canvas.top()), canvas.max),
        &mut app.view.top_pitch,
        app.view.row_height,
        instrument,
    );
}
fn interaction(
    app: &mut App,
    ui: &mut Ui,
    response: &Response,
    canvas: Rect,
    groups: &[scene::SceneGroup],
) {
    let mods_id = response.id.with("note-press-modifiers");
    let tap_id = response.id.with(("blank-tap", app.editor.instance, app.editor.track));
    let pressed = ui.input(|i| {
        i.events.iter().rev().find_map(|event| match event {
            Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers }
                if canvas.contains(*pos) =>
            {
                Some((*pos, *modifiers, i.time))
            }
            _ => None,
        })
    });
    if let Some((pos, modifiers, time)) = pressed {
        let (seconds, distance) =
            ui.ctx().options(|o| (o.input_options.max_double_click_delay, o.input_options.max_click_dist));
        let second = ui.data_mut(|d| {
            let second = d
                .remove_temp::<(Pos2, f64)>(tap_id)
                .is_some_and(|(last, at)| time - at <= seconds && last.distance(pos) <= distance);
            d.insert_temp(mods_id, (modifiers, second));
            second
        });
        if second && modifiers.is_none() && response.contains_pointer()
            && scene::hit_note(app, groups, canvas, pos).is_none()
            && (app.editor.current_track().is_instrument() || super::phonemes::hit(app, groups, canvas, pos).is_none())
        {
            let at = ticks(app.view.snap_beat(beat_at(canvas, &app.view.piano, pos.x))).max(0);
            if app.editor.group_at(at).is_some() || app.editor.current_track().visible_references().next().is_none() {
                super::keyboard::audition_edit(app,ui.ctx(),pitch_at(app,canvas,pos.y),None);
            }
        }
    }
    let hit = response.interact_pointer_pos().and_then(|p| scene::hit_note(app, groups, canvas, p));
    if (response.hovered() || response.dragged_by(PointerButton::Primary))
        && !app.dialog_open() && !Popup::is_any_open(ui.ctx())
        && let Some(p) = ui.input(|i| i.pointer.hover_pos()).filter(|p| canvas.contains(*p))
    {
        let drawing = app.piano_tool == super::Tool::NoteDraw || ui.input(|i|i.modifiers.ctrl);
        match app.gesture.as_ref() {
            Some(Gesture::Create { .. }) => crate::ui::edit_cursor::Tool::Pencil.show(ui.ctx()),
            Some(Gesture::Notes {kind:super::NoteDrag::Left|super::NoteDrag::Right,..}) =>
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal),
            Some(_) => {}
            None => {
                let hovered = if response.interact_pointer_pos() == Some(p) {
                    hit
                } else {
                    scene::hit_note(app, groups, canvas, p)
                };
                if let Some((_, note)) = hovered {
                    let edge = (p.x-note.rect.left()).abs() < 6. || (p.x-note.rect.right()).abs() < 6.;
                    if edge {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    }
                    crate::ui::status_bar::note_hint(response, app.editor.current_track().is_instrument(),
                        edge, app.editor.selected.contains(&note.id), !app.editor.selected.is_empty());
                } else if !app.editor.current_track().is_instrument()
                    && super::phonemes::hit(app, groups, canvas, p).is_some()
                {
                    crate::ui::status_bar::phoneme_hint(response, "Phoneme Label", &[("Double Click", "Edit the phonemes")]);
                } else if drawing {
                    crate::ui::edit_cursor::Tool::Pencil.show(ui.ctx());
                } else if scene::group_edge(app,groups,canvas,p,3.).is_some() {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                }
            }
        }
    }
    let (down_mods, second) = ui.data(|d| d.get_temp::<(Modifiers, bool)>(mods_id)).unwrap_or_default();
    let plain = !down_mods.command && !down_mods.shift && !down_mods.alt;
    let double = plain && (response.double_clicked() || second && response.triple_clicked());
    let word_click = plain
        && app.lyric.is_none()
        && !app.editor.current_track().is_instrument()
        && response.triple_clicked();
    if (double || word_click)
        && let Some(p) = response.interact_pointer_pos()
    {
        app.commit_lyric();
        if !app.editor.current_track().is_instrument()
            && let Some((reference, note)) = super::phonemes::hit(app, groups, canvas, p)
        {
            let edit = super::phonemes::edit(app, ui.ctx(), reference, note);
            let id = note.id;
            app.editor.select_reference(app.editor.track, reference.id);
            app.editor.selected = BTreeSet::from([id]);
            app.lyric = Some(edit);
        } else if let Some((reference, note)) = hit {
            app.editor.select_reference(app.editor.track, reference.id);
            app.editor.selected = BTreeSet::from([note.id]);
            app.edit_lyric();
        } else if double {
            app.editor.begin(crate::i18n::t("创建音符"));
            let at = ticks(app.view.snap_beat(beat_at(canvas, &app.view.piano, p.x))).max(0);
            let pitch = pitch_at(app, canvas, p.y);
            let minimum = ticks(if app.view.snap { app.view.step().min(1.) } else { 0.01 });
            if super::gestures::create_note(app, at, QUARTER, pitch, minimum, false).is_some() {
                super::keyboard::audition_edit(app,ui.ctx(),pitch,None);
            } else {
                app.status = crate::i18n::t("请在音符组范围内创建音符，或在编排中插入新的音符组").into();
            }
            app.editor.finish();
        }
    } else if response.clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        app.commit_lyric();
        if let Some((reference, note)) = hit {
            app.editor.select_reference(app.editor.track, reference.id);
            let anchor_key = response.id.with(("note-range-anchor", reference.id));
            let mods = down_mods;
            let keep_selection = !app.editor.current_track().is_instrument()
                && !mods.command
                && app.editor.selected.contains(&note.id);
            if keep_selection {
                if !mods.shift {
                    ui.data_mut(|d| d.insert_temp(anchor_key, note.id));
                }
            } else if mods.shift && !app.editor.selected.is_empty() {
                let anchor = ui.data(|d| d.get_temp::<EntityId>(anchor_key));
                let previous = app.editor.notes().iter().find(|n| Some(n.id) == anchor).or_else(|| {
                    app.editor
                        .notes()
                        .iter()
                        .filter(|n| app.editor.selected.contains(&n.id))
                        .min_by_key(|n| n.onset)
                });
                let from = previous.map_or(note.onset, |n| n.onset);
                let span = from.min(note.onset)..=from.max(note.onset);
                let range: BTreeSet<_> = app
                    .editor
                    .notes()
                    .iter()
                    .filter(|n| span.contains(&n.onset) && reference.note_range(n).is_some())
                    .map(|n| n.id)
                    .collect();
                if mods.command {
                    app.editor.selected.extend(range);
                } else {
                    app.editor.selected = range;
                }
            } else {
                if mods.command {
                    if !app.editor.selected.remove(&note.id) {
                        app.editor.selected.insert(note.id);
                    }
                } else {
                    app.editor.selected = BTreeSet::from([note.id]);
                }
                ui.data_mut(|d| d.insert_temp(anchor_key, note.id));
            }
        } else {
            if down_mods.is_none() {
                let time = ui.input(|i| i.time);
                ui.data_mut(|d| d.insert_temp(tap_id, (p, time)));
            }
            let at = ticks(beat_at(canvas, &app.view.piano, p.x));
            if let Some(id) = app.editor.group_at(at) {
                app.editor.select_reference(app.editor.track, id);
            } else {
                app.editor.select_track(app.editor.track);
            }
            app.editor.selected.clear();
        }
    }
    let menu_id = response.id.with("note-menu-target");
    if response.secondary_clicked() {
        let target = response.interact_pointer_pos().and_then(|p| {
            let (reference, note) = scene::hit_note(app, groups, canvas, p)?;
            app.commit_lyric();
            app.editor.select_reference(app.editor.track, reference.id);
            if !app.editor.selected.contains(&note.id) {
                app.editor.selected = BTreeSet::from([note.id]);
            }
            let raw = beat_at(canvas, &app.view.piano, p.x);
            Some((note.id, ticks(app.view.snap_beat(raw))))
        });
        ui.data_mut(|d| d.insert_temp(menu_id, target));
    }
    if response.secondary_clicked() || response.context_menu_opened() {
        let ix = app.editor.current_track().is_instrument();
        let width =
            (if ix { 358.0_f32 } else { 306. }).min((ui.ctx().content_rect().width() - 14.).max(130.));
        crate::ui::chrome::context_menu(response, |ui| {
            let height = (ui.ctx().content_rect().height() - 16.).max(96.);
            ui.set_width(width);
            ScrollArea::vertical()
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| note_menu(app, ui, menu_id));
        });
    }
    if response.drag_started_by(PointerButton::Primary) {
        start_gesture(app, ui, canvas, groups, down_mods, second);
    }
    if response.dragged_by(PointerButton::Primary) || response.drag_stopped_by(PointerButton::Primary) {
        update_gesture(app, ui, canvas);
    }
    if response.drag_stopped_by(PointerButton::Primary) {
        if let Some(Gesture::Notes { notes, indices, .. }) = &app.gesture
            && app.editor.current_track().is_instrument()
            && let Some(group) = app.editor.group_mut()
        {
            crate::editor::note_links::finish_drag(&mut group.notes, notes, indices);
        }
        app.editor.finish();
        app.gesture = None;
    }
}

fn note_menu(app: &mut App, ui: &mut Ui, menu_id: Id) {
    use crate::ui::{chrome, shortcuts::Command::*};
    let cut = ui.data(|d| d.get_temp::<Option<(EntityId, i64)>>(menu_id).flatten());
    let can_cut = cut.is_some_and(|(id, at)| app.editor.can_split_note_at(id, at));
    if chrome::item(app, ui, SplitNote, can_cut)
        && let Some((id, at)) = cut
    {
        app.editor.split_note_at(id, at);
        ui.close();
    }
    let join = cut.is_some_and(|(id, _)| app.editor.selected.contains(&id)) && app.editor.can_join_notes();
    if chrome::item(app, ui, JoinNotes, join)
        && let Some((id, _)) = cut
    {
        app.editor.join_notes_on(id);
        ui.close();
    }
    chrome::commands(app, ui, &[MuteNotes, FillLyrics, ShiftRight, ShiftLeft]);
    chrome::reset_menu(app, ui);
    chrome::separator(ui);
    crate::ui::retakes::commands(app, ui);
    chrome::separator(ui);
    chrome::commands(app, ui, &[Copy, Cut]);
    if crate::ui::chrome::edit::can_paste(app) {
        chrome::commands(app, ui, &[Paste]);
    }
    chrome::commands(app, ui, &[Delete, SelectNoteParameters]);
    chrome::separator(ui);
    let split = app.editor.selected_note_split();
    if ui.add_enabled(split.is_some(), Button::new(crate::i18n::t("Split Group at This Note"))).clicked()
        && let Some((reference, beat)) = split
    {
        app.commit_lyric();
        app.editor.split_group(reference, beat);
        ui.close();
    }
}
