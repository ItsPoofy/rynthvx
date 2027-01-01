mod source;
mod mixer;
mod menu;
pub use menu::show as context_menu;
pub(super) use mixer::captures_wheel;

use super::theme::*;
use crate::{app::App, model::Track};
use eframe::egui::*;

pub(super) fn surface(selected: bool) -> Color32 {
    if selected { PANEL().lerp_to_gamma(TEXT(), 0.095) } else { PANEL() }
}

pub fn show(app: &mut App, ui: &mut Ui, rect: Rect, track: &Track) {
    let response = ui.interact(rect, Id::new(("track", track.id)), Sense::click());
    if response.clicked() {
        app.commit_lyric();
        let modifiers=ui.input(|i|i.modifiers);
        app.editor.select_track_header(track.id,modifiers.command||modifiers.ctrl,modifiers.shift);
    }
    let controls_left = rect.right() - mixer::reserved_width(rect.width());
    let text_inset = 12.;
    let name_rect = Rect::from_min_max(
        rect.min + vec2(text_inset, 4.0),
        pos2(controls_left, rect.top() + 29.0),
    );
    if response.interact_pointer_pos().is_some_and(|p| {
            name_rect.contains(p) || mixer::caption_area(rect).is_some_and(|r|r.contains(p))
        })
        && super::double_click(&response)
    {
        app.rename = Some(super::rename::Rename::track(track.id, &track.name));
    }
    if !response.secondary_clicked() || !response.interact_pointer_pos().is_some_and(|at|mixer::over_knob(rect,at)) {
        Popup::context_menu(&response)
            .style(crate::ui::chrome::menu_style)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| context_menu(app, ui, track));
    }
    let text_rect = Rect::from_min_max(
        rect.min + vec2(text_inset, 0.0),
        pos2(controls_left, rect.bottom()),
    );
    let painter = ui
        .painter()
        .with_clip_rect(ui.clip_rect().intersect(text_rect));
    if !super::rename::track_field(app, ui, name_rect, track.id) {
        elided_label(&painter, rect.min + vec2(text_inset, 19.),
            text_rect.right(), &track.name, TEXT());
    }
    source::show(app, ui, rect, text_rect, track);
    let morphing = app.synthesis.morph_pending(track.id);
    if morphing || app.synthesis.morph_error(track.id).is_some() {
        let at = pos2(text_rect.right() - 3.0, rect.top() + 17.0);
        let (label, color) = if morphing { (crate::i18n::t("ROCOFLEX_MORPHING"), MUTED()) }
        else { (crate::i18n::t("ROCOFLEX_RENDER_ERROR"), Color32::LIGHT_RED) };
        let galley = painter.layout_no_wrap(label.to_owned(), FontId::proportional(10.0), color);
        let badge = Rect::from_min_size(at - vec2(galley.size().x + 4.0, galley.size().y * 0.5), galley.size()).expand2(vec2(4.0, 1.0));
        if badge.left() > text_rect.left() + 52.0 {
            painter.rect_filled(badge, 3, PANEL());
            painter.galley(badge.min + vec2(4.0, 1.0), galley, color);
            if let Some(error) = app.synthesis.morph_error(track.id) {
                ui.interact(badge, response.id.with("morph-error"), Sense::hover()).on_hover_text(crate::i18n::message(error));
            }
        }
    }
    mixer::show(app, ui, rect, track);
}
fn elided_label(painter: &Painter, at: Pos2, right: f32, text: &str, color: Color32) {
    let width = right - at.x;
    if width < 1.0 { return; }
    let mut job = text::LayoutJob::simple_singleline(text.into(), FontId::proportional(12.0), color);
    job.wrap = text::TextWrapping::truncate_at_width(width);
    let galley = painter.layout_job(job);
    painter.galley(pos2(at.x, at.y-galley.size().y*0.5), galley, color);
}
