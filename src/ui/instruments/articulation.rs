use crate::{
    app::App,
    model::{EntityId, Note},
    ui::theme::*,
};
use eframe::egui::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

mod dock;
mod rules;
mod shortcuts;
pub use dock::toolbar;
use rules::{BUTTONS, TECHNIQUES, Technique, incompatible, matches_button};
pub use shortcuts::shortcuts;

pub(crate) fn title(name: &str) -> String {
    super::native_label(&format!("Articulation_{name}")).to_owned()
}

struct SelectedNote {
    marks: Vec<String>,
    generated_dynamic: Option<f32>,
}

const INTERVALS: [&str; 2] = ["Trill Minor", "Trill Major"];

pub(super) fn trill_interval(marks: &[String]) -> Option<&'static str> {
    INTERVALS.into_iter().find(|name| marks.iter().any(|v| v.as_str() == *name))
}

struct Selection {
    available: BTreeSet<String>,
    notes: BTreeMap<EntityId, SelectedNote>,
    joined: BTreeMap<EntityId, String>,
    contiguous: bool,
    editable: bool,
}

fn choice_menu(
    ui: &mut Ui,
    id: &'static str,
    caption: &str,
    width: f32,
    enabled: bool,
    current: Option<&'static str>,
    choices: &[(&'static str, bool)],
    label: impl Fn(&str) -> String,
) -> Option<&'static str> {
    let mut picked = None;
    ui.add_enabled_ui(enabled, |ui| {
        let anchor = ui.make_persistent_id(eframe::egui::IdSalt::new(id));
        let opening = !ComboBox::is_open(ui.ctx(), anchor);
        let selected_text = current.map(&label);
        let initial = current
            .filter(|v| choices.iter().any(|(choice, ok)| *ok && choice == v))
            .or_else(|| choices.iter().find(|(_, ok)| *ok).map(|(name, _)| *name));
        let response = ComboBox::from_id_salt(id)
            .icon(crate::ui::panels::controls::chevron)
            .popup_style(crate::ui::presets::popup_style())
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .width(width)
            .truncate()
            .selected_text(selected_text.as_deref().unwrap_or("—"))
            .show_ui(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.spacing_mut().interact_size.y = 26.0;
                ui.visuals_mut().override_text_color = Some(TEXT());
                let width = choices.iter().fold(ui.available_width().max(88.0), |width, (name, _)| {
                    let text = ui.painter().layout_no_wrap(label(name), FontId::proportional(13.0), TEXT());
                    width.max(text.size().x + 28.0)
                });
                ui.set_min_width(width);
                for &(value, enabled) in choices {
                    let row = crate::ui::presets::picker_row(
                        ui,
                        width,
                        &label(value),
                        enabled,
                        Some(current == Some(value)),
                    );
                    if opening && initial == Some(value) {
                        row.request_focus();
                    }
                    if row.clicked() {
                        picked = Some(value);
                        ui.close();
                    }
                }
            })
            .response;
        let value = selected_text.as_deref().unwrap_or_else(|| crate::i18n::t("(multiple values)"));
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(WidgetType::ComboBox, ui.is_enabled(), caption);
            info.current_text_value = Some(value.to_owned());
            info
        });
        if picked.is_some() {
            response.request_focus();
        }
        response.on_hover_text(if current.is_none() {
            format!("{caption} {value}")
        } else {
            caption.to_owned()
        });
    });
    picked.filter(|value| Some(*value) != current)
}

impl Selection {
    fn read(app: &App, ctx: &Context) -> Self {
        let available =
            super::current(app).map(|e| e.articulations.iter().cloned().collect()).unwrap_or_default();
        let notes = if app.editor.selected.is_empty() { &[][..] } else { app.editor.notes() };
        let order = note_order(ctx, app, notes);
        let at = |i: usize| &notes[order.as_ref().map_or(i, |indices| indices[i])];
        let mut selected = BTreeMap::new();
        let mut joined = BTreeMap::new();
        let mut previous = None;
        let mut contiguous = true;
        let mut last = None;
        let reference = app.editor.active_ref();
        let creating = match app.gesture {
            Some(crate::ui::piano::Gesture::Create { id, .. }) => Some(id),
            _ => None,
        };
        for idx in 0..notes.len() {
            let note = at(idx);
            if !app.editor.selected.contains(&note.id) || creating.is_some_and(|id| id != note.id) {
                continue;
            }
            let Some(reference) = reference.filter(|r| creating.is_some() || r.note_range(note).is_some())
            else {
                continue;
            };
            if let Some(next) = (idx + 1 < notes.len()).then(|| at(idx + 1))
                && note.onset.checked_add(note.duration) == Some(next.onset)
                && reference.note_range(next).is_some()
            {
                joined.insert(note.id, next.uuid.clone());
            }
            if previous.is_some_and(|last| last + 1 != idx) {
                contiguous = false;
            }
            previous = Some(idx);
            last = Some(note.id);
            let generated_dynamic = super::smart::automatic(note)
                .then(|| super::smart::prepared(app, reference.id, note.id))
                .flatten()
                .map(|v| v.dynamic)
                .filter(|v| v.is_finite());
            selected.insert(
                note.id,
                SelectedNote {
                    marks: super::smart::articulations(app, reference.id, note),
                    generated_dynamic,
                },
            );
        }
        if selected.len() > 1 {
            if let Some(last) = last {
                joined.remove(&last);
            }
            contiguous &= joined.len() + 1 == selected.len();
        }
        let editable = (!app.editor.is_editing()
            || matches!(app.gesture, Some(crate::ui::piano::Gesture::Create { .. })))
            && !selected.is_empty();
        Self { available, notes: selected, joined, contiguous, editable }
    }

    fn shown(&self, name: &str) -> bool {
        self.available.iter().any(|a| matches_button(name, a))
    }

    fn on(&self, name: &str) -> bool {
        if name == "Trill" {
            return self.common_interval().is_some();
        }
        let mut targets = self
            .notes
            .iter()
            .filter_map(|(id, note)| {
                let present = note.marks.iter().any(|v| matches_button(name, v));
                (name != "Slur" || self.joined.contains_key(id) || self.notes.len() == 1 && present)
                    .then_some(present)
            })
            .peekable();
        targets.peek().is_some() && targets.all(|present| present)
    }

    fn common_interval(&self) -> Option<&'static str> {
        let mut rows = self.notes.values().map(|note| trill_interval(&note.marks));
        let first = rows.next()??;
        rows.all(|v| v == Some(first)).then_some(first)
    }

    fn allowed(&self, name: &str) -> bool {
        self.editable
            && (name != "Slur" || self.contiguous)
            && (self.on(name)
                || ((name != "Slur" || !self.joined.is_empty())
                    && self
                        .notes
                        .values()
                        .flat_map(|n| &n.marks)
                        .all(|v| !incompatible(name, v) || replaces(name, v))))
    }

    fn techniques(&self) -> impl Iterator<Item = &'static Technique> + '_ {
        TECHNIQUES
            .iter()
            .filter(|tech| tech.choices.iter().any(|&choice| choice != tech.default && self.shown(choice)))
    }

    fn edit_notes(&self, app: &mut App, change: impl Fn(&mut Note, &SelectedNote)) {
        if !self.editable {
            return;
        }
        let apply = |note: &mut Note| {
            if let Some(old) = self.notes.get(&note.id) {
                change(note, old);
            }
        };
        if let Some(crate::ui::piano::Gesture::Create { id, .. }) = app.gesture {
            if let Some(note) = app.editor.group_mut().and_then(|g| g.notes.iter_mut().find(|n| n.id == id))
            {
                apply(note);
            }
        } else {
            super::controls::edit_notes(app, crate::i18n::t("Articulation"), apply);
        }
    }

    fn clear(&self, app: &mut App) {
        self.edit_notes(app, |note, _| {
            note.attributes.remove("articulations");
            note.extra.remove("connectsTo");
            note.attributes.insert("articulationsFixed".into(), true.into());
        });
    }

    fn fix(note: &mut Note, old: &SelectedNote) {
        if let Some(dynamic) = old.generated_dynamic {
            note.attributes.entry("dynamic".into()).or_insert_with(|| dynamic.into());
        }
        note.attributes.insert("articulationsFixed".into(), true.into());
    }

    fn edit(&self, app: &mut App, fix_automatic: bool, change: impl Fn(&mut Note, &mut Vec<String>)) {
        self.edit_notes(app, |note, old| {
            let mut values = old.marks.clone();
            change(note, &mut values);
            if values != old.marks || fix_automatic && super::smart::automatic(note) {
                let names = &crate::synthesis::instruments::articulation::NAMES;
                values.sort_by_key(|v| {
                    names.iter().position(|name| *name == v.as_str()).unwrap_or(names.len())
                });
                if values.is_empty() {
                    note.attributes.remove("articulations");
                } else {
                    note.attributes.insert("articulations".into(), serde_json::json!(values));
                }
                Self::fix(note, old);
            }
        });
    }

    fn toggle(&self, app: &mut App, name: &str) {
        if !self.allowed(name) {
            return;
        }
        let clearing = self.on(name);
        let add = match name {
            "Trill" if self.available.contains("Trill Minor") => "Trill Minor",
            "Trill" => "Trill Major",
            value => value,
        };
        self.edit(app, name == "Slur", |note, articulations| {
            if name == "Slur" {
                if self.joined.contains_key(&note.id) || self.notes.len() == 1 {
                    if clearing {
                        note.extra.remove("connectsTo");
                        articulations.retain(|v| v != "Slur");
                    } else if let Some(next) = self.joined.get(&note.id) {
                        note.extra.insert("connectsTo".into(), next.as_str().into());
                        if !articulations.iter().any(|v| v == "Slur") {
                            articulations.push("Slur".into());
                        }
                    }
                }
                return;
            }
            if !clearing && articulations.iter().any(|v| v.as_str() == add) {
                return;
            }
            articulations.retain(|v| !matches_button(name, v) && (clearing || !replaces(name, v)));
            if !clearing {
                if name == "Fall"
                    && self.available.contains("Accent")
                    && !articulations.iter().any(|v| v == "Accent")
                {
                    articulations.push("Accent".into());
                }
                articulations.push(add.into());
            }
        });
    }

    fn technique(&self, app: &mut App, ui: &mut Ui, tech: &Technique, width: f32) {
        let mut picked = self.notes.values().map(|n| {
            tech.choices
                .iter()
                .copied()
                .find(|value| n.marks.iter().any(|mark| mark.as_str() == *value))
                .unwrap_or(tech.default)
        });
        let initial = picked.next().unwrap_or(tech.default);
        let label = if picked.all(|v| v == initial) { Some(initial) } else { None };
        let choices: Vec<_> = tech
            .choices
            .iter()
            .copied()
            .filter(|v| *v == tech.default || self.shown(v))
            .map(|v| {
                let allowed = self
                    .notes
                    .values()
                    .flat_map(|n| &n.marks)
                    .filter(|n| !tech.choices.contains(&n.as_str()))
                    .all(|n| !incompatible(v, n));
                (v, allowed)
            })
            .collect();
        if let Some(value) = choice_menu(
            ui,
            tech.default,
            super::native_label(tech.caption),
            width,
            self.editable,
            label,
            &choices,
            title,
        ) {
            self.edit(app, false, |_, names| {
                let mut previous = names.iter().filter(|n| tech.choices.contains(&n.as_str()));
                if previous.next().map_or(tech.default, String::as_str) == value
                    && previous.next().is_none()
                {
                    return;
                }
                names.retain(|n| !tech.choices.contains(&n.as_str()));
                if value != tech.default {
                    names.push(value.into());
                }
            });
        }
    }

    fn interval(&self, app: &mut App, ui: &mut Ui) {
        let choices: Vec<_> =
            INTERVALS.into_iter().filter(|v| self.available.contains(*v)).map(|v| (v, true)).collect();
        let Some(&(first, _)) = choices.first() else {
            return;
        };
        let interval = self.common_interval();
        let label = |v: &str| {
            super::native_label(if v == "Trill Major" {
                "Articulation_major"
            } else {
                "Articulation_minor"
            })
            .to_owned()
        };
        if let Some(value) = choice_menu(
            ui,
            "instrument-trill-interval",
            super::native_label("Articulation_Trill"),
            72.0,
            self.editable && interval.is_some(),
            interval.or(Some(first)),
            &choices,
            label,
        ) {
            self.edit(app, false, |_, marks| {
                for mark in marks.iter_mut().filter(|v| matches_button("Trill", v)) {
                    if mark.as_str() != value {
                        *mark = value.to_owned();
                    }
                }
            });
        }
    }
}

fn replaces(new: &str, old: &str) -> bool {
    new == "Trill" && matches!(old, "Tremolo" | "Staccato")
}

fn note_order(ctx: &Context, app: &App, notes: &[Note]) -> Option<Arc<Vec<usize>>> {
    if notes.len() < 2 {
        return None;
    }
    let key = (app.editor.reference, app.editor.revision, notes.len());
    type Cached = ((Option<EntityId>, u64, usize), Option<Arc<Vec<usize>>>);
    let slot = Id::new("instrument-articulation-note-order");
    if !app.editor.is_editing()
        && let Some((previous, order)) = ctx.data(|d| d.get_temp::<Cached>(slot))
        && key == previous
    {
        return order;
    }
    let order = (!notes.is_sorted_by_key(|n| (n.onset, n.pitch, n.id))).then(|| {
        let mut indices: Vec<_> = (0..notes.len()).collect();
        indices.sort_unstable_by_key(|&i| (notes[i].onset, notes[i].pitch, notes[i].id));
        Arc::new(indices)
    });
    if !app.editor.is_editing() {
        ctx.data_mut(|d| d.insert_temp(slot, (key, order.clone())));
    }
    order
}

pub(super) fn techniques(app: &mut App, ui: &mut Ui) {
    let selection = Selection::read(app, ui.ctx());
    if selection.techniques().next().is_none() {
        return;
    }
    super::inspector::section(ui, crate::i18n::t("Technique"), |ui| {
        for tech in selection.techniques() {
            ui.label(super::native_label(tech.caption));
            selection.technique(app, ui, tech, ui.available_width());
        }
    });
}

fn tool(
    ui: &mut Ui,
    center: Pos2,
    icon: crate::ui::icons::Icon,
    label: &str,
    tint: Color32,
    active: bool,
    enabled: bool,
) -> bool {
    let rect = Rect::from_center_size(center, Vec2::splat(24.0));
    let response = ui.interact(
        rect,
        ui.make_persistent_id(label),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, enabled, active, label));
    if active || enabled && (response.hovered() || response.has_focus()) {
        ui.painter().rect(rect, 4, BUTTON(), Stroke::new(1.0, BUTTON_HOVER()), StrokeKind::Inside);
    }
    icon.paint(ui, Rect::from_center_size(center, Vec2::splat(16.0)), tint);
    response.on_hover_text(label).clicked() && enabled
}

fn mark(ui: &mut Ui, app: &mut App, selection: &Selection, item: &rules::Toggle, grid: bool, width: f32) {
    let enabled = selection.allowed(item.name);
    let selected = selection.on(item.name);
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, 56.0), if enabled { Sense::click() } else { Sense::hover() });
    let label = super::native_label(item.label);
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, enabled, selected, label));
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
    let highlight = selected || enabled && (response.hovered() || response.has_focus());
    if grid || highlight {
        let fill =
            if grid && highlight { Color32::from_rgb(61, 61, 64) } else { Color32::from_rgb(52, 52, 56) };
        let edge = if highlight {
            Color32::from_gray(if grid { 96 } else { 88 })
        } else {
            Color32::from_rgb(56, 56, 60)
        };
        painter.rect(rect, 4, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    }
    let accent = crate::ui::track_color::TrackColors::new(app.editor.current_track()).accent;
    let tint = if enabled { accent } else { accent.gamma_multiply(0.38) };
    let ink = if enabled { TEXT() } else { MUTED().gamma_multiply(0.66) };
    let size = if grid { 20.0 } else { 24.0 };
    let center =
        if grid { pos2(rect.center().x, rect.top() + 20.0) } else { rect.left_center() + vec2(28.0, 0.0) };
    item.icon.paint(ui, Rect::from_center_size(center, Vec2::splat(size)), tint);
    let description = item.description;
    if grid {
        painter.text(
            pos2(rect.center().x, rect.top() + 41.0),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(12.0),
            ink,
        );
    } else {
        let left = rect.left() + 60.0;
        let y = if description.is_empty() { rect.center().y } else { rect.top() + 18.5 };
        painter.text(pos2(left, y), Align2::LEFT_CENTER, label, FontId::proportional(13.0), ink);
        if !description.is_empty() {
            let subdued = if enabled { MUTED() } else { MUTED().gamma_multiply(0.52) };
            painter.text(
                pos2(left, rect.top() + 37.5),
                Align2::LEFT_CENTER,
                crate::i18n::t(description),
                FontId::proportional(12.0),
                subdued,
            );
        }
    }
    if response.clicked() && enabled {
        selection.toggle(app, item.name);
    }
    if grid && !description.is_empty() {
        response.on_hover_text(crate::i18n::t(description));
    }
}

pub(super) fn inspector(app: &mut App, ui: &mut Ui) {
    use crate::ui::icons::Icon;
    let (section, area) = super::inspector::section_header(ui, crate::i18n::t("Articulation"), 54.0);
    let id = Id::new("instrument-inspector-grid");
    let mut grid = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let accent = crate::ui::track_color::TrackColors::new(app.editor.current_track()).accent;
    let y = area.top() + 22.0;
    if tool(
        ui,
        pos2(area.right() - 36.5, y),
        Icon::ArticulationSmart,
        crate::i18n::t("Smart Articulations"),
        accent,
        super::smart::chosen(app),
        super::smart::can_toggle(app),
    ) {
        super::smart::toggle(app);
    }
    let (icon, hint) =
        if grid { (Icon::ArticulationGrid, "List view") } else { (Icon::ArticulationList, "Grid view") };
    if tool(ui, pos2(area.right() - 8.5, y), icon, crate::i18n::t(hint), MUTED(), false, true) {
        grid = !grid;
        ui.data_mut(|d| d.insert_temp(id, grid));
    }
    super::inspector::section_body(ui, section, |ui| {
        let selection = Selection::read(app, ui.ctx());
        let items = BUTTONS.iter().filter(|item| selection.shown(item.name));
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
            if grid {
                let width = ((ui.available_width() - 8.0) / 3.0).max(1.0);
                let mut items = items.peekable();
                while items.peek().is_some() {
                    ui.horizontal(|ui| {
                        for item in items.by_ref().take(3) {
                            mark(ui, app, &selection, item, true, width);
                        }
                    });
                }
            } else {
                let width = ui.available_width();
                for item in items {
                    mark(ui, app, &selection, item, false, width);
                }
            }
        });
        if selection.on("Trill") {
            selection.interval(app, ui);
        }
    });
}

pub fn note_symbols(
    app: &App,
    reference: u64,
    ui: &Ui,
    note: &Note,
    rect: Rect,
    clip: Rect,
    color: Color32,
) {
    let active = super::smart::articulations(app, reference, note);
    let mut left = rect.left() + 3.;
    for button in BUTTONS {
        if !active.iter().any(|name| matches_button(button.name, name)) {
            continue;
        }
        if left + 14. >= rect.right() {
            break;
        }
        let symbol = Rect::from_min_size(pos2(left, rect.center().y - 7.), vec2(14., 14.));
        if clip.contains_rect(symbol) {
            button.icon.paint(ui, symbol, color);
        }
        left += 16.;
    }
}
