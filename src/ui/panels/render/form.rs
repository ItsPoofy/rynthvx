use super::{Extra, error};
use crate::{
    app::App,
    i18n::t,
    synthesis::runtime::export_directory,
    ui::{icons::Icon, theme::*},
};
use eframe::egui::*;

pub(super) fn show(app: &mut App, ui: &mut Ui, config: &mut Extra, instrument: bool) -> bool {
    let (side, top, h) = if instrument { (16, 12, 32.) } else { (18, 20, 28.) };
    let mut export = false;
    Frame::new().inner_margin(Margin { left: side, right: side, top, bottom: 23 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.push_id(app.editor.instance, |ui| {
            let mut pick = false;
            label(ui, t("目标文件夹"));
            ui.horizontal(|ui| {
                let width = (ui.available_width() - h - 1.).max(20.);
                input(ui, config, "destination", width, h);
                ui.add_space(1.);
                pick = folder_button(ui, h).clicked();
            });
            if pick {
                let mut picker = rfd::FileDialog::new().set_title(t("选择导出文件夹"));
                let directory = config.get("destination").and_then(serde_json::Value::as_str).unwrap_or("");
                if let Ok(path) = export_directory(directory, app.path.as_deref()) {
                    picker = picker.set_directory(path);
                }
                if let Some(path) = picker.pick_folder() {
                    config.insert("destination".into(), path.display().to_string().into());
                }
            }
            ui.add_space(20.);
            label(ui, t("文件名称"));
            input(ui, config, "filename", ui.available_width(), h);
            ui.add_space(if instrument { 12. } else { 14. });
            let flag = |key: &str| config.get(key).and_then(serde_json::Value::as_bool).unwrap_or(false);
            let (gain, pan, mut effects) = (flag("bypassGain"), flag("bypassPan"), flag("bypassEffects"));
            let mut levels = gain && pan;
            if option(ui, &mut levels, t("Bypass mixer volume and pan"), gain != pan, h + 2.) {
                config.insert("bypassGain".into(), levels.into());
                config.insert("bypassPan".into(), levels.into());
            }
            if option(ui, &mut effects, t("绕过效果"), false, h + 2.) {
                config.insert("bypassEffects".into(), effects.into());
            }
            ui.add_space(if instrument { 16. } else { 14. });
            let ready = !app.editor.is_editing() && app.synthesis.export_ready(app.editor.revision);
            let label = RichText::new(t("导出为文件")).font(section_title_font());
            let size = vec2(ui.available_width(), h);
            export = crate::ui::prompt::action_button(
                ui,
                Button::new(label).corner_radius(4),
                size,
                ready,
                BUTTON(),
            )
            .clicked();
        });
        if app.synthesis.is_exporting() {
            ui.add_space(8.);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(t("正在导出…"));
            });
        }
        if let Some(result) = &app.synthesis.export_result {
            ui.add_space(8.);
            match result {
                Ok(paths) => {
                    ui.label(crate::lformat!("已导出 {} 个文件", paths.len())).on_hover_text(
                        paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n"),
                    );
                }
                Err(message) => error(ui, message),
            }
        }
    });
    export
}

fn label(ui: &mut Ui, text: &str) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 18.),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add(Label::new(RichText::new(text).color(MUTED())).truncate());
        },
    );
    ui.add_space(6.);
}

fn input(ui: &mut Ui, config: &mut Extra, key: &'static str, width: f32, height: f32) {
    let id = ui.make_persistent_id(("render", key));
    let mut text = config.get(key).and_then(serde_json::Value::as_str).unwrap_or_default().to_owned();
    let focus = ui.memory(|m| m.has_focus(id));
    let font = FontId::proportional(12.);
    let preview = key == "destination"
        && !focus
        && ui.painter().layout_no_wrap(text.clone(), font.clone(), TEXT()).size().x > width - 14.;
    let field = TextEdit::singleline(&mut text)
        .id(id)
        .vertical_align(Align::Center)
        .font(font)
        .margin(vec2(7., 0.))
        .background_color(BUTTON())
        .clip_text(true)
        .horizontal_align(if preview { Align::Max } else { Align::Min });
    let response = ui.add_sized(vec2(width, height), field);
    if response.changed() {
        config.insert(key.into(), text.into());
    }
}

fn option(ui: &mut Ui, checked: &mut bool, label: &str, mixed: bool, h: f32) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    r.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *checked, label));
    if r.clicked() {
        *checked = !*checked;
    }
    let color = if r.hovered() || r.has_focus() { TEXT() } else { MUTED() };
    mark(ui, rect.left_center() + vec2(7., 0.), *checked, mixed && !r.clicked(), color);
    let bound = Rect::from_min_max(rect.min + vec2(20., 0.), rect.max);
    let mut inner = crate::ui::child(ui, bound, r.id.with("label"));
    inner.horizontal_centered(|ui| {
        ui.add(
            Label::new(RichText::new(label).color(color))
                .truncate()
                .selectable(false)
                .sense(Sense::hover()),
        );
    });
    r.clicked()
}

pub(super) fn mark(ui: &Ui, center: Pos2, checked: bool, mixed: bool, color: Color32) {
    let r = Rect::from_center_size(center, Vec2::splat(13.));
    ui.painter().rect(
        r,
        2,
        if checked || mixed { color } else { Color32::TRANSPARENT },
        Stroke::new(0.9, color),
        StrokeKind::Inside,
    );
    if mixed {
        ui.painter().hline(r.shrink(3.).x_range(), r.center().y, Stroke::new(1., PANEL()));
    } else if checked {
        Icon::CheckMark.paint(ui, r.shrink(1.), PANEL());
    }
}

fn folder_button(ui: &mut Ui, h: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(h), Sense::click());
    let label = t("选择目标文件夹");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    ui.painter().rect(
        rect,
        4,
        if response.hovered() { BUTTON_HOVER() } else { BUTTON() },
        Stroke::new(0.5, palette::tokens().divider),
        StrokeKind::Inside,
    );
    Icon::RenderFolder.paint(ui, Rect::from_center_size(rect.center(), Vec2::splat(16.)), MUTED());
    response.on_hover_text(label)
}
