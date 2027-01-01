use super::{Gesture, NoteDrag};
use crate::{app::App, model::*, ui::timeline::*};
use eframe::egui::*;
use std::collections::BTreeSet;
pub(super) fn pitch_at(app: &App, rect: Rect, y: f32) -> i32 {
    (app.view.top_pitch - (y - rect.top()) / app.view.row_height).ceil() as i32
}
pub(super) fn create_note(
    app:&mut App, at:i64, duration:i64, pitch:i32, minimum:i64, drawn:bool,
) -> Option<(EntityId, Vec<crate::editor::note_overlap::Neighbor>)> {
    let id=app.editor.add_note(at,duration,pitch)?;
    if !app.editor.current_track().is_instrument() {
        use crate::synthesis::voice::VoiceFamily;
        let rap=app.preferences.new_pitch_mode == NoteMode::Rap
            && app.voice_selection().and_then(|v| app.synthesis.library.entry(&v))
                .is_none_or(|e|matches!(e.family,Some(VoiceFamily::Sv2|VoiceFamily::Sv2Compatible)));
        if let Some(note)=app.editor.group_mut()?.notes.last_mut().filter(|n|n.id==id) {
            note.lyrics.clone_from(&app.preferences.new_lyric);
            if rap {note.musical_type=NoteMode::Rap.id().into();}
        }
    }
    let neighbors=if app.preferences.prevent_note_overlap_drag {
        app.editor.notes().iter().filter(|n|n.id!=id).map(Into::into).collect::<Vec<_>>()
    } else {Vec::new()};
    if !neighbors.is_empty() {
        let polyphonic=app.editor.current_track().is_instrument();
        crate::editor::note_overlap::resolve_create(
            &mut app.editor.group_mut()?.notes, &neighbors,id,minimum,polyphonic,drawn);
    }
    Some((id,neighbors))
}

pub(super) fn start_gesture(
    app: &mut App,
    ui: &Ui,
    rect: Rect,
    groups: &[super::scene::SceneGroup],
    modifiers: Modifiers,
    second_press:bool,
) {
    let Some(origin) = ui.input(|i| i.pointer.press_origin()) else {
        return;
    };
    app.commit_lyric();
    app.editor.track_focus=false;
    let hit = super::scene::hit_note(app, groups, rect, origin);
    let drawing=app.piano_tool==super::Tool::NoteDraw || modifiers.ctrl || second_press;
    let wall_tolerance = if hit.is_none() { 3.0 } else if app.editor.current_track().is_instrument() { 0.25 } else { 1.0 };
    if !drawing && let Some((reference, edge)) = super::scene::group_edge(app, groups, rect, origin, wall_tolerance) {
        let track = app.editor.track;
        let width = app.view.piano.beat_width;
        crate::ui::group_edit::start(app, reference, track, origin, edge, width, false);
    } else if let Some((reference, note)) = hit {
        app.editor.select_reference(app.editor.track, reference.id);
        let r = note.rect;
        if !app.editor.selected.contains(&note.id) {
            app.editor.selected = BTreeSet::from([note.id]);
        }
        let kind = if origin.x > r.right() - 6.0 {
            NoteDrag::Right
        } else if origin.x < r.left() + 6.0 {
            NoteDrag::Left
        } else {
            NoteDrag::Move
        };
        let duplicate = modifiers.alt && !modifiers.ctrl && matches!(kind, NoteDrag::Move);
        app.editor.begin_note_drag(duplicate);
        let (mut indices, mut selected): (Vec<_>,Vec<_>)=app.editor.notes().iter()
            .enumerate().filter(|(_,n)| app.editor.selected.contains(&n.id))
            .map(|(i,n)|(i,n.clone())).unzip();
        let prevent = match kind {
            NoteDrag::Move => app.preferences.prevent_note_overlap_drag && !duplicate,
            _ => app.preferences.prevent_note_overlap_resize && selected.len() == 1,
        };
        let neighbors = if prevent {
            app.editor.notes().iter().filter(|n| !app.editor.selected.contains(&n.id)).map(Into::into).collect()
        } else { Vec::new() };
        let movement=if app.preferences.sync_note_parameters && matches!(kind,NoteDrag::Move) {
            app.editor.group().map(|group|Box::new(crate::editor::note_movement::NoteMovement::capture(group,&selected,duplicate)))
        }else{None};
        if duplicate {
            if app.editor.current_track().is_instrument() {
                crate::editor::note_links::clone_at_origin(
                    &mut app.editor.group_mut().unwrap().notes, &indices, &mut selected,
                );
            } else {
                crate::editor::note_links::renew(&mut selected);
            }
            app.editor.selected = selected.iter().map(|n| n.id).collect();
            let start=app.editor.notes().len();
            indices=(start..start+selected.len()).collect();
            app.editor
                .group_mut()
                .unwrap()
                .notes
                .extend(selected.clone());
        }
        let limits=if matches!(kind,NoteDrag::Move) {
            crate::editor::note_overlap::MoveLimits::new(&neighbors,app.editor.current_track().is_instrument())
        } else {Default::default()};
        app.gesture = Some(Gesture::Notes {
            limits,
            origin,
            notes: selected,
            indices,
            pressed_pitch: note.pitch + reference.pitch_offset,
            neighbors,
            kind,
            anchor: match kind {
                NoteDrag::Right => note.onset + note.duration,
                _ => note.onset,
            },
            movement,
        });
    } else if drawing {
        app.editor.begin(crate::i18n::t("创建音符"));
        let beat = beat_at(rect, &app.view.piano, origin.x);
        let at = ticks(if app.view.snap && !(modifiers.ctrl && modifiers.alt) {
            app.view.snap_beat(beat)
        } else {
            beat
        })
        .max(0);
        let pitch=pitch_at(app, rect, origin.y);
        let minimum=ticks(if app.view.snap && !(modifiers.ctrl && modifiers.alt) {app.view.step()} else {0.01});
        if let Some((id,neighbors)) = create_note(app,at,ticks(app.view.step()),pitch,minimum,true) {
            super::keyboard::audition_edit(app, ui.ctx(), pitch, None);
            let onset = at - app.editor.active_ref().unwrap().blick_offset;
            app.gesture = Some(Gesture::Create { origin, id, onset, neighbors });
        } else {
            app.editor.finish();
        }
    } else {
        let at = ticks(beat_at(rect, &app.view.piano, origin.x));
        if let Some(id) = app.editor.group_at(at) {
            app.editor.select_reference(app.editor.track, id);
        }
        let initial = if modifiers.shift {
            app.editor.selected.clone()
        } else {
            BTreeSet::new()
        };
        app.gesture = Some(Gesture::Select { origin, initial });
    }
}
pub(super) fn update_gesture(app: &mut App, ui: &Ui, rect: Rect) {
    let Some(p) = ui.input(|i| i.pointer.interact_pos()) else {
        return;
    };
    let Some(gesture) = app.gesture.take() else {
        return;
    };
    let modifiers = ui.input(|i| i.modifiers);
    let snapping = app.view.snap && !(modifiers.ctrl && modifiers.alt);
    let minimum = ticks(if snapping { app.view.step() } else { 0.01 });
    let Some(reference) = app.editor.active_ref().cloned() else {
        return;
    };
    match &gesture {
        Gesture::Notes {
            origin,
            notes,
            indices,
            limits,
            pressed_pitch,
            neighbors,
            kind,
            anchor,
            movement,
        } => {
            let raw = ticks((p.x - origin.x) as f64 / app.view.piano.beat_width as f64);
            let mut delta = if snapping {
                ticks(
                    app.view
                        .snap_beat(beats(anchor + reference.blick_offset + raw)),
                ) - reference.blick_offset
                    - anchor
            } else {
                raw
            };
            let mut pitch = ((origin.y - p.y) / app.view.row_height).round() as i32;
            if matches!(kind, NoteDrag::Move) && modifiers.shift {
                delta = 0;
            } else if modifiers.ctrl && !modifiers.alt {
                pitch = 0;
            }
            let min_pitch = notes.iter().map(|n| n.pitch).min().unwrap_or(0);
            let max_pitch = notes.iter().map(|n| n.pitch).max().unwrap_or(127);
            pitch = pitch.clamp(-min_pitch, 127 - max_pitch);
            let min_onset = notes.iter().map(|n| n.onset).min().unwrap_or(0);

            let shortest = notes.iter().map(|n| n.duration).min().unwrap_or(minimum);
            let max_shrink = (shortest - minimum).max(0);
            delta = match kind {
                NoteDrag::Move => delta.max(-min_onset - reference.blick_offset),
                NoteDrag::Left => {
                    delta.clamp((-min_onset - reference.blick_offset).min(0), max_shrink)
                }
                NoteDrag::Right => delta.max(-max_shrink),
            };
            let group_notes=&mut app.editor.group_mut().unwrap().notes;
            if indices.iter().zip(notes).any(|(&i,old)|group_notes.get(i).is_none_or(|n|n.id!=old.id)) {
                app.editor.cancel();
                return;
            }
            for (&i,old) in indices.iter().zip(notes) {
                let n=&mut group_notes[i];
                match kind {
                    NoteDrag::Move => {
                        n.onset = old.onset + delta;
                        n.pitch = old.pitch + pitch;
                    }
                    NoteDrag::Left => {
                        n.onset = old.onset + delta;
                        n.duration = old.duration - delta;
                    }
                    NoteDrag::Right => n.duration = old.duration + delta,
                }
            }
            if !neighbors.is_empty() {
                let polyphonic = app.editor.current_track().is_instrument();
                let group_notes = &mut app.editor.group_mut().unwrap().notes;
                match kind {
                    NoteDrag::Move => delta = limits.resolve(group_notes, neighbors, indices, delta, pitch),
                    NoteDrag::Left | NoteDrag::Right => crate::editor::note_overlap::resolve_resize(group_notes, neighbors, notes, matches!(kind, NoteDrag::Left), minimum, polyphonic),
                }
            }
            if let Some(movement)=movement {
                movement.apply(app.editor.group_mut().unwrap(),delta,pitch);
            }
            if matches!(kind,NoteDrag::Move) {
                super::keyboard::audition_edit(app, ui.ctx(), *pressed_pitch + pitch, Some(*pressed_pitch));
            }
        }
        Gesture::Create { origin, id, onset, neighbors } => {
            let beat = beat_at(rect, &app.view.piano, p.x);
            let end = ticks(if snapping {
                app.view.snap_beat(beat)
            } else {
                beat
            })
            .clamp(reference.blick_absolute_begin, reference.visible_end())
                - reference.blick_offset;
            if let Some(n) = app
                .editor
                .group_mut()
                .unwrap()
                .notes
                .iter_mut()
                .find(|n| n.id == *id)
            {
                n.onset = (*onset).min(end);
                n.duration = (end - onset).abs().max(minimum);
                if (p.x - origin.x).abs() < 2.0 {
                    n.onset = *onset;
                }
            }
            if !neighbors.is_empty() {
                let polyphonic = app.editor.current_track().is_instrument();
                crate::editor::note_overlap::resolve_create(&mut app.editor.group_mut().unwrap().notes, neighbors, *id, minimum, polyphonic,true);
            }
        }
        Gesture::Select { origin, initial } => {
            let r = Rect::from_two_pos(*origin, p);
            let mut selected = initial.clone();
            for n in app.editor.notes() {
                if super::scene::editable_rect(app, rect, &reference, n)
                .is_some_and(|note| note.intersects(r))
                {
                    selected.insert(n.id);
                }
            }
            app.editor.selected = selected;
        }
        Gesture::Parameter { .. } | Gesture::Phoneme(_) | Gesture::Curve(_) | Gesture::Pitch(_) | Gesture::Anchor(_) | Gesture::Rap(_) => {}
    }
    app.gesture = Some(gesture);
}
