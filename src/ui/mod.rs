pub mod about;
pub mod note_tools;
pub(crate) mod grid;
mod pitch_pixels;
pub mod arrangement;
pub(crate) mod status_bar;
pub mod arrangement_tracks;
pub mod chrome;
mod card;
pub mod extract_notes;
pub mod fill_lyrics;
mod edit_cursor;
pub mod first_run;
pub mod group_edit;
pub mod group_geometry;
pub mod icons;
pub mod instrumental;
pub mod instruments;
mod lane_tabs;
mod language_picker;
mod graph_surface;
mod graph_points;
mod knob;
pub(crate) mod slider;
pub mod lanes;
pub mod midi_import;
mod import_tracks;
pub mod musicxml_import;
pub mod recording;
pub mod modify_dialogs;
pub mod unison_split;
pub mod panels;
pub mod piano;
pub mod plugin_bar;
mod render_progress;
pub mod phonemes;
mod phoneme_candidates;
mod phoneme_alphabet;
mod phoneme_text;
pub mod prompt;
pub(crate) mod pipeline_diagnostics;
pub(crate) mod popup;
pub mod presets;
pub mod product_removal;
pub mod resource_manager;
mod resource_picker;
pub mod rename;
mod rendering_hint;
pub mod rocoflex;
mod rocoflex_gpu;
mod rocoflex_input;
mod rocoflex_presentation;
mod rocoflex_surface;
mod rocoflex_viewport;
pub mod retakes;
pub mod scale;
pub mod scripts;
pub mod scrollbars;
pub(crate) mod shortcuts;
pub mod settings;
pub mod library_install;
pub mod missing_voices;
pub mod sv1_migration;
pub mod state;
pub mod synthesis;
pub(crate) mod contextual_tooltips;
pub(crate) mod control_hints;
pub mod tempo_input;
pub mod theme;
pub mod time_edit;
pub mod time_tracks;
pub mod timeline;
pub mod tool_rail;
mod track_color;
pub mod track_header;
pub mod transport;
pub mod view_pan;
pub mod voice_finetuning;
pub mod voice_library;
pub mod workspace;

use eframe::egui::*;
pub fn parameter_label(parameter: &crate::model::Parameter) -> std::borrow::Cow<'_,str> {
    if let crate::model::Parameter::Experimental{key,label}=parameter {
        if key.starts_with("ddsPhoneMix_") {return format!("{} {label}",crate::i18n::t("Mix phoneme")).into();}
        if let Some((component,name))=key.strip_prefix("vocalModeComponent_").and_then(|v|v.split_once(':')) {
            let lane=match component {"pitch"=>"Pitch","timbre"=>"Timbre",_=>"Pronun."};
            return format!("{name} · {}",crate::i18n::t(lane)).into();
        }
        if key.starts_with("voiceBlend_") {
            return format!("{} · {}",crate::i18n::t("Voice blend offset"),label.split_once(" · ").map_or(label.as_str(),|(_,tail)|tail)).into();
        }
    }
    if matches!(parameter,crate::model::Parameter::VocalMode(_)) {parameter.label().into()}
    else {crate::i18n::t(parameter.label()).into()}
}
pub fn child(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug) -> Ui {
    let mut child = ui.new_child(UiBuilder::new().id(Id::new(id)).max_rect(rect));
    child.set_clip_rect(ui.clip_rect().intersect(rect));
    child
}
pub fn label(ui: &Ui, pos: Pos2, text: impl ToString, color: Color32) {
    ui.painter().text(
        pos,
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(12.0),
        color,
    );
}

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

pub fn pitch_class_name(pitch: i32) -> &'static str {
    NOTE_NAMES[pitch.rem_euclid(12) as usize]
}

pub fn pitch_name(pitch: i32) -> String {
    format!("{}{}", pitch_class_name(pitch), pitch.div_euclid(12) - 1)
}

pub fn section_title(ui: &mut Ui, text: &str, payload: state::DragPayload) -> Response {
    let response = ui.add(
        Label::new(
            RichText::new(text)
                .font(theme::section_title_font())
                .color(theme::TEXT()),
        )
        .selectable(false)
        .sense(Sense::drag()),
    );
    response.dnd_set_drag_payload(payload);
    response.on_hover_cursor(CursorIcon::Default)
}
fn text_field(text: &mut String) -> TextEdit<'_> {
    TextEdit::singleline(text)
        .vertical_align(Align::Center)
        .margin(vec2(7., 3.))
        .min_size(vec2(0., 28.))
}

fn typed_number(ui: &Ui) -> Option<String> {
    if !ui.is_enabled() || ui.ctx().text_edit_focused() || !ui.input(|i| i.focused && !i.pointer.any_down()) {
        return None;
    }
    ui.input_mut(|i| {
        let mut number = String::new();
        i.events.retain(|event| match event {
            Event::Text(text) if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit() || "+-.,".contains(c)) => {
                number.push_str(text);
                false
            }
            _ => true,
        });
        (!number.is_empty()).then_some(number)
    })
}

fn number_editor(text: &mut String) -> TextEdit<'_> {
    TextEdit::singleline(text).vertical_align(Align::Center).event_filter(EventFilter {
        escape: true,
        horizontal_arrows: true,
        vertical_arrows: true,
        ..Default::default()
    })
}

fn double_click(response: &Response) -> bool {
    if !response.clicked_by(PointerButton::Primary) { return false; }
    let Some(at) = response.interact_pointer_pos() else { return false; };
    let ctx = &response.ctx;
    let (delay, distance) = ctx.options(|opts| {
        (opts.input_options.max_double_click_delay, opts.input_options.max_click_dist)
    });
    let frame = ctx.cumulative_frame_nr();
    let time = ctx.input(|i| i.time);
    let key = response.id.with("click-pair");
    ctx.data_mut(|data| {
        let last = data.get_temp::<(u64, f64, Pos2, bool)>(key);
        if let Some((previous, _, _, result)) = last && previous == frame { return result; }
        let paired = last.is_some_and(|(_, when, point, paired)| {
            !paired && time - when < delay && at.distance(point) < distance
        });
        data.insert_temp(key, (frame, time, at, paired));
        paired
    })
}

pub(super) fn choice_row(ui:&mut Ui,label:&str,selected:bool)->Response {
    ui.spacing_mut().item_spacing.y=0.;
    let (rect,response)=ui.allocate_exact_size(vec2(ui.available_width(),26.),Sense::click());
    let ink=if ui.is_enabled() {theme::TEXT()}else{theme::MUTED()};
    if selected || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect.shrink2(vec2(0.,1.)),3,theme::BUTTON_HOVER());
    }
    if selected {
        icons::Icon::MenuCheck.paint(ui, Rect::from_center_size(rect.left_center() + vec2(10., 0.), Vec2::splat(13.)), ink);
    }
    let width=(rect.width()-26.).max(1.);
    let mut job=text::LayoutJob::simple_singleline(label.into(),FontId::proportional(12.),ink);
    job.wrap=text::TextWrapping::truncate_at_width(width);
    let galley=ui.painter().layout_job(job);
    let clipped=galley.elided;
    ui.painter().galley(rect.left_center()+vec2(21.,-galley.size().y*0.5),galley,ink);
    response.widget_info(||WidgetInfo::selected(WidgetType::Button,ui.is_enabled(),selected,label));
    if clipped {response.on_hover_text(label)}else{response}
}

pub(crate) fn open_directory(folder:&std::path::Path)->Result<(),String> {
    let program=if cfg!(target_os="windows"){"explorer.exe"}else if cfg!(target_os="macos"){"open"}else{"xdg-open"};
    let path=std::path::absolute(folder).map_err(|e|e.to_string())?;
    if !path.is_dir(){return Err(crate::i18n::t("Directory not found").into());}
    std::process::Command::new(program).arg(path).spawn().map_err(|e|e.to_string())?;
    Ok(())
}
