use crate::{
    app::App,
    model::Parameter,
    ui::{
        control_hints::{Hint, ResponseHintExt, hint},
        icons::{Icon, IconButton},
        state::{CurveTool, DragPayload, Lane},
        theme::*,
        timeline::GUTTER,
    },
};
use eframe::egui::*;

mod tool_icons;

/// Height of the parameter lane toolbar.
pub(super) const HEIGHT: f32 = 32.0;
const BUTTON: Vec2 = vec2(32.0, 24.0);
const BUTTON_GAP: f32 = 2.0;

pub(super) fn show(app: &mut App, ui: &mut Ui, lane: &mut Lane) {
    let modes = app
        .voice_inventory()
        .and_then(|v| v.configuration.as_ref())
        .map(|v| v.vocal_mode_names().to_vec())
        .unwrap_or_default();
    let settings=app.synthesis.library.settings.experiments;
    let mut extra=Vec::new();
    if settings.active(settings.dds_controls)
        && let Ok((_,controls))=app.editor.experiment_controls() {
            if controls.dds.default_as_style {extra.push(Parameter::Experimental {key:"ddsDefaultStyle".into(),label:"Default vocal mode offset".into()});}
            for (index,slot) in controls.dds.phonemes.iter().enumerate() {
                extra.push(Parameter::Experimental {key:format!("ddsPhoneMix_{}",slot.id),label:format!("{} · {}",index+1,slot.token)});
            }
        }
    if settings.active(settings.growl) {
        for (key,label) in [("growl_amplitude","Growl Amplitude"),("growl_frequency","Growl Frequency")] {
            extra.push(Parameter::Experimental {key:key.into(),label:label.into()});
        }
    }
    if settings.active(settings.component_curves) {
        for name in &modes {for (key,label) in [("pitch","Pitch"),("timbre","Timbre"),("pronunciation","Pronun.")] {
            if key!="timbre" && app.voice_inventory().and_then(|v|v.configuration.as_ref()).is_some_and(|c|c.family!=crate::synthesis::voice::VoiceFamily::Sv2) {continue;}
            extra.push(Parameter::Experimental {key:format!("vocalModeComponent_{key}:{name}"),label:format!("{name} · {}",crate::i18n::t(label))});
        }}
    }
    if settings.active(settings.voice_blending)
        && let Ok((_,controls))=app.editor.experiment_controls() {for target in controls.voices {
            let name=app.synthesis.library.entry(&target.voice).map_or_else(||target.voice.revision.to_string(),|e|format!("{} · {}",e.display_name,e.revision));
            extra.push(Parameter::Experimental {key:format!("voiceBlend_{}:{}",target.voice.database_id,target.voice.revision),label:format!("{} · {name}",crate::i18n::t("Voice blend offset"))});
        }}
    ui.spacing_mut().item_spacing.x = 0.0;
    ui.visuals_mut().button_frame = false;
    ui.spacing_mut().button_padding.x = 0.0;
    ui.horizontal_centered(|ui| {
        let (r, response) = ui.allocate_exact_size(vec2(GUTTER, HEIGHT), Sense::drag());
        Icon::Curve.paint(ui, Rect::from_center_size(r.center(), Vec2::splat(tool_icons::ICON_SIZE)), MUTED());
        response.dnd_set_drag_payload(DragPayload::Lane(lane.id));
        ui.add_space(12.0);
        selector(
            app,
            ui,
            &mut lane.foreground,
            &modes,
            &extra,
            TEXT(),
            hint(
                "Parameter for Editing",
                "Set the parameter on the foreground to be edited.",
            ),
        );
        ui.add_space(8.0);
        if ui
            .add(
                IconButton::new(Icon::Swap, crate::i18n::t("Swap foreground and background parameters"))
                    .control_hint(hint("Exchange Button", "Swap edit/display parameters."))
                    .size(vec2(14.0, HEIGHT - 2.0))
                    .icon_size(14.0),
            )
            .clicked()
        {
            std::mem::swap(&mut lane.foreground, &mut lane.background);
        }
        ui.add_space(8.0);
        selector(
            app,
            ui,
            &mut lane.background,
            &modes,
            &extra,
            MUTED(),
            hint(
                "Parameter for Display",
                "Set the parameter on the background to be displayed.",
            ),
        );

        ui.add_enabled_ui(lane.foreground != Parameter::Rap && super::parameter_unavailable(app,&lane.foreground).is_none(), |ui| {
        separator(ui, 10.0, 6.0);
        for (index, (tool, tool_hint)) in [
            (
                CurveTool::Point,
                hint("Control Point Tool", "Edit the parameter by adding and moving control points."),
            ),
            (
                CurveTool::Pencil,
                hint(
                    "Freehand Drawing Tool",
                    "Edit the parameter by drawing curves, which will be converted into control points internally.",
                ),
            ),
            (
                CurveTool::Line,
                hint(
                    "Line Drawing Tool",
                    "Edit the parameter by drawing straight lines. This will erase all existing points overlapping with the line.",
                ),
            ),
        ].into_iter().enumerate() {
            if index > 0 {ui.add_space(BUTTON_GAP);}
            if tool_button(ui, lane.tool == tool, tool_hint, |ui, r, c| tool_icons::tool(ui, r, c, tool)).clicked()
            {
                lane.tool = tool;
            }
        }
        separator(ui, 2.0, 8.0);
        let mode = app
            .editor
            .group()
            .and_then(|g| g.automation(&lane.foreground))
            .map_or("cubic", |c| c.mode.as_str())
            .to_owned();
        for (index, (value, mode_hint)) in [
            ("linear", hint("Linear Interpolation Mode", "Connect the points with straight lines.")),
            ("cosine", hint("Cosine Interpolation Mode", "Connect the points with cosine curves.")),
            ("cubic", hint("Spline Interpolation Mode", "Connect the points with cubic splines.")),
        ].into_iter().enumerate() {
            if index > 0 {ui.add_space(BUTTON_GAP);}
            if ui
                .add_enabled_ui(app.editor.reference.is_some(), |ui| {
                    tool_button(ui, mode == value, mode_hint, |ui, r, c| tool_icons::interpolation(ui, r, c, value))
                })
                .inner
                .clicked()
            {
                app.editor.begin(crate::i18n::t("Parameter Interpolation"));
                app.editor
                    .group_mut()
                    .unwrap()
                    .automation_mut(&lane.foreground)
                    .mode = value.into();
                app.editor.finish();
            }
        }
        // The button groups are 98 wide with a 2px overhang on the last button.
        ui.add_space(10.0);
        ui.add_space(1.0);
        ui.label(RichText::new(crate::i18n::t("Zoom")).color(MUTED()));
        ui.add_space(1.0 + 4.0);
        ui.add_sized(
            vec2(44.0, BUTTON.y),
            DragValue::new(&mut lane.zoom)
                .range(50.0..=200.0)
                .speed(10.0)
                .suffix("%"),
        );
        });
    });
}

fn selector(app:&App, ui: &mut Ui, parameter: &mut Parameter, modes: &[String],extra:&[Parameter],color:Color32, hint_info: Hint) {
    let reason=super::parameter_unavailable(app,parameter);
    let response=ui.menu_button(RichText::new(crate::ui::parameter_label(parameter)).color(if reason.is_some(){MUTED()}else{color}), |ui| {
        ui.visuals_mut().button_frame = true;
        let font = TextStyle::Button.resolve(ui.style());

        let text_width = Parameter::ALL
            .iter()
            .map(|p|crate::ui::parameter_label(p).into_owned())
            .chain(modes.iter().cloned())
            .chain(extra.iter().map(|p|crate::ui::parameter_label(p).into_owned()))
            .chain([crate::i18n::t("Base Parameters"), crate::i18n::t("Vocal Mode")].map(str::to_owned))
            .map(|label| {
                ui.painter()
                    .layout_no_wrap(label, font.clone(), TEXT())
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max);
        let width = (text_width + 2.0 * ui.spacing().button_padding.x + 32.0)
            .max(10.0 * font.size);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.label(RichText::new(crate::i18n::t("Base Parameters")).color(MUTED()));
                for p in Parameter::ALL {
                    let label = crate::ui::parameter_label(&p).into_owned();
                    let reason=super::parameter_unavailable(app,&p);
                    parameter_option(ui, parameter, p, &label, width,reason);
                }
            });
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.label(RichText::new(crate::i18n::t("Vocal Mode")).color(MUTED()));
                for name in modes {
                    parameter_option(
                        ui,
                        parameter,
                        Parameter::VocalMode(format!("vocalMode_{name}")),
                        name,
                        width,
                        None,
                    );
                }
                if !extra.is_empty() {
                    ui.separator();ui.label(RichText::new(crate::i18n::t("Experimental controls")).color(MUTED()));
                    for value in extra {parameter_option(ui,parameter,value.clone(),&crate::ui::parameter_label(value),width,super::parameter_unavailable(app,value));}
                }
            });
        });
    }).response;
    if let Some(reason)=reason {response.on_hover_text(crate::i18n::t(reason));}
    else {response.control_hint(ui, hint_info);}
}
fn parameter_option(
    ui: &mut Ui,
    parameter: &mut Parameter,
    value: Parameter,
    label: &str,
    width: f32,
    reason: Option<&'static str>,
) {
    let size = vec2(width, ui.spacing().interact_size.y);
    let response=ui.add_enabled_ui(reason.is_none(),|ui|ui.add_sized(
            size,
            Button::selectable(*parameter == value, (label, Atom::grow()))
                .min_size(size)
                .wrap_mode(TextWrapMode::Extend),
        )).inner;
    if let Some(reason)=reason {response.on_disabled_hover_text(crate::i18n::t(reason));}
    else if response.clicked() {
        *parameter = value;
        ui.close();
    }
}
/// A 1px divider `before` px into a gap, followed by `after` px, inset 6px top and bottom.
fn separator(ui: &mut Ui, before: f32, after: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(before + after, HEIGHT), Sense::hover());
    let x = (r.left() + before).round() + 0.5;
    ui.painter().vline(x, r.shrink2(vec2(0.0, 6.0)).y_range(), Stroke::new(1.0, DIVIDER()));
}
fn tool_button(ui: &mut Ui, selected: bool, hint_info: Hint, paint: impl FnOnce(&Ui, Rect, Color32)) -> Response {
    let (r, response) = ui.allocate_exact_size(BUTTON, Sense::click());
    if selected || response.hovered() && ui.is_enabled() {
        ui.painter().rect_filled(r, 2, if selected { BUTTON_ACTIVE() } else { BUTTON_HOVER() });
    }
    let tint = if !ui.is_enabled() {
        MUTED().gamma_multiply(0.5)
    } else if selected {
        TEXT()
    } else {
        MUTED()
    };
    paint(ui, r, tint);
    response.control_hint(ui, hint_info)
}
