mod layout;
use crate::editor::GroupEdit;
use crate::{
    app::App,
    model::*,
    ui::{
        group_edit,
        group_geometry::*,
        theme::*,
        track_color::{TrackColors, foreground},
    },
};
use eframe::egui::*;
use std::{ops::Range, sync::Arc};

#[derive(Clone, Copy)]
enum GroupSlot {
    Library(usize),
    Main(usize),
}

impl GroupSlot {
    fn resolve(project: &Project, id: &str) -> Option<Self> {
        project
            .library
            .iter()
            .position(|g| g.uuid == id)
            .map(Self::Library)
            .or_else(|| project.tracks.iter().position(|t| t.main_group.uuid == id).map(Self::Main))
    }

    fn get(self, project: &Project) -> Option<&Group> {
        match self {
            Self::Library(i) => project.library.get(i),
            Self::Main(i) => project.tracks.get(i).map(|t| &t.main_group),
        }
    }
}

pub struct SceneGroup {
    pub reference: Arc<GroupRef>,
    slot: GroupSlot,
    layout: Arc<layout::Layout>,
}

#[derive(Clone)]
struct SceneCache {
    instance: EntityId,
    revision: u64,
    track: EntityId,
    active: Option<EntityId>,
    editing: bool,
    time: Arc<TimeAxis>,
    groups: Arc<[SceneGroup]>,
}

impl SceneGroup {
    pub(super) fn model<'a>(&self, project: &'a Project) -> Option<&'a Group> {
        self.slot.get(project).filter(|g| g.uuid == self.reference.group_id)
    }

    pub(super) fn indices(&self, app: &App, canvas: Rect, left: f32, right: f32) -> Range<usize> {
        let position = |x| {
            ticks(crate::ui::timeline::beat_at(canvas, &app.view.piano, x))
                .saturating_sub(self.reference.blick_offset)
        };
        self.layout.range(position(left - 1.0), position(right + 1.0))
    }

    pub(super) fn notes_in<'a>(&self, app: &'a App, canvas: Rect, left: f32, right: f32) -> &'a [Note] {
        let range = self.indices(app, canvas, left, right);
        self.model(&app.editor.project).and_then(|g| g.notes.get(range)).unwrap_or_default()
    }

    pub(super) fn issue(&self, note: EntityId) -> Option<&String> {
        self.layout.issues.get(&note)
    }

    pub(super) fn pitch_windows(&self, app: &App) -> Option<&PitchWindows> {
        let group = self.model(&app.editor.project)?;
        Some(
            self.layout
                .pitch_windows
                .get_or_init(|| PitchWindows::new(&self.reference, &group.notes, &app.editor.project.time)),
        )
    }

    pub(super) fn visual_rect(&self, canvas: Rect, view: &crate::ui::state::Viewport) -> Rect {
        let mut rect = group_rect(&self.reference, canvas, view);
        rect.max.x = crate::ui::timeline::x_at(canvas, view, beats(self.layout.visible_end));
        rect
    }
}

pub fn snapshot(app: &App, ui: &Ui) -> Arc<[SceneGroup]> {
    let editor = &app.editor;
    let editing = editor.is_editing();
    let id = Id::new("piano-scene");
    let cache = ui
        .data(|d| d.get_temp::<SceneCache>(id))
        .filter(|c| c.instance == editor.instance && c.track == editor.track);
    if !editing
        && let Some(c) = &cache
        && !c.editing
        && c.revision == editor.revision
        && c.active == editor.reference
    {
        return c.groups.clone();
    }
    let project = &editor.project;
    let old_time = cache.as_ref().map(|c| &c.time).filter(|t| t.as_ref() == &project.time);
    let previous = cache.as_ref().map_or(&[][..], |c| c.groups.as_ref());
    let track = editor.current_track();
    let active = |r: &&GroupRef| editor.reference == Some(r.id);
    let references =
        track.visible_references().filter(|r| !active(r)).chain(track.visible_references().filter(active));
    let scene: Arc<[SceneGroup]> = references
        .enumerate()
        .filter_map(|(index, r)| {
            let old = previous
                .get(index)
                .filter(|g| g.reference.id == r.id)
                .or_else(|| previous.iter().find(|g| g.reference.id == r.id));
            let slot = old
                .filter(|g| g.reference.group_id == r.group_id && g.model(project).is_some())
                .map(|g| g.slot)
                .or_else(|| GroupSlot::resolve(project, &r.group_id))?;
            let model = slot.get(project)?;
            let layout = old
                .filter(|g| {
                    old_time.is_some()
                        && g.reference.blick_offset == r.blick_offset
                        && g.reference.blick_absolute_begin == r.blick_absolute_begin
                        && g.reference.blick_absolute_end == r.blick_absolute_end
                        && g.layout.matches(&model.notes, r.pitch_offset)
                })
                .map_or_else(|| Arc::new(layout::Layout::new(r, &model.notes)), |g| g.layout.clone());
            let reference = old
                .filter(|g| g.reference.as_ref() == r)
                .map_or_else(|| Arc::new(r.clone()), |g| g.reference.clone());
            Some(SceneGroup { reference, slot, layout })
        })
        .collect();
    let time = old_time.cloned().unwrap_or_else(|| Arc::new(project.time.clone()));
    ui.data_mut(|d| {
        d.insert_temp(
            id,
            SceneCache {
                instance: editor.instance,
                revision: editor.revision,
                track: editor.track,
                active: editor.reference,
                editing,
                time,
                groups: scene.clone(),
            },
        )
    });
    scene
}
pub(super) fn editable_rect(
    app: &App,
    canvas: Rect,
    reference: &GroupRef,
    note: &Note,
) -> Option<Rect> {
    visible_note_rect(note, reference, canvas, &app.view.piano, app.view.top_pitch, app.view.row_height)
}

#[derive(Clone, Copy)]
pub(super) struct NoteHit {
    pub id: EntityId,
    pub onset: i64,
    pub duration: i64,
    pub pitch: i32,
    pub rect: Rect,
}

pub(super) fn hit_note<'a>(
    app: &App,
    groups: &'a [SceneGroup],
    canvas: Rect,
    pos: Pos2,
) -> Option<(&'a GroupRef, NoteHit)> {
    groups.iter().rev().find_map(|g| {
        g.notes_in(app, canvas, pos.x, pos.x)
            .iter()
            .rev()
            .find(|n| {
                editable_rect(app, canvas, &g.reference, n).is_some_and(|r| r.contains(pos))
            })
            .map(|n| {
                (
                    g.reference.as_ref(),
                    NoteHit {
                        id: n.id,
                        onset: n.onset,
                        duration: n.duration,
                        pitch: n.pitch,
                        rect: super::canvas::note_rect(
                            n,
                            g.reference.blick_offset,
                            g.reference.pitch_offset,
                            canvas,
                            app,
                        ),
                    },
                )
            })
    })
}
pub fn draw_notes(app: &App, ui: &Ui, canvas: Rect, groups: &[SceneGroup]) {
    let colors = TrackColors::new(app.editor.current_track());
    let drawing_pitch = app.piano_tool.is_pitch();
    let instrument = app.editor.current_track().is_instrument();
    for g in groups {
        let active = app.editor.reference == Some(g.reference.id);
        let painter = ui.painter().with_clip_rect(canvas.intersect(ui.clip_rect()));
        for note in g.notes_in(app, canvas, canvas.left(), canvas.right()) {
            if editable_rect(app, canvas, &g.reference, note).is_none() {
                continue;
            }
            let r = super::canvas::note_rect(
                note,
                g.reference.blick_offset,
                g.reference.pitch_offset,
                canvas,
                app,
            );
            let selected = active && !drawing_pitch && app.editor.selected.contains(&note.id);
            let invalid =
                g.issue(note.id).is_some() || super::phonemes::error(app, &g.reference, note).is_some();
            let color = if note.muted() || invalid {
                MUTED().gamma_multiply(0.4)
            } else if instrument && active {
                colors.accent.gamma_multiply(if drawing_pitch {
                    0.22
                } else if selected {
                    0.55
                } else {
                    0.59
                })
            } else if selected {
                colors.accent
            } else if active {
                colors.accent.lerp_to_gamma(CANVAS(), 0.45)
            } else {
                colors.inactive
            };
            let color = if drawing_pitch && !instrument { color.gamma_multiply(0.45) } else { color };
            let corner_radius = if note.musical_type == NoteMode::Rap.id() {
                r.height() / 2.0
            } else if instrument {
                2.0
            } else {
                4.0
            };
            painter.rect_filled(r, corner_radius, color);
            if selected && instrument {
                painter.rect_stroke(
                    r,
                    corner_radius,
                    Stroke::new(1.0, Color32::from_white_alpha(232)),
                    StrokeKind::Inside,
                );
                let inner = r.shrink(1.0);
                if inner.is_positive() {
                    painter.rect_stroke(
                        inner,
                        1,
                        Stroke::new(1.0, Color32::from_black_alpha(52)),
                        StrokeKind::Inside,
                    );
                }
            }
            if instrument {
                crate::ui::instruments::articulation::note_symbols(
                    app,
                    g.reference.id,
                    ui,
                    note,
                    r,
                    painter.clip_rect(),
                    if active { foreground(color) } else { MUTED() },
                );
                continue;
            }
            painter.with_clip_rect(r.intersect(painter.clip_rect())).text(
                r.left_center() + vec2(8.0, -0.5),
                Align2::LEFT_CENTER,
                &note.lyrics,
                FontId::proportional(12.5),
                if drawing_pitch || (note.muted() && active) {
                    TEXT()
                } else if active {
                    if foreground(color) == CANVAS() {
                        Color32::from_gray(23)
                    } else {
                        Color32::from_gray(232)
                    }
                } else {
                    MUTED()
                },
            );
        }
    }
}
pub(super) fn group_edge<'a>(
    app: &App,
    groups: &'a [SceneGroup],
    canvas: Rect,
    p: Pos2,
    tolerance: f32,
) -> Option<(&'a GroupRef, GroupEdit)> {
    if !canvas.contains(p) {
        return None;
    }
    groups.iter().rev().filter(|g| g.reference.blick_absolute_end >= 0).find_map(|g| {
        let r = group_rect(&g.reference, canvas, &app.view.piano);
        let left = (p.x - r.left()).abs();
        let right = (p.x - r.right()).abs();
        if left.min(right) > tolerance {
            return None;
        }
        Some((g.reference.as_ref(), if left <= right { GroupEdit::Left } else { GroupEdit::Right }))
    })
}

pub fn headers(app: &mut App, ui: &mut Ui, canvas: Rect, groups: &[SceneGroup]) {
    let track = app.editor.track;
    let instrument = app.editor.current_track().is_instrument();
    let header_height = super::header_height(instrument);
    if instrument {
        instrument_outline(app, ui.painter(), canvas, false);
    }
    let colors = TrackColors::new(app.editor.current_track());
    let drawing_pitch = app.piano_tool.is_pitch();
    for g in groups {
        let r = g.visual_rect(canvas, &app.view.piano);
        let color = if app.editor.reference == Some(g.reference.id) { colors.accent } else { colors.note };
        let header_clip = Rect::from_min_max(pos2(canvas.left(), canvas.top() - header_height), canvas.max)
            .intersect(ui.clip_rect());
        let painter = ui.painter().with_clip_rect(header_clip);
        if !r.intersects(canvas) {
            continue;
        }
        if !instrument {
            painter.rect_stroke(r, 2, Stroke::new(1.0, color), StrokeKind::Inside);
        }
        let name = g.model(&app.editor.project).map_or("", |model| model.name.as_str());
        let name = if name == "main" { crate::i18n::t("主音符组") } else { name };
        let ink = if instrument { TEXT() } else { foreground(color) };
        let text = painter.layout_no_wrap(name.into(), FontId::proportional(12.0), ink);
        let label_width = if instrument { r.width() } else { text.size().x + 12.0 };
        if let Some(tag) = label_rect(r, canvas, label_width, header_height) {
            painter.rect_filled(
                tag,
                CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 },
                if instrument { color.lerp_to_gamma(PANEL(), 0.53) } else { color },
            );
            painter.with_clip_rect(tag.intersect(header_clip)).galley(
                pos2(tag.left() + 6.0, tag.center().y - text.size().y / 2.0),
                text,
                ink,
            );
            let response = ui.interact(
                tag,
                Id::new(("group-label", g.reference.id)),
                if drawing_pitch { Sense::click() } else { Sense::click_and_drag() },
            );
            if response.clicked() || response.secondary_clicked() {
                app.commit_lyric();
                if response.secondary_clicked()
                    && app.editor.selected_groups.contains(&(track, g.reference.id))
                {
                    app.editor.group_focus = true;
                } else {
                    app.editor.select_group_clipboard(
                        track,
                        g.reference.id,
                        response.clicked() && ui.input(|i| i.modifiers.command),
                    );
                }
            }
            if !drawing_pitch
                && response.drag_started_by(PointerButton::Primary)
                && g.reference.blick_absolute_end >= 0
                && let Some(origin) = ui.input(|i| i.pointer.press_origin())
            {
                group_edit::start(
                    app,
                    &g.reference,
                    track,
                    origin,
                    GroupEdit::Move,
                    app.view.piano.beat_width,
                    false,
                );
            }
            group_edit::context_menu(app, &response, &g.reference, canvas, false);
        }
    }
    if app.group_gesture.as_ref().is_some_and(|g| !g.arrangement) {
        group_edit::update(app, ui.ctx(), None);
    }
}
