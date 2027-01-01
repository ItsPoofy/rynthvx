use super::{group_edit, theme::*, timeline::*, track_color::TrackColors};
use crate::{app::App, editor::GroupEdit, model::*};
use eframe::egui::*;

use std::{collections::HashMap, ops::Range, sync::Arc};

mod reorder;

struct NoteMark {
    start: i64,
    end: i64,
    prefix_end: i64,
    pitch: i32,
}

struct Overview {
    notes: Vec<NoteMark>,
    middle_pitch: i64,
    spread: f32,
}

impl Overview {
    fn new(group: &Group, reference: &GroupRef) -> Self {
        let mut notes: Vec<_> = group
            .notes
            .iter()
            .filter_map(|note| {
                let (start, end) = reference.note_range(note)?;
                Some(NoteMark { start, end, prefix_end: end, pitch: note.pitch })
            })
            .collect();
        notes.sort_unstable_by_key(|n| n.start);
        let mut end = i64::MIN;
        let mut sum = 0_i64;
        for n in &mut notes {
            end = end.max(n.end);
            n.prefix_end = end;
            sum += i64::from(n.pitch);
        }
        let middle_pitch = sum.div_euclid(notes.len().max(1) as i64);
        let spread = notes
            .iter()
            .map(|n| (i64::from(n.pitch) - middle_pitch).abs())
            .max()
            .unwrap_or_default()
            .max(1) as f32;
        Self { notes, middle_pitch, spread }
    }

    fn visible(&self, start: i64, end: i64) -> &[NoteMark] {
        let a = self.notes.partition_point(|n| n.prefix_end <= start);
        let b = self.notes.partition_point(|n| n.start < end);
        &self.notes[a..b.max(a)]
    }
}

struct TrackRow {
    track: Track,
    groups: Vec<(usize, String, Overview)>,
}

fn rows(app: &App, ui: &Ui, range: Range<usize>) -> Arc<[TrackRow]> {
    use super::piano::Gesture;
    type Snapshot = ((EntityId, u64, usize, usize, Option<EntityId>), Arc<[TrackRow]>);
    let editor = &app.editor;
    let created = match app.gesture.as_ref() {
        Some(Gesture::Create { id, .. }) => Some(*id),
        _ => None,
    };
    let key = (editor.instance, editor.revision, range.start, range.end, created);
    let id = ui.id().with("arrangement-rows");
    if (!editor.is_editing() || app.gesture.is_some() || editor.has_performance_edit())
        && let Some((stored, value)) = ui.data(|d| d.get_temp::<Snapshot>(id))
        && stored == key
    {
        return value;
    }

    let project = &editor.project;
    let index: HashMap<_, _> = project
        .library
        .iter()
        .chain(project.tracks.iter().map(|t| &t.main_group))
        .rev()
        .map(|g| (g.uuid.as_str(), g))
        .collect();
    let view: Arc<[TrackRow]> = project.tracks[range]
        .iter()
        .map(|track| {
            let groups = track
                .references()
                .enumerate()
                .filter(|(i, _)| *i > 0 || !track.main_group.notes.is_empty())
                .filter_map(|(i, r)| {
                    let group = index.get(r.group_id.as_str())?;
                    Some((i, group.name.clone(), Overview::new(group, r)))
                })
                .collect();
            TrackRow { track: track.clone(), groups }
        })
        .collect();
    if !editor.is_editing() || created.is_some() {
        ui.data_mut(|d| d.insert_temp(id, (key, view.clone())));
    }
    view
}

pub fn show(app: &mut App, ui: &mut Ui, timeline_left: f32, scroll: f32) {
    let rect = ui.max_rect();
    let count = app.editor.project.tracks.len();
    let first = (scroll / 56.0).floor().max(0.0) as usize;
    let first = first.min(count);
    let last = first.saturating_add((rect.height().max(0.0) / 56.0).ceil() as usize + 1).min(count);
    let visible = rows(app, ui, first..last);
    for (offset, row) in visible.iter().enumerate() {
        let index = first + offset;
        let track = &row.track;
        let colors = TrackColors::new(track);
        let y = rect.top() + index as f32 * 56.0 - scroll;
        let head = Rect::from_min_size(pos2(rect.left(), y), vec2(timeline_left - rect.left(), 56.0));
        let body = Rect::from_min_max(pos2(timeline_left, y), pos2(rect.right(), y + 56.0));
        if !head.intersects(rect) {
            continue;
        }
        ui.painter().rect_filled(
            head,
            0,
            super::track_header::surface(app.editor.selected_tracks.contains(&track.id)),
        );
        ui.painter().rect_filled(
            Rect::from_min_size(
                head.min,
                vec2(5., head.height()),
            ),
            0,
            colors.accent,
        );
        ui.painter().hline(head.left()..=body.right(), head.bottom(), Stroke::new(1.0, EDGE()));
        super::track_header::show(app, ui, head, track);
        reorder::handle(app, ui, head, track);
        if track.is_instrumental() {
            super::instrumental::show(app, ui, body, track);
            continue;
        }
        let response = ui.interact(body, Id::new(("track-body", track.id)), Sense::click());
        let pointer = response.interact_pointer_pos();
        let beat = pointer.map(|p| beat_at(body, &app.view.arrangement, p.x));
        let at = beat.map(|beat| ticks(app.view.snap_arrangement(beat)).max(0));

        let context_id = Id::new(("insert-group-position", track.id));
        if response.secondary_clicked()
            && let Some(at) = at
        {
            ui.ctx().data_mut(|d| d.insert_temp(context_id, at));
        }
        let previous = response.id.with("awaiting-second-click");
        let double = response.double_clicked();
        let triple = response.triple_clicked();
        let create = response.clicked()
            && ui.data_mut(|memory| {
                let waiting = memory.get_temp::<bool>(previous).unwrap_or(false);
                let create = double || (waiting && triple);
                memory.insert_temp(previous, !create);
                create
            });
        if create && let Some(beat) = beat {
            let at = if track.is_instrument() {
                app.view.arrangement_step().map_or(0, |step| {
                    let interval = step.recip();
                    ticks((beat / interval).floor() * interval)
                })
            } else {
                ticks(app.view.snap_arrangement(beat))
            };
            app.commit_lyric();
            app.editor.add_group_at(track.id, at);
        } else if response.clicked() {
            app.commit_lyric();
            app.editor.select_track(track.id);
            app.editor.group_focus = true;
            app.editor.selected_groups.clear();
        }
        crate::ui::chrome::context_menu(&response, |ui| {
            if ui.button(crate::i18n::t("插入新的音符组")).clicked() {
                let at = ui.ctx().data(|d| d.get_temp::<i64>(context_id)).unwrap_or(0);
                app.commit_lyric();
                app.editor.add_group_at(track.id, at);
                ui.close();
            }
            ui.separator();
            let enabled = rynthv::clipboard::can_paste_groups() && !app.editor.is_editing();
            for (label, linked) in [("粘贴", false), ("作为链接音符组粘贴", true)] {
                if ui.add_enabled(enabled, Button::new(crate::i18n::t(label))).clicked() {
                    let at = ui.ctx().data(|d| d.get_temp::<i64>(context_id)).unwrap_or(0);
                    super::chrome::edit::request_group_paste(app, ui.ctx(), track.id, at, linked);
                    ui.close();
                }
            }
        });
        let active = app.editor.reference;
        for draw_active in [false, true] {
            for (i, name, overview) in &row.groups {
                let reference = if *i == 0 { &track.main_ref } else { &track.groups[i - 1] };
                if draw_active == (active == Some(reference.id)) {
                    group(app, ui, body, track, reference, name, overview);
                }
            }
        }
    }
    let empty = Rect::from_min_max(
        pos2(rect.left(), (rect.top() + count as f32 * 56.0 - scroll).max(rect.top())),
        rect.max,
    );
    if empty.is_positive() {
        let response = ui.interact(empty, Id::new("empty-track-area"), Sense::click());
        super::chrome::context_menu(&response, |ui| {
            let tempo = super::shortcuts::Command::TempoTracks;
            super::chrome::fit_action(app, ui, tempo, &super::instrumental::ADD_TRACK);
            super::instrumental::create_menu(app, ui);
            super::chrome::separator(ui);
            super::chrome::commands(app, ui, &[tempo]);
        });
    }
    reorder::drop_track(app, ui, rect, scroll);
    if app.group_gesture.as_ref().is_some_and(|g| g.arrangement) {
        let target = ui.input(|i| i.pointer.interact_pos()).and_then(|p| {
            if p.x < timeline_left || visible.is_empty() {
                return None;
            }
            let index = ((p.y - rect.top() + scroll) / 56.0).floor() as usize;
            visible.get(index.saturating_sub(first).min(visible.len() - 1)).map(|row| row.track.id)
        });
        group_edit::update(app, ui.ctx(), target);
    }
}
fn group(
    app: &mut App,
    ui: &mut Ui,
    body: Rect,
    track: &Track,
    reference: &GroupRef,
    name: &str,
    overview: &Overview,
) {
    use super::piano::Gesture;
    let preview;
    let overview = if matches!(app.gesture, Some(Gesture::Notes { .. } | Gesture::Create { .. }))
        && app.editor.active_ref().is_some_and(|r| r.group_id == reference.group_id)
        && let Some(group) = app.editor.project.group(&reference.group_id)
    {
        preview = Overview::new(group, reference);
        &preview
    } else {
        overview
    };
    let colors = TrackColors::new(track);
    let end = if reference.blick_absolute_end < 0 {
        overview.notes.last().map_or(0, |n| n.prefix_end)
    } else {
        reference.blick_absolute_end
    };
    let region = Rect::from_min_max(
        pos2(x_at(body, &app.view.arrangement, beats(reference.blick_absolute_begin)), body.top()),
        pos2(x_at(body, &app.view.arrangement, beats(end)), body.bottom()),
    );
    let viewport = body.intersect(ui.clip_rect());
    let clip = region.intersect(viewport);
    let first = ticks(beat_at(body, &app.view.arrangement, viewport.left()));
    let last = ticks(beat_at(body, &app.view.arrangement, viewport.right()));
    let notes = overview.visible(first, last);
    if !clip.is_positive() && notes.is_empty() { return; }
    let selected = if app.editor.group_focus {
        app.editor.selected_groups.contains(&(track.id, reference.id))
    } else {
        app.editor.reference == Some(reference.id)
    };
    let missing = app.synthesis.voice_not_installed(track, reference);
    let painter = ui.painter().with_clip_rect(body.intersect(ui.clip_rect()));
    let fill = if selected {
        colors.accent.lerp_to_gamma(if track.is_instrument() { PANEL() } else { CANVAS() }, 0.22)
    } else {
        colors.note
    };
    let instrument = track.is_instrument();
    let fill_paint = if instrument {
        fill
    } else {
        let opacity = if selected { 0.77 } else { 0.68 };
        Color32::from_rgba_unmultiplied(
            colors.accent.r(),
            colors.accent.g(),
            colors.accent.b(),
            (255.0 * opacity) as u8,
        )
    };
    painter.rect_filled(region, 3, fill_paint);
    if selected && track.is_instrument() {
        painter.rect_stroke(region, 3, Stroke::new(1.0, TEXT()), StrokeKind::Inside);
    }
    let pitch_step = (16.0 / overview.spread).min(2.0);
    let line = fill.lerp_to_gamma(Color32::WHITE, if instrument { 0.45 } else { 0.68 });
    for note in notes.iter().filter(|n| n.end > first) {
        let y = body.top() + 36.0 - (i64::from(note.pitch) - overview.middle_pitch) as f32 * pitch_step;
        let x = |t| x_at(body, &app.view.arrangement, beats(t));
        painter.rect_filled(
            Rect::from_min_max(pos2(x(note.start), y - 1.0), pos2(x(note.end), y + 1.0)),
            0,
            line,
        );
    }
    if !clip.is_positive() { return; }
    let content = painter.with_clip_rect(clip);
    content.text(
        region.min + if instrument { vec2(4.,0.) } else { vec2(3.,2.) },
        Align2::LEFT_TOP, name, FontId::proportional(12.), TEXT(),
    );
    let bank = if missing {
        crate::model::singer_database(&track.main_ref.database, &reference.database)
    } else {
        &reference.database
    };
    if !instrument
        && let Some(name) = bank.get("name").and_then(serde_json::Value::as_str).filter(|s| !s.is_empty())
    {
        let anchor = pos2(region.left() + 3.0, body.bottom() - 9.0);
        if missing {
            let warning = Rect::from_center_size(anchor + vec2(6.5, 0.0), Vec2::splat(13.0));
            if clip.contains_rect(warning) {
                super::icons::Icon::Warning.paint(ui, warning, TEXT());
            }
        }
        content.text(
            anchor + vec2(if missing { 15.0 } else { 0.0 }, 0.0),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(12.0),
            TEXT(),
        );
    }
    let editable = reference.blick_absolute_end >= 0;
    let response = ui.interact(
        clip,
        Id::new(("arrangement-group", reference.id)),
        if editable { Sense::click_and_drag() } else { Sense::click() },
    );
    if missing {
        response.clone().on_hover_text(crate::i18n::t("未安装"));
    }
    if response.clicked() || response.secondary_clicked() {
        app.commit_lyric();
        let multiple =
            response.clicked() && ui.input(|i| i.modifiers.command || (instrument && i.modifiers.shift));
        if instrument && response.clicked() && !multiple {
            super::piano::reveal_reference(ui.ctx(), reference.id, reference.blick_absolute_begin, end);
        }
        if response.secondary_clicked() && app.editor.selected_groups.contains(&(track.id, reference.id)) {
            app.editor.group_focus = true;
        } else {
            app.editor.select_group_clipboard(track.id, reference.id, multiple);
        }
    }
    let kind_at = |p: Pos2| {
        if (p.x - region.left()).abs() < 6.0 {
            GroupEdit::Left
        } else if (p.x - region.right()).abs() < 6.0 {
            GroupEdit::Right
        } else {
            GroupEdit::Move
        }
    };
    let edge = response.hover_pos().is_some_and(|p| !matches!(kind_at(p), GroupEdit::Move));
    super::status_bar::group_hint(&response, selected, editable, edge);
    if editable
        && let Some(p) = ui.input(|i| i.pointer.hover_pos())
        && clip.contains(p)
    {
        response.clone().on_hover_cursor(match kind_at(p) {
            GroupEdit::Move => CursorIcon::Default,
            _ => CursorIcon::ResizeHorizontal,
        });
    }
    if response.drag_started_by(PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        group_edit::start(
            app,
            reference,
            track.id,
            origin,
            kind_at(origin),
            app.view.arrangement.beat_width,
            true,
        );
    }
    group_edit::context_menu(app, &response, reference, body, true);
}
