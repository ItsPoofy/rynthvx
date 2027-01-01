mod microphones;
pub(crate) use microphones::retain_extra;
mod dialog;
mod store;
mod target;
use crate::{
    app::App,
    ui::{
        icons::{Icon, IconButton},
        theme::*,
    },
};
pub use dialog::show as dialog;
use eframe::egui::*;
use std::path::PathBuf;
use store::{Preset, Store};
pub use target::Kind;
use target::Target;

#[derive(Default)]
pub struct State {
    library: Option<Result<(PathBuf, Store), String>>,
    naming: Option<Naming>,
    load_error_shown: bool,
}
impl State {
    pub fn is_naming(&self) -> bool {
        self.naming.is_some()
    }
}
struct Naming {
    target: Target,
    name: String,
    focus: bool,
}
fn library(state: &mut State) -> Result<&mut (PathBuf, Store), String> {
    if state.library.is_none() {
        state.library = Some(rynthv::platform::config_directory().and_then(|dir| {
            let path = dir.join("instrument-effects-presets.json");
            Store::load(&path).map(|s| (path, s))
        }));
    }
    state.library.as_mut().unwrap().as_mut().map_err(|e| e.clone())
}
pub(crate) fn popup_style() -> eframe::egui::style::StyleModifier {
    eframe::egui::style::StyleModifier::new(|s| {
        s.visuals.window_fill = BORDER().lerp_to_gamma(BUTTON(), 0.24);
        s.visuals.window_stroke = Stroke::new(0.5, EDGE());
        s.visuals.menu_corner_radius = CornerRadius::same(4);
        s.visuals.popup_shadow =
            Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(32) };
        s.spacing.menu_margin = Margin::same(4);
    })
}
fn effect_values_match(a: &serde_json::Value, b: &serde_json::Value, key: &str) -> bool {
    use serde_json::Value;
    if a == b {
        return true;
    }
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| effect_values_match(v, w, k)))
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(v, w)| effect_values_match(v, w, key))
        }
        (Value::Number(a), Value::Number(b))
            if matches!(
                key,
                "freq"
                    | "gain"
                    | "q"
                    | "threshold"
                    | "attack"
                    | "ratio"
                    | "preDelay"
                    | "decay"
                    | "dryWetRatio"
                    | "positionX"
                    | "positionY"
                    | "size"
                    | "reflectionGain"
                    | "pan"
            ) =>
        {
            a.as_f64().zip(b.as_f64()).is_some_and(|(a, b)| {
                let (a, b) = (a as f32, b as f32);
                a.is_finite() && a == b
            })
        }
        _ => false,
    }
}
pub(crate) fn picker_row(
    ui: &mut Ui,
    width: f32,
    label: &str,
    enabled: bool,
    checked: Option<bool>,
) -> Response {
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, r) =
            ui.allocate_exact_size(vec2(width, ui.spacing().interact_size.y.min(28.)), Sense::click());
        if checked == Some(true) {
            ui.painter().rect_filled(rect, 2, ui.visuals().window_fill.lerp_to_gamma(MUTED(), 0.08));
        } else if r.hovered() || r.has_focus() {
            ui.painter().rect_filled(rect, 2, BUTTON_HOVER());
        }
        let color = ui.visuals().override_text_color.unwrap_or_else(ICON_TOOL);
        if checked == Some(true) {
            Icon::MenuCheck.paint(
                ui,
                Rect::from_center_size(rect.left_center() + vec2(9., 0.), Vec2::splat(14.)),
                color,
            );
        }
        ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).text(
            rect.left_center() + vec2(20., 0.),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.),
            color,
        );
        r.widget_info(|| match checked {
            Some(selected) => {
                WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), selected, label)
            }
            None => WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label),
        });
        r
    })
    .inner
}
fn save(app: &mut App, state: &mut State, target: &Target, name: &str) -> Result<(), String> {
    if name.trim().is_empty() || name.chars().any(char::is_control) {
        return Err(crate::i18n::t("请输入预设名称，不能含控制字符").into());
    }
    if !target.valid(app) {
        return Err(crate::i18n::t("选中的音符组已经改变").into());
    }
    let (path, store) = library(state)?;
    let mut next = store.clone();
    next.scopes
        .entry(target.scope.clone())
        .or_default()
        .insert(name.into(), Preset { signature: target.signature.clone(), value: target.value.clone() });
    next.save(path)?;
    *store = next;
    target.apply(app, target.value.clone(), name)
}
struct Choice<'a> {
    name: &'a str,
    value: &'a serde_json::Value,
    enabled: bool,
    user: bool,
}
impl Choice<'_> {
    fn is_factory_mic(&self, target: &Target) -> bool {
        target.kind == Kind::Microphones && target.factory_mics && !self.name.is_empty() && !self.user
    }
    fn value_for(&self, target: &Target) -> serde_json::Value {
        if self.is_factory_mic(target) {
            microphones::apply_factory(self.value, &target.value)
        } else if target.kind == Kind::Instrument && self.name.is_empty() {
            serde_json::json!({"paramLoudness":0.0,"paramBreathiness":0.0,"transposeCents":0.0,"transposeSemitones":0.0})
        } else {
            self.value.clone()
        }
    }
}
fn choices<'a>(
    target: &'a Target,
    saved: Option<&'a std::collections::BTreeMap<String, Preset>>,
) -> Vec<Choice<'a>> {
    let mut rows = vec![Choice { name: "", value: &target.default, enabled: true, user: false }];
    if target.factory_mics {
        for (name, value) in microphones::NAMES.into_iter().zip(microphones::values()) {
            if !saved.and_then(|map| map.get(name)).is_some_and(|p| p.signature == target.signature) {
                rows.push(Choice { name, value, enabled: true, user: false });
            }
        }
    }
    rows.extend(saved.into_iter().flatten().map(|(name, p)| Choice {
        name,
        value: &p.value,
        enabled: p.signature == target.signature,
        user: true,
    }));
    rows
}
pub fn cycle(app: &mut App, kind: Kind, direction: isize) -> bool {
    let Ok(target) = Target::read(app, kind) else { return false };
    let mut state = std::mem::take(&mut app.control_presets);
    let result = (|| -> Result<bool, String> {
        let (_, store) = library(&mut state)?;
        let rows = choices(&target, store.scopes.get(&target.scope));
        let enabled: Vec<_> = rows.iter().filter(|r| r.enabled).collect();
        let current = enabled.iter().position(|r| r.name == target.name).unwrap_or(0) as isize;
        let next = (current + direction).clamp(0, enabled.len() as isize - 1) as usize;
        if next as isize == current {
            return Ok(false);
        }
        let selected = enabled[next];
        target.apply(app, selected.value_for(&target), selected.name)?;
        Ok(true)
    })();
    app.control_presets = state;
    match result {
        Ok(v) => v,
        Err(e) => {
            app.error = Some(e);
            false
        }
    }
}
pub fn show(app: &mut App, ui: &mut Ui, kind: Kind) -> bool {
    show_with_navigation(app, ui, kind).0
}
pub(crate) fn show_with_navigation(app: &mut App, ui: &mut Ui, kind: Kind) -> (bool, [bool; 2]) {
    let target = match Target::read(app, kind) {
        Ok(v) => v,
        Err(_) => return (false, [false; 2]),
    };
    let mut edges = [false; 2];
    let mut state = std::mem::take(&mut app.control_presets);
    let mut applied = false;
    let result = (|| -> Result<(), String> {
        let (_, store) = library(&mut state)?;
        let presets = store.scopes.get(&target.scope);
        let rows = choices(&target, presets);
        let current = rows.iter().position(|r| r.enabled && r.name == target.name).unwrap_or(0);
        let selected = &rows[current];
        let name = selected.name;
        if !app.editor.is_editing() {
            edges =
                [rows[..current].iter().any(|r| r.enabled), rows[current + 1..].iter().any(|r| r.enabled)];
        }
        let modified = !effect_values_match(&target.value, selected.value, "");
        let text = format!(
            "{}{}",
            if name.is_empty() { crate::i18n::t("Default") } else { name },
            if modified { "*" } else { "" }
        );
        let mut action = None;
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = 32.;
            let fill = if kind == Kind::Microphones { BORDER() } else { palette::tokens().surface };
            ui.visuals_mut().widgets.inactive.bg_fill = fill;
            ui.visuals_mut().widgets.inactive.weak_bg_fill = fill;
            ui.visuals_mut().widgets.open.weak_bg_fill = fill.lerp_to_gamma(BUTTON_HOVER(), 0.4);
            ui.visuals_mut().widgets.inactive.corner_radius = CornerRadius::same(4);
            ComboBox::from_id_salt(("control-preset", kind))
                .popup_style(popup_style())
                .icon(crate::ui::panels::controls::chevron)
                .width(ui.available_width())
                .selected_text(text)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show_ui(ui, |ui| {
                    ui.set_min_width(ui.available_width().max(180.));
                    ui.spacing_mut().item_spacing.y = 0.;
                    let width = ui.available_width();
                    for (id, label) in [(0, "保存"), (1, "保存为新的预设")] {
                        if picker_row(
                            ui,
                            width,
                            crate::i18n::t(label),
                            !app.editor.is_editing() && (id != 0 || selected.user),
                            None,
                        )
                        .clicked()
                        {
                            action = Some((id, name.to_owned()));
                            ui.close();
                        }
                    }
                    ui.separator();
                    if picker_row(
                        ui,
                        width,
                        crate::i18n::t("Default"),
                        !app.editor.is_editing(),
                        Some(name.is_empty() && !modified),
                    )
                    .clicked()
                    {
                        action = Some((2, String::new()));
                        ui.close();
                    }
                    for choice in rows.iter().skip(1) {
                        ui.horizontal(|ui| {
                            let width =
                                (ui.available_width() - if choice.user { 24. } else { 0. }).max(20.);
                            if picker_row(
                                ui,
                                width,
                                choice.name,
                                !app.editor.is_editing() && choice.enabled,
                                Some(choice.enabled && name == choice.name && !modified),
                            )
                            .clicked()
                            {
                                action = Some((2, choice.name.to_owned()));
                                ui.close();
                            }
                            if choice.user
                                && ui
                                    .add(
                                        IconButton::new(Icon::Close, crate::i18n::t("删除"))
                                            .size(vec2(20., 24.))
                                            .icon_size(12.),
                                    )
                                    .clicked()
                            {
                                action = Some((3, choice.name.to_owned()));
                            }
                        });
                    }
                });
        });
        match action {
            Some((0, label)) => save(app, &mut state, &target, &label)?,
            Some((1, label)) => {
                state.naming = Some(Naming { target: target.clone(), name: label, focus: true })
            }
            Some((2, label)) => {
                if let Some(choice) = rows.iter().find(|r| r.enabled && r.name == label) {
                    let value = choice.value_for(&target);
                    if label != target.name || !effect_values_match(&value, &target.value, "") {
                        target.apply(app, value, &label)?;
                    }
                    applied = true;
                }
            }
            Some((3, label)) => {
                let (path, store) = library(&mut state)?;
                let mut next = store.clone();
                if let Some(p) = next.scopes.get_mut(&target.scope) {
                    p.remove(&label);
                }
                next.save(path)?;
                *store = next;
            }
            _ => (),
        }
        Ok(())
    })();
    if let Err(e) = result {
        if !state.load_error_shown || !state.library.as_ref().is_some_and(Result::is_err) {
            app.error = Some(e);
        }
        state.load_error_shown = true;
    }
    app.control_presets = state;
    (applied, edges)
}
