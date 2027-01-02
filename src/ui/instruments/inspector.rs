use crate::{
    app::App,
    model::{EntityId, beats, ticks},
    ui::{icons::Icon, scale::Tonic, state::Column, theme::*},
};
use eframe::egui::collapsing_header::CollapsingState;
use eframe::egui::*;

pub(super) fn section_header(ui: &mut Ui, title: &str, tools: f32) -> (CollapsingState, Rect) {
    let id = ui.make_persistent_id(("instrument-inspector-section", title));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let width = ui.available_width().min(ui.clip_rect().width());
    let text = ui.painter().layout(
        title.into(),
        section_title_font(),
        TEXT(),
        (width - tools - 54.).max(1.),
    );
    let (row, _) =
        ui.allocate_exact_size(vec2(width, (text.size().y + 14.).max(46.)), Sense::hover());
    ui.painter()
        .hline(row.x_range(), row.top(), Stroke::new(0.5, EDGE()));
    let limit = (row.right() - 16.0 - tools).max(row.left());
    let header = Rect::from_min_max(row.min, pos2(limit, row.bottom()));
    let response = ui
        .interact(header, id.with("toggle"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), title));
    if response.clicked() {
        state.toggle(ui);
    }
    let glyph = if state.is_open() {
        Icon::InstrumentTakeDown
    } else {
        Icon::InstrumentTakeNext
    };
    let center = pos2(row.left() + 20., row.center().y - 1.);
    glyph.paint(
        ui,
        Rect::from_center_size(center, Vec2::splat(11.0)),
        if response.hovered() { TEXT() } else { MUTED() },
    );
    ui.painter()
        .with_clip_rect(ui.clip_rect().intersect(header))
        .galley(
            pos2(row.left() + 36., center.y - text.size().y * 0.5),
            text,
            TEXT(),
        );
    (
        state,
        Rect::from_min_max(
            pos2(limit, row.top()),
            pos2(row.right() - 16.0, row.bottom()),
        ),
    )
}

pub(super) fn section_body(ui: &mut Ui, mut state: CollapsingState, body: impl FnOnce(&mut Ui)) {
    state.show_body_unindented(ui, |ui| {
        Frame::new()
            .inner_margin(Margin {
                left: 16,
                right: 16,
                top: 0,
                bottom: 23,
            })
            .show(ui, |ui| {
                crate::ui::panels::controls::constrain(ui);
                ui.spacing_mut().item_spacing.y = 10.0;
                body(ui);
            });
    });
}

pub(super) fn section(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    let (state, _) = section_header(ui, title, 0.0);
    section_body(ui, state, body);
}

struct Readout {
    value: String,
    previous: Option<EntityId>,
    next: Option<EntityId>,
}

fn neighbors<K: Ord + Copy>(
    rows: impl Iterator<Item = (K, EntityId)>,
    first: K,
    last: K,
) -> (Option<EntityId>, Option<EntityId>) {
    let mut previous = None;
    let mut next = None;
    for (key, id) in rows {
        if key < first && previous.is_none_or(|(old, _)| key > old) {
            previous = Some((key, id));
        }
        if key > last && next.is_none_or(|(old, _)| key < old) {
            next = Some((key, id));
        }
    }
    (previous.map(|(_, id)| id), next.map(|(_, id)| id))
}

fn track(app: &App) -> Readout {
    let tracks = &app.editor.project.tracks;
    let index = tracks.iter().position(|track| track.id == app.editor.track);
    Readout {
        value: app.editor.current_track().name.clone(),
        previous: index
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| tracks.get(i))
            .map(|t| t.id),
        next: index.and_then(|i| tracks.get(i + 1)).map(|t| t.id),
    }
}

fn group(app: &App) -> Readout {
    let Some(r) = app.editor.active_ref() else {
        return empty();
    };
    let key = (r.blick_absolute_begin, r.id);
    let (previous, next) = neighbors(
        app.editor
            .current_track()
            .visible_references()
            .map(|v| ((v.blick_absolute_begin, v.id), v.id)),
        key,
        key,
    );
    Readout {
        value: app
            .editor
            .project
            .group(&r.group_id)
            .map(|g| {
                app.editor
                    .current_track()
                    .group_display_name(g)
                    .into_owned()
            })
            .unwrap_or_default(),
        previous,
        next,
    }
}

fn track_at_viewport(app: &mut App, track: EntityId) {
    let left = ticks(app.view.piano.start);
    app.editor.select_track(track);
    app.editor.selected_groups.clear();
    let best = app
        .editor
        .current_track()
        .visible_references()
        .map(|r| {
            let mut start = r.blick_absolute_begin;
            let mut end = r.visible_end();
            if end == i64::MAX {
                let ranges = app
                    .editor
                    .project
                    .group(&r.group_id)
                    .into_iter()
                    .flat_map(|g| &g.notes)
                    .filter_map(|n| r.note_range(n));
                if let Some((lo, hi)) = ranges.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) {
                    start = lo;
                    end = hi;
                }
            }
            let rank = if start <= left && left < end {
                (0, left.abs_diff(start))
            } else if start > left {
                (1, start.abs_diff(left))
            } else {
                (2, left.abs_diff(end))
            };
            (rank, r.id)
        })
        .min();
    if let Some((_, id)) = best {
        app.editor.select_reference(track, id);
    }
}

fn empty() -> Readout {
    Readout {
        value: crate::i18n::t("No selection").into(),
        previous: None,
        next: None,
    }
}

fn pitch_name(key: i32) -> String {
    let name = Tonic::ALL[key.rem_euclid(12) as usize].short_label();
    format!("{name}{}", key.div_euclid(12) - 1)
}

fn note(app: &App) -> Readout {
    if app.editor.selected.is_empty() {
        return empty();
    }
    let Some(reference) = app.editor.active_ref() else {
        return empty();
    };
    let notes = app.editor.notes();
    let visible = || notes.iter().filter(|n| reference.note_range(n).is_some());
    let mut selected = visible().filter(|n| app.editor.selected.contains(&n.id));
    let Some(n) = selected.next() else {
        return empty();
    };
    let mut min = n.pitch;
    let mut max = n.pitch;
    let mut first = (n.onset, n.id);
    let mut last = first;
    for n in selected {
        min = min.min(n.pitch);
        max = max.max(n.pitch);
        first = first.min((n.onset, n.id));
        last = last.max((n.onset, n.id));
    }
    let (previous, next) = neighbors(visible().map(|n| ((n.onset, n.id), n.id)), first, last);
    let name = |pitch: i32| pitch_name(pitch.saturating_add(reference.pitch_offset));
    let value = if min == max {
        name(min)
    } else {
        format!("{} - {}", name(min), name(max))
    };
    Readout {
        value,
        previous,
        next,
    }
}

fn readout(
    ui: &mut Ui,
    rect: Rect,
    title: &str,
    state: Readout,
    tips: [&str; 2],
    enabled: bool,
    group_linked: Option<bool>,
) -> Option<EntityId> {
    let offset = if group_linked.is_some() { 24.0 } else { 21.0 };
    let centers = [rect.right() - 55.0, rect.right() - 29.0];
    let y = rect.top() + offset + 21.0;
    let clip = ui.clip_rect().intersect(Rect::from_min_max(
        rect.min,
        pos2(centers[0] - 13.0, rect.bottom()),
    ));
    let text = ui.painter().with_clip_rect(clip);
    text.text(
        pos2(rect.left() + 16.0, rect.top() + offset),
        Align2::LEFT_CENTER,
        title,
        FontId::new(13.0, FontFamily::Name("SectionTitle".into())),
        TEXT(),
    );
    let mut value_x = rect.left() + 16.0;
    if group_linked == Some(true) {
        Icon::Link.paint_clipped(
            ui,
            clip,
            Rect::from_center_size(pos2(value_x + 6.0, y), Vec2::splat(12.0)),
            accent(ui),
        );
        value_x += 15.0;
    }
    text.text(
        pos2(value_x, y),
        Align2::LEFT_CENTER,
        state.value,
        FontId::proportional(12.0),
        accent(ui),
    );
    let mut chosen = None;
    for (index, (target, icon)) in [
        (state.previous, Icon::InspectorPrevious),
        (state.next, Icon::InspectorNext),
    ]
    .into_iter()
    .enumerate()
    {
        let active = enabled && target.is_some();
        let area = Rect::from_center_size(pos2(centers[index], y), Vec2::splat(26.0));
        let response = ui.interact(
            area,
            ui.make_persistent_id(("inspect-step", title, index)),
            if active {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, active, tips[index]));
        if active && (response.hovered() || response.has_focus()) {
            ui.painter().rect_filled(area, 4, BUTTON_HOVER());
        }
        let ink = if active {
            TEXT()
        } else {
            MUTED().lerp_to_gamma(PANEL(), 0.65)
        };
        icon.paint(
            ui,
            Rect::from_center_size(area.center(), Vec2::splat(16.0)),
            ink,
        );
        if active && response.clicked() {
            chosen = target;
        }
        response.on_hover_text(tips[index]);
    }
    chosen
}

pub fn inspector_header(app: &mut App, ui: &mut Ui, column: Column) {
    let rect = ui.max_rect();
    let (state, title, tips) = match column {
        Column::Voice => (track(app), "Track", ["Previous Track", "Next Track"]),
        Column::Note => (note(app), "Note", ["Previous Note", "Next Note"]),
        _ => return,
    };
    if let Some(id) = readout(
        ui,
        rect,
        crate::i18n::t(title),
        state,
        tips.map(crate::i18n::t),
        !app.editor.is_editing(),
        None,
    ) {
        move_to(app, ui.ctx(), column, id);
    }
}

pub(super) fn group_header(app: &mut App, ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 69.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.top(), Stroke::new(0.5, EDGE()));
    let tips = ["Previous Group", "Next Group"].map(crate::i18n::t);
    if let Some(id) = readout(
        ui,
        rect,
        crate::i18n::t("Group"),
        group(app),
        tips,
        !app.editor.is_editing(),
        Some(app.editor.active_ref().is_some_and(|reference| {
            app.editor
                .selected_group_link_ids()
                .contains(&reference.group_id)
        })),
    ) {
        move_to(app, ui.ctx(), Column::Editor, id);
    }
}

pub(crate) fn neighbor(app: &App, column: Column, next: bool) -> Option<EntityId> {
    let value = match column {
        Column::Voice => track(app),
        Column::Note => note(app),
        Column::Editor => group(app),
        _ => return None,
    };
    if next { value.next } else { value.previous }
}

pub(crate) fn move_to(app: &mut App, ctx: &Context, column: Column, id: EntityId) {
    if column == Column::Editor {
        app.commit_lyric();
        app.editor.select_reference(app.editor.track, id);
        if let Some(r) = app.editor.active_ref() {
            app.view.piano.start = beats(r.blick_absolute_begin).max(app.view.piano.min_start);
        }
        app.editor.selected_groups.clear();
        app.editor.selected_groups.insert((app.editor.track, id));
        return;
    }
    app.commit_lyric();
    if matches!(column, Column::Voice) {
        track_at_viewport(app, id);
    } else {
        app.editor.selected_groups.clear();
        app.editor.group_focus = false;
        app.editor.track_focus = false;
        app.editor.selected = std::collections::BTreeSet::from([id]);
        let range = app.editor.active_ref().and_then(|r| {
            app.editor
                .notes()
                .iter()
                .find(|n| n.id == id)
                .and_then(|n| {
                    r.note_range(n)
                        .map(|span| (span, n.pitch.saturating_add(r.pitch_offset)))
                })
        });
        let canvas = ctx.data(|d| d.get_temp::<Rect>(Id::new(("script-viewport", "piano"))));
        if let (Some(((start, end), pitch)), Some(canvas)) = (range, canvas) {
            crate::ui::timeline::reveal(&mut app.view.piano, canvas.width(), end);
            crate::ui::timeline::reveal(&mut app.view.piano, canvas.width(), start);
            let rows = canvas.height() / app.view.row_height;
            let pitch = pitch as f32;
            if pitch > app.view.top_pitch || pitch < app.view.top_pitch - rows + 1. {
                app.view.top_pitch = pitch + rows * 0.5;
            }
        }
    }
}
