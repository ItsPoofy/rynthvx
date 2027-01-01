use crate::{
    app::App,
    model::Parameter,
    ui::{
        icons::{Icon, IconButton},
        state::{CurveTool, DragPayload, Lane},
        theme::*,
    },
};
use eframe::egui::*;

fn additional(app: &App) -> (Vec<String>, Vec<Parameter>) {
    let mut modes = app
        .voice_inventory()
        .and_then(|v| v.configuration.as_ref())
        .map(|v| v.vocal_mode_names().to_vec())
        .unwrap_or_default();
    let settings = app.synthesis.library.settings.experiments;
    let mut extra = Vec::new();
    if settings.active(settings.dds_controls) {
        if let Ok((_, controls)) = app.editor.experiment_controls() {
            if controls.dds.default_as_style {
                extra.push(Parameter::Experimental {
                    key: "ddsDefaultStyle".into(),
                    label: "Default vocal mode offset".into(),
                });
            }
            for (index, slot) in controls.dds.phonemes.iter().enumerate() {
                extra.push(Parameter::Experimental {
                    key: format!("ddsPhoneMix_{}", slot.id),
                    label: format!("{} · {}", index + 1, crate::ui::phoneme_text::label(&slot.token)),
                });
            }
        }
    }
    if settings.active(settings.growl) {
        for (key, label) in [("growl_amplitude", "嘶吼幅度"), ("growl_frequency", "嘶吼频率")] {
            extra.push(Parameter::Experimental { key: key.into(), label: label.into() });
        }
    }
    if settings.active(settings.component_curves) {
        for name in &modes {
            for (key, label) in [("pitch", "音高"), ("timbre", "音色"), ("pronunciation", "发音")] {
                if key != "timbre"
                    && app
                        .voice_inventory()
                        .and_then(|v| v.configuration.as_ref())
                        .is_some_and(|c| c.family != crate::synthesis::voice::VoiceFamily::Sv2)
                {
                    continue;
                }
                extra.push(Parameter::Experimental {
                    key: format!("vocalModeComponent_{key}:{name}"),
                    label: format!("{name} · {}", crate::i18n::t(label)),
                });
            }
        }
    }
    if settings.active(settings.voice_blending) {
        if let Ok((_, controls)) = app.editor.experiment_controls() {
            for target in controls.voices {
                let name = app.synthesis.library.entry(&target.voice).map_or_else(
                    || target.voice.revision.to_string(),
                    |e| format!("{} · {}", e.display_name, e.revision),
                );
                extra.push(Parameter::Experimental {
                    key: format!("voiceBlend_{}:{}", target.voice.database_id, target.voice.revision),
                    label: format!("{} · {name}", crate::i18n::t("歌声混合")),
                });
            }
        }
    }
    if !settings.enabled
        && app
            .voice_inventory()
            .and_then(|v| v.configuration.as_ref())
            .is_some_and(|c| c.family == crate::synthesis::voice::VoiceFamily::Sv1)
    {
        modes.clear();
    }
    (modes, extra)
}

pub(super) fn show(app: &mut App, ui: &mut Ui, lane: &mut Lane) {
    let width = ui.available_width();
    let compact = width < 526.;
    ui.spacing_mut().item_spacing.x = 0.;
    ui.horizontal_centered(|ui| {
        let drag = if width < 370. { 26. } else { 48. };
        let (r, handle) = ui.allocate_exact_size(vec2(drag, 30.), Sense::drag());
        Icon::Curve.paint(ui, Rect::from_center_size(r.center(), Vec2::splat(14.)), MUTED());
        handle.dnd_set_drag_payload(DragPayload::Lane(lane.id));
        let cap = if compact { 152. } else { 168. };
        let reserve = if compact { 69. } else { 337. };
        let limit = ((width - drag - reserve) * 0.5).clamp(42., cap);
        selector(app, ui, &mut lane.foreground, false, limit);
        if ui
            .add(
                IconButton::new(Icon::GraphSwap, crate::i18n::t("交换前景与背景参数"))
                    .size(vec2(24., 30.))
                    .icon_size(14.),
            )
            .clicked()
        {
            std::mem::swap(&mut lane.foreground, &mut lane.background);
        }
        selector(app, ui, &mut lane.background, true, limit);
        ui.add_space(6.);
        let enabled = lane.foreground != Parameter::Rap
            && super::parameter_unavailable(app, &lane.foreground).is_none();
        if compact {
            let resp = ui.add_enabled(
                enabled,
                IconButton::new(Icon::MoreVertical, crate::i18n::t("参数"))
                    .size(vec2(28., 26.))
                    .icon_size(16.),
            );
            Popup::menu(&resp).style(crate::ui::chrome::menu_style).show(|ui| {
                ui.set_width(300.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    editing(app, ui, lane)
                });
            });
        } else {
            ui.add_enabled_ui(enabled, |ui| editing(app, ui, lane));
        }
    });
}

fn editing(app: &mut App, ui: &mut Ui, lane: &mut Lane) {
    for (tool, tip) in [
        (CurveTool::Point, crate::i18n::t("控制点工具")),
        (CurveTool::Pencil, crate::i18n::t("铅笔工具")),
        (CurveTool::Line, crate::i18n::t("直线工具")),
    ] {
        if tool_button(ui, lane.tool == tool, tip, |ui, r, c| paint_tool(ui, r, c, tool)).clicked() {
            lane.tool = tool;
        }
    }
    ui.add_space(6.0);
    let mode = app
        .editor
        .group()
        .and_then(|g| g.automation(&lane.foreground))
        .map_or("cubic", |c| c.mode.as_str())
        .to_owned();
    for (value, tip) in [
        ("linear", crate::i18n::t("线性插值")),
        ("cosine", crate::i18n::t("余弦插值")),
        ("cubic", crate::i18n::t("三次样条插值")),
    ] {
        if ui
            .add_enabled_ui(app.editor.reference.is_some(), |ui| {
                tool_button(ui, mode == value, tip, |ui, r, c| paint_interpolation(ui, r, c, value))
            })
            .inner
            .clicked()
        {
            app.editor.begin(crate::i18n::t("参数插值模式"));
            app.editor.group_mut().unwrap().automation_mut(&lane.foreground).mode = value.into();
            app.editor.finish();
        }
    }
    if ui.available_width() > 95. {
        ui.add_space(8.);
        ui.label(RichText::new(crate::i18n::t("缩放")).color(MUTED()));
    }
    ui.add(DragValue::new(&mut lane.zoom).range(50.0..=200.0).speed(10.0).suffix("%"));
}

fn selector(app: &App, ui: &mut Ui, selected: &mut Parameter, background: bool, limit: f32) {
    let label = crate::ui::parameter_label(selected).into_owned();
    let reason = super::parameter_unavailable(app, selected);
    let color = if reason.is_some() || background { MUTED() } else { TEXT() };
    let title = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.), color);
    let width = (title.size().x + 14.).min(limit);
    let (r, response) = ui.allocate_exact_size(vec2(width, 30.), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, ui.is_enabled(), label.as_str()));
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(r.shrink(2.), 3, BUTTON_HOVER());
    }
    let clipped = title.size().x + 12. > width;
    if clipped {
        let mut child = crate::ui::child(ui, r.shrink2(vec2(5., 0.)), response.id.with("caption"));
        child.horizontal_centered(|ui| {
            ui.add(
                Label::new(RichText::new(&label).color(color).size(12.))
                    .sense(Sense::hover())
                    .selectable(false)
                    .truncate(),
            )
        });
    } else {
        ui.painter().galley(r.center() - title.size() * 0.5, title, color);
    }
    Popup::menu(&response).style(crate::ui::chrome::menu_style).show(|ui| {
        let (modes, extra) = additional(app);
        let second = !modes.is_empty() || !extra.is_empty();
        let screen = ui.ctx().content_rect().size();
        let width = (screen.x / (if second { 2. } else { 1. }) - 28.).clamp(90., 188.);
        let height = (screen.y - 54.).max(100.);
        ui.set_width(if second { 2. * width + 6. } else { width });
        ui.spacing_mut().item_spacing = vec2(6., 0.);
        ui.set_max_height(height);
        ScrollArea::vertical()
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, true])
            .id_salt(("parameters", response.id))
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        heading(ui, "基本参数");
                        for param in Parameter::ALL {
                            parameter_option(app, ui, selected, param);
                        }
                    });
                    if second {
                        ui.vertical(|ui| {
                            ui.set_width(width);
                            if !modes.is_empty() {
                                heading(ui, "唱法");
                                for name in modes {
                                    parameter_option(
                                        app,
                                        ui,
                                        selected,
                                        Parameter::VocalMode(format!("vocalMode_{name}")),
                                    );
                                }
                            }
                            if !extra.is_empty() {
                                heading(ui, "实验功能");
                                for param in extra {
                                    parameter_option(app, ui, selected, param);
                                }
                            }
                        });
                    }
                });
            });
    });
    if let Some(reason) = reason {
        response.on_hover_text(crate::i18n::t(reason));
    } else if clipped {
        response.on_hover_text(label);
    }
}

fn heading(ui: &mut Ui, key: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::hover());
    ui.painter().text(
        r.left_center() + vec2(4., 0.),
        Align2::LEFT_CENTER,
        crate::i18n::t(key),
        FontId::proportional(12.),
        MUTED(),
    );
}

fn parameter_option(app: &App, ui: &mut Ui, parameter: &mut Parameter, value: Parameter) {
    let reason = super::parameter_unavailable(app, &value);
    let enabled = reason.is_none();
    let checked = *parameter == value;
    let has_points =
        app.editor.group().and_then(|g| g.automation(&value)).is_some_and(|c| !c.points.is_empty());
    let ink = if !enabled {
        MUTED()
    } else if checked || has_points {
        accent(ui)
    } else {
        TEXT()
    };
    let label = crate::ui::parameter_label(&value);
    let (r, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), 26.),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, enabled, checked, label.as_ref()));
    if enabled && (response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(r, 2, BUTTON_HOVER());
    }
    if checked {
        Icon::MenuCheck.paint(
            ui,
            Rect::from_center_size(r.left_center() + vec2(10., 0.), Vec2::splat(13.)),
            ink,
        );
    }
    let mut job = text::LayoutJob::simple_singleline(label.to_string(), FontId::proportional(12.), ink);
    job.wrap = text::TextWrapping::truncate_at_width((r.width() - 26.).max(1.));
    let text = ui.painter().layout_job(job);
    let clipped = text.elided;
    ui.painter().galley(r.left_center() + vec2(21., -text.size().y * 0.5), text, ink);
    if let Some(reason) = reason {
        response.on_hover_text(crate::i18n::t(reason));
    } else if response.clicked() {
        *parameter = value;
        ui.close();
    } else if clipped {
        response.on_hover_text(label);
    }
}
fn tool_button(ui: &mut Ui, selected: bool, tip: &str, paint: impl FnOnce(&Ui, Rect, Color32)) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(34.0, 30.0), Sense::click());
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(r.shrink(1.0), 2, if selected { BUTTON_ACTIVE() } else { BUTTON_HOVER() });
    }
    paint(ui, r.shrink2(vec2(10.0, 8.0)), if selected { TEXT() } else { MUTED() });
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), selected, tip));
    response.on_hover_text(tip)
}
fn paint_tool(ui: &Ui, r: Rect, color: Color32, tool: CurveTool) {
    let icon = match tool {
        CurveTool::Point => Icon::GraphPoint,
        CurveTool::Pencil => Icon::GraphPencil,
        CurveTool::Line => Icon::GraphLine,
    };
    icon.paint(ui, Rect::from_center_size(r.center(), Vec2::splat(14.0)), color);
}

fn paint_interpolation(ui: &Ui, r: Rect, color: Color32, mode: &str) {
    let icon = match mode {
        "linear" => Icon::GraphLinear,
        "cosine" => Icon::GraphCosine,
        _ => Icon::GraphCubic,
    };
    icon.paint(ui, Rect::from_center_size(r.center(), Vec2::splat(14.0)), color);
}
