use super::{
    Manager, Scope,
    catalog::{self, Kind},
};
use crate::{
    app::App,
    i18n::t,
    synthesis::voice::VoiceRevision,
    ui::{prompt, theme::*},
};
use eframe::egui::*;

pub(super) struct Failure {
    kind: Kind,
    name: String,
    revision: VoiceRevision,
}

pub(crate) fn check_startup(app: &mut App, ctx: &Context) {
    if app.resources.checked {
        return;
    }
    app.synthesis.instruments.ensure_scan(ctx);
    if app.synthesis.library.is_scanning() || !app.synthesis.instruments.scan_finished() {
        return;
    }
    if app.dialog_open()
        || app.recording.active()
        || app.gesture.is_some()
        || app.group_gesture.is_some()
        || app.audio_drag.is_some()
        || ctx.text_edit_focused()
        || app.editor.is_editing()
        || app.lyric.is_some()
        || Popup::is_any_open(ctx)
        || ctx.input(|i| i.pointer.any_down())
    {
        return;
    }
    app.resources.checked = true;
    let index = catalog::Index::build(app, catalog::Generation::current(app));
    let mut problems: Vec<_> = index
        .items(app, Scope::Invalid)
        .map(|(_, entry)| Failure {
            kind: entry.id().0,
            name: entry.name().to_owned(),
            revision: entry.revision(),
        })
        .collect();
    problems.sort_by(|a, b| {
        (a.kind, &a.name).cmp(&(b.kind, &b.name)).then_with(|| b.revision.cmp(&a.revision))
    });
    app.resources.notice = problems;
}

pub(super) fn notice(manager: &mut Manager, ctx: &Context) {
    let mut manage = false;
    let mut dismiss = false;
    let width = (ctx.content_rect().width() - 36.).clamp(222., 458.);
    let response = Modal::new(Id::new("invalid-resources"))
        .frame(
            Frame::NONE
                .fill(Color32::from_rgb(57, 57, 62))
                .stroke(Stroke::new(0.5, BORDER()))
                .corner_radius(4),
        )
        .show(ctx, |ui| {
            let stripe = if width < 350. { 0 } else { 40 };
            let margin = if width < 350. { 12 } else { 24 };
            let body = Frame::NONE
                .inner_margin(Margin { left: stripe + margin, right: margin, top: 22, bottom: 20 })
                .show(ui, |ui| {
                    ui.set_width(width - (stripe + margin * 2) as f32);
                    ui.spacing_mut().item_spacing.y = 13.;
                    ui.add(
                        Label::new(
                            RichText::new(t("Some models could not be loaded"))
                                .font(section_title_font())
                                .size(16.),
                        )
                        .wrap(),
                    );
                    ScrollArea::vertical()
                        .max_height((ctx.content_rect().height() - 190.).clamp(40., 280.))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.;
                            for f in &manager.notice {
                                let name = format!("{}  ·  v{}", f.name, f.revision);
                                ui.horizontal_wrapped(|ui| {
                                    let (r, _) = ui.allocate_exact_size(Vec2::splat(17.), Sense::hover());
                                    let icon = match f.kind {
                                        Kind::Voice => crate::ui::icons::Icon::Microphone,
                                        Kind::Instrument => crate::ui::icons::Icon::Instrument,
                                    };
                                    icon.paint(ui, r, MUTED());
                                    ui.add(Label::new(name).wrap());
                                });
                            }
                        });
                    ui.add_space(1.);
                    let ink = accent(ui);
                    let button =
                        Button::new(RichText::new(t("Manage Resources")).color(Color32::from_gray(26)))
                            .corner_radius(4);
                    let button_width = (ui
                        .painter()
                        .layout_no_wrap(t("Manage Resources").into(), FontId::proportional(14.), TEXT())
                        .size()
                        .x
                        + 24.)
                        .clamp(110., ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center).with_main_wrap(true), |ui| {
                            manage = prompt::action_button(ui, button, vec2(button_width, 32.), true, ink)
                                .clicked();
                            dismiss = ui
                                .add_sized(vec2(90., 32.), Button::new(t("Dismiss")).corner_radius(4))
                                .clicked();
                        });
                    });
                });
            if stripe > 0 {
                let mut r = body.response.rect;
                r.set_width(stripe as f32);
                ui.painter().rect_filled(
                    r,
                    CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 },
                    Color32::from_rgb(115, 66, 49),
                );
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "!",
                    FontId::proportional(29.),
                    Color32::from_rgb(255, 91, 38),
                );
            }
        });
    if manage {
        manager.open(Scope::Invalid);
    } else if dismiss
        || (response.is_top_modal
            && !response.any_popup_open
            && ctx.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::Escape) || i.consume_key(Modifiers::NONE, Key::Enter)
            }))
    {
        manager.close();
    }
}
