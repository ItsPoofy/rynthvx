use crate::{
    app::App,
    i18n::t,
    model::Track,
    ui::{icons::Icon, theme::*, track_color::TrackColors},
};
use eframe::egui::{
    emath::RectAlign,
    text::{CCursor, CCursorRange},
    *,
};
use serde_json::Value;

mod direct;

const FULL_WIDTH: f32 = 210.0;
const INLINE_SWITCH_WIDTH: f32 = 144.0;

pub(super) fn reserved_width(width: f32) -> f32 {
    if width >= FULL_WIDTH {
        112.0
    } else if width >= INLINE_SWITCH_WIDTH {
        60.0
    } else {
        32.0
    }
}

fn center(row: Rect, control: Control) -> Pos2 {
    pos2(row.right() - if control == Control::Gain { 89. } else { 61. }, row.top() + 26.)
}

pub(super) fn over_knob(row: Rect, at: Pos2) -> bool {
    row.width() >= FULL_WIDTH && [Control::Gain, Control::Pan].iter().any(|&control| {
        Rect::from_center_size(center(row, control), vec2(22., 25.)).contains(at)
    })
}

pub(in crate::ui) fn captures_wheel(app: &App, ui: &Ui, header: Rect, scroll: f32) -> bool {
    if !app.preferences.hover_track_mixer || !ui.rect_contains_pointer(header) || Popup::is_any_open(ui.ctx()) {
        return false;
    }
    let Some(at) = ui.input(|i| i.pointer.hover_pos()) else { return false };
    let y = (at.y + scroll - header.top()) / 56.;
    if y < 0. || y as usize >= app.editor.project.tracks.len() {return false}
    let row = Rect::from_min_size(pos2(header.left(), header.top() + y.floor()*56. - scroll), vec2(header.width(),56.));
    over_knob(row, at)
}

pub(super) fn caption_area(row: Rect) -> Option<Rect> {
    let gain = center(row, Control::Gain);
    let pan = center(row, Control::Pan);
    (row.width() >= FULL_WIDTH)
        .then(|| Rect::from_min_max(pos2(gain.x - 11.0, gain.y + 12.5), pos2(pan.x + 11.0, row.bottom())))
}

#[derive(Clone, Copy, PartialEq)]
enum Control {
    Gain,
    Pan,
}

impl Control {
    fn key(self) -> &'static str {
        match self {
            Self::Gain => "gainDecibel",
            Self::Pan => "pan",
        }
    }
    fn label(self) -> &'static str {
        t(match self {
            Self::Gain => "音量",
            Self::Pan => "声像",
        })
    }
    fn limits(self) -> (f64, f64) {
        match self {
            Self::Gain => (-24.0, 24.0),
            Self::Pan => (-1.0, 1.0),
        }
    }
    fn step(self) -> f64 {
        match self {
            Self::Gain => 0.1,
            Self::Pan => 0.01,
        }
    }
    fn rounded(self, value: f64) -> f64 {
        let (min, max) = self.limits();
        let v = (value.clamp(min, max) / self.step()).round() * self.step();
        if v == 0.0 { 0.0 } else { v }
    }
    fn value(self, track: &Track) -> f64 {
        track.mixer.get(self.key()).and_then(Value::as_f64).unwrap_or(0.0)
    }
    fn digits(self, value: f64) -> String {
        let text = format!("{value:.6}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn set(app: &mut App, track: &Track, field: &str, value: Value) {
    if track.mixer.get(field) == Some(&value) {
        return;
    }
    let Some(index) = app.editor.project.tracks.iter().position(|row| row.id == track.id) else {
        return;
    };
    app.editor.begin(t("音轨混音"));
    app.editor.project.tracks[index].mixer.insert(field.to_owned(), value);
    app.editor.finish();
}

pub(super) fn show(app: &mut App, ui: &mut Ui, rect: Rect, track: &Track) {
    let id = ui.id().with(("header-mixer", app.editor.instance, track.id));
    let popup_id = id.with("popup");
    let full = rect.width() >= FULL_WIDTH;
    let switches = rect.width() >= INLINE_SWITCH_WIDTH;
    let mut edit = None;
    if full {
        meters(app, ui, rect, track);
        for control in [Control::Gain, Control::Pan] {
            let center = center(rect, control);
            let x = center.x;
            let control_id = id.with(control.key());
            let hover = app.preferences.hover_track_mixer && !app.dialog_open()
                && app.lyric.is_none() && !Popup::is_any_open(ui.ctx()) && !app.editor.is_editing();
            let KnobResponse { value, commit, changing, precise, hovered, pressed } =
                knob(ui, control_id, center, track, control, hover);
            if let Some(new) = commit {
                set(app, track, control.key(), new.into());
            }
            if precise {
                edit = Some(control);
                Popup::open_id(ui.ctx(), popup_id);
            }
            let glyph_rect = Rect::from_center_size(pos2(x, rect.top() + 43.0), Vec2::splat(13.0));
            let glyph = match control {
                Control::Gain => Icon::TrackGain,
                Control::Pan => Icon::Pan,
            };
            glyph.paint(ui, glyph_rect, MUTED().gamma_multiply(0.7));
            if direct::entry(app, ui, track, control, control_id, center, hover && hovered, changing || precise || pressed) {
                continue;
            }
            let visible = changing || hover && hovered;
            let fade = ui.ctx().animate_bool(control_id.with("readout"), visible);
            if visible || fade > 0.0 {
                let digits = format!("{value:.6}");
                let mut text = digits.trim_end_matches('0').trim_end_matches('.').to_owned();
                if control == Control::Gain {
                    text.push_str(" dB");
                }
                let size = vec2(ui.painter().layout_no_wrap(text.clone(), FontId::proportional(11.), TEXT()).size().x + 8., 17.);
                let cx = x.min(rect.right() - 44. - size.x * 0.5);
                let badge = Rect::from_center_size(pos2(cx, rect.bottom() - size.y * 0.5), size);
                let opacity = if visible { 1.0 } else { fade };
                ui.painter().rect_filled(badge, 2, super::surface(true).gamma_multiply(opacity));
                ui.painter().text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    text,
                    FontId::proportional(11.0),
                    TEXT().gamma_multiply(opacity),
                );
            }
        }
    } else {
        let center = pos2(rect.right() - if switches { 43.0 } else { 16.0 }, rect.center().y);
        let r = Rect::from_center_size(center, Vec2::splat(24.0)).intersect(rect);
        let response = ui.interact(r, id.with("toggle"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), t("音轨混音")));
        let popup_open = Popup::is_id_open(ui.ctx(), popup_id);
        if response.hovered() || response.has_focus() || popup_open {
            ui.painter().rect_filled(r, 3, BUTTON_HOVER());
        }
        Icon::MicMixer.paint(
            ui,
            Rect::from_center_size(center, Vec2::splat(16.0)),
            if popup_open { TEXT() } else { MUTED() },
        );
        if response.clone().on_hover_text(t("音轨混音")).clicked() {
            Popup::toggle_id(ui.ctx(), popup_id);
            if !popup_open {
                edit = Some(Control::Gain);
            }
        }
    }
    if switches {
        let left = rect.right() - if full { 41.0 } else { 25.0 };
        for (key, y) in [("mute", 10.0), ("solo", 31.0)] {
            let r = Rect::from_min_size(pos2(left, rect.top() + y), Vec2::splat(16.0));
            switch(app, ui, r, track, id, key);
        }
    }
    if Popup::is_id_open(ui.ctx(), popup_id) {
        let width = (rect.width() - 22.0).clamp(94.0, 172.0);
        Popup::new(popup_id, ui.ctx().clone(), rect.shrink2(vec2(3.0, 0.0)), ui.layer_id())
            .open_memory(None)
            .align(RectAlign::BOTTOM_END)
            .align_alternatives(&[RectAlign::TOP_END])
            .width(width)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(width);
                for control in [Control::Gain, Control::Pan] {
                    numeric(app, ui, track, control, edit == Some(control));
                }
                if !switches {
                    ui.horizontal(|ui| {
                        for key in ["mute", "solo"] {
                            let (r, _) = ui.allocate_exact_size(vec2(32.0, 22.0), Sense::hover());
                            switch(app, ui, r, track, popup_id, key);
                        }
                    });
                }
            });
    }
}

fn meters(app: &App, ui: &Ui, rect: Rect, track: &Track) {
    let levels = if app.editor.transport.playing {
        let time = app.editor.project.time.seconds_at(app.editor.transport.position);
        app.synthesis.track_meter(track.id, time)
    } else {
        [0.0; 2]
    };
    for (channel, amplitude) in levels.into_iter().enumerate() {
        let x = rect.right() - 17.0 + channel as f32 * 6.0;
        let r = Rect::from_min_max(pos2(x, rect.top() + 10.0), pos2(x + 4.0, rect.bottom() - 8.0));
        ui.painter().rect_filled(r, 1, PANEL().lerp_to_gamma(TEXT(), 0.17));
        if amplitude > 0.0 {
            let fraction = (1.0 + amplitude.log10() / 2.4).clamp(0.0, 1.0);
            let lit = Rect::from_min_max(pos2(x, r.bottom() - r.height() * fraction), r.max);
            ui.painter().rect_filled(lit, 1, TrackColors::new(track).accent);
        }
    }
}

fn switch(app: &mut App, ui: &Ui, rect: Rect, track: &Track, id: Id, field: &str) {
    let value = track.mixer.get(field).and_then(Value::as_bool).unwrap_or(false);
    let (text, label) = if field == "mute" { ("M", t("音轨静音")) } else { ("S", t("音轨独奏")) };
    let response = ui.interact(rect.expand(1.0), id.with(field), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), value, label));
    let surface = super::surface(app.editor.selected_tracks.contains(&track.id));
    let color = if value {
        TrackColors::new(track).accent
    } else if response.hovered() {
        BUTTON_HOVER()
    } else {
        surface.lerp_to_gamma(TEXT(), 0.13)
    };
    let stroke = if response.has_focus() {
        Stroke::new(1.0, TEXT())
    } else {
        Stroke::new(0.5, color.lerp_to_gamma(TEXT(), 0.07))
    };
    ui.painter().rect(rect, 2, color, stroke, StrokeKind::Inside);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(9.0),
        if value { CANVAS() } else { TEXT() },
    );
    if response.on_hover_text(label).clicked() {
        set(app, track, field, (!value).into());
    }
}

#[derive(Clone, Copy)]
struct Drag {
    start: f64,
    origin: Pos2,
    moved: bool,
    cancelled: bool,
}

struct KnobResponse {
    value: f64,
    commit: Option<f64>,
    changing: bool,
    precise: bool,
    hovered: bool,
    pressed: bool,
}

fn knob(ui: &Ui, id: Id, center: Pos2, track: &Track, control: Control, hover: bool) -> KnobResponse {
    let old = control.value(track);
    let rect = Rect::from_center_size(center, vec2(22.0, 25.0));
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let drag_id = id.with("drag");
    let mut draft = ui.data(|d| d.get_temp::<Drag>(drag_id));
    let mut value = old;
    let mut commit = None;
    let (pressed, down, released, start, latest, offset, escape) = ui.input(|i| {
        (
            i.pointer.button_pressed(PointerButton::Primary),
            i.pointer.button_down(PointerButton::Primary),
            i.pointer.button_released(PointerButton::Primary),
            i.pointer.press_origin(),
            i.pointer.latest_pos(),
            i.viewport().inner_rect.map_or(Vec2::ZERO, |r| r.min.to_vec2()),
            i.key_pressed(Key::Escape),
        )
    });
    let pointer = |p: Pos2| pos2((p.x + offset.x).floor(), (p.y + offset.y).floor());
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    if (pressed && response.is_pointer_button_down_on()
        || response.drag_started_by(PointerButton::Primary) && draft.is_none())
        && let Some(pos) = start
    {
        draft = Some(Drag { start: old, origin: pointer(pos), moved: false, cancelled: false });
    }
    if let Some(drag) = draft.as_mut() {
        if escape || old != drag.start {
            drag.cancelled = true;
        }
        if !drag.cancelled
            && let Some(pos) = latest
        {
            let d = pointer(pos) - drag.origin;
            drag.moved |= d != Vec2::ZERO;
            if drag.moved {
                let (low, high) = control.limits();
                value = control.rounded(drag.start + f64::from(d.x - d.y) * (high - low) / 250.0);
                if released {
                    commit = Some(value);
                }
            }
        }
        if !down {
            draft = None;
        }
    }
    ui.data_mut(|d| {
        if let Some(drag) = draft {
            d.insert_temp(drag_id, drag);
        } else {
            d.remove::<Drag>(drag_id);
        }
    });
    let (min, max) = control.limits();
    ui.input(|input| {
        use accesskit::{Action, ActionData};
        let increase = input.num_accesskit_action_requests(id, Action::Increment);
        let decrease = input.num_accesskit_action_requests(id, Action::Decrement);
        if increase != decrease {
            commit = Some(control.rounded(old + (increase as f64 - decrease as f64) * control.step()));
        }
        for request in input.accesskit_action_requests(id, Action::SetValue) {
            if let Some(ActionData::NumericValue(n)) = request.data
                && n.is_finite()
            {
                commit = Some(n.clamp(min, max));
            }
        }
    });
    if hover && response.hovered() && draft.is_none() && !ui.ctx().text_edit_focused()
        && let Some(new) = direct::wheel(ui, id, control, old)
    {
        commit = Some(new);
    }
    let reset = crate::ui::double_click(&response);
    if reset {
        commit = Some(0.);
    }
    value = commit.unwrap_or(value);
    response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), value, control.label()));
    ui.ctx().accesskit_node_builder(id, |node| {
        use accesskit::Action;
        node.set_min_numeric_value(min);
        node.set_max_numeric_value(max);
        node.set_numeric_value_step(control.step());
        node.add_action(Action::SetValue);
        if value > min {
            node.add_action(Action::Decrement);
        }
        if value < max {
            node.add_action(Action::Increment);
        }
    });
    let ink = if response.hovered() || response.dragged() || response.has_focus() {
        TEXT()
    } else {
        PANEL().lerp_to_gamma(TEXT(), 0.45)
    };
    ui.painter().circle_stroke(center, 9.5, Stroke::new(1.0, ink));
    if control == Control::Pan {
        ui.painter()
            .line_segment([center - vec2(0.0, 13.0), center - vec2(0.0, 11.5)], Stroke::new(1.0, TEXT()));
    }
    let position = if value < 0.0 { value / -min } else { value / max };
    let angle = (-90.0 + position.clamp(-1.0, 1.0) as f32 * 144.0).to_radians();
    let direction = vec2(angle.cos(), angle.sin());
    let (a, b, w) = (3.8, 7.2, 1.75);
    ui.painter().line_segment([center + direction * a, center + direction * b], Stroke::new(w, ink));
    let changing = draft.is_some_and(|d| d.moved && !d.cancelled);
    let precise = response.secondary_clicked()
        || response.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Enter));
    KnobResponse { value, commit: commit.filter(|v| *v != old), changing, precise, hovered: response.hovered(),
        pressed: reset || response.is_pointer_button_down_on() }
}

#[derive(Clone, Default)]
struct NumberEntry {
    source: f64,
    text: String,
    changed: bool,
    frame: u64,
}

fn numeric(app: &mut App, ui: &mut Ui, track: &Track, control: Control, focus: bool) {
    let value = control.value(track);
    let id = ui.id().with(("number", control.key()));
    let frame = ui.ctx().cumulative_frame_nr();
    ui.horizontal(|ui| {
        let (caption, field_width) = (control.label(), (ui.available_width() * 0.43).min(74.0));
        let label = ui.label(caption);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut entry = ui
                .data_mut(|d| d.remove_temp::<NumberEntry>(id))
                .filter(|e| e.source == value && e.frame + 1 >= frame)
                .unwrap_or_else(|| NumberEntry {
                    source: value,
                    text: control.digits(value),
                    changed: false,
                    frame,
                });
            let response = ui
                .add_sized(
                    vec2(field_width, 21.0),
                    crate::ui::number_editor(&mut entry.text)
                        .id(id)
                        .char_limit(15)
                        .horizontal_align(Align::Center),
                )
                .labelled_by(label.id);
            entry.changed |= response.changed();
            if focus {
                response.request_focus();
            }
            if (focus || response.gained_focus())
                && let Some(mut state) = TextEdit::load_state(ui.ctx(), id)
            {
                state.cursor.set_char_range(Some(CCursorRange::two(
                    CCursor::new(0),
                    CCursor::new(entry.text.chars().count()),
                )));
                state.store(ui.ctx(), id);
            }
            if response.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                response.surrender_focus();
                return;
            }
            if response.lost_focus()
                && entry.changed
                && !ui.input(|i| i.key_pressed(Key::Escape))
                && let Ok(new) = entry.text.trim().parse::<f64>()
                && new.is_finite()
            {
                let (min, max) = control.limits();
                let new = new.clamp(min, max);
                if new != value {
                    set(app, track, control.key(), new.into());
                }
            } else if response.has_focus() {
                entry.frame = frame;
                ui.data_mut(|d| {
                    d.insert_temp(id, entry);
                });
            }
        });
    });
}
