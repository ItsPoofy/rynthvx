mod header;
mod layout;
mod plan;
mod strip;
mod strip_header;
use crate::{
    app::App,
    synthesis::instruments::microphones::Configuration,
    ui::{theme::*, track_color::TrackColors},
};
use eframe::egui::*;

pub fn show(app: &mut App, ui: &mut Ui) {
    if ui.button(crate::i18n::t("Mic Mixer")).clicked() {
        app.instrument_mixer = true;
    }
}
fn finish_drag(app: &mut App, ctx: &Context, id: Id) {
    if ctx.data_mut(|d| d.remove_temp::<u64>(id)).is_some() {
        app.editor.finish();
    }
}
pub fn dialog(app: &mut App, ctx: &Context) {
    let editing = Id::new("microphone-mixer-edit");
    let owner = ctx.data(|d| d.get_temp::<u64>(editing));
    if !app.instrument_mixer || app.settings || owner.is_some_and(|track| track != app.editor.track)
    {
        finish_drag(app, ctx, editing);
    }
    if !app.instrument_mixer || app.settings {
        return;
    }
    let Some(entry) = super::current(app).cloned() else {
        finish_drag(app, ctx, editing);
        app.instrument_mixer = false;
        return;
    };
    let mut config = match Configuration::read(
        app.editor.current_track().mixer.get("micParams"),
        &entry.microphones,
        entry.room.as_deref(),
    ) {
        Ok(v) => v,
        Err(e) => {
            app.error = Some(e);
            finish_drag(app, ctx, editing);
            app.instrument_mixer = false;
            return;
        }
    };
    let pack = app
        .synthesis
        .library
        .settings
        .instruments
        .room_pack()
        .map(|p| crate::synthesis::instruments::rooms::load(&p))
        .transpose();
    let before = config.clone();
    let mut actions = header::Actions {
        close: false,
        applied: false,
        navigate: None,
    };
    let viewport = ctx.content_rect().shrink(16.);
    let fit = (viewport.width() / 1059.)
        .min(viewport.height() / 502.)
        .clamp(0.1, 1.);
    let scale = 0.75 * fit;
    let size = vec2(1059., 502.) * fit;
    let color = TrackColors::new(app.editor.current_track()).accent;
    let owned = ctx.data(|d| d.get_temp::<u64>(editing)) == Some(app.editor.track);
    Window::new(crate::i18n::t("Mic Mixer"))
        .id(Id::new("instrument-mic-mixer"))
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .constrain_to(viewport)
        .default_pos(viewport.center() - size * 0.5)
        .fixed_size(size)
        .frame(Frame::new().fill(PANEL()).corner_radius(10).inner_margin(0))
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.spacing_mut().item_spacing = vec2(3., 3.) * fit;
            let header_rect = Rect::from_min_size(rect.min, vec2(size.x, 44. * fit));
            actions = header::show(app, ui, header_rect, color, fit);
            ui.painter().hline(
                rect.x_range(),
                header_rect.bottom(),
                Stroke::new(1., EDGE()),
            );
            let body = Rect::from_min_max(
                rect.min + vec2(9., 54.) * fit,
                rect.max - vec2(9., 10.) * fit,
            );
            let mut content = crate::ui::child(ui, body, "microphone-body");
            content.add_enabled_ui(
                !actions.applied && (!app.editor.is_editing() || owned),
                |ui| {
                    let plan_rect = Rect::from_min_size(body.min, vec2(381. * fit, body.height()));
                    plan::show(
                        ui,
                        &entry,
                        &mut config,
                        pack.as_ref().ok().and_then(Option::as_deref),
                        plan_rect,
                        color,
                        scale,
                    );
                    if let Err(error) = &pack {
                        let warning = Rect::from_min_max(
                            plan_rect.right_top() - vec2(175.0 * fit, 0.0),
                            plan_rect.right_top() + vec2(0.0, 30.0 * fit),
                        );
                        let label = format!("⚠ {}", crate::i18n::t("Room Pack"));
                        if ui
                            .put(
                                warning,
                                Button::new(
                                    RichText::new(label).color(Color32::from_rgb(240, 192, 132)),
                                )
                                .truncate(),
                            )
                            .on_hover_text(error.as_str())
                            .clicked()
                        {
                            crate::ui::settings::open_resource_tab(app, ctx, true);
                        }
                    }
                    let mut x = plan_rect.right() + 3. * fit;
                    for group in ["Close", "Decca", "Wide", "Ambi"] {
                        let width = strip::width(group, &entry.microphones) * fit;
                        if width > 0. {
                            let strip_rect = Rect::from_min_size(
                                pos2(x, body.top()),
                                vec2(width, body.height()),
                            );
                            strip::show(
                                ui,
                                strip_rect,
                                group,
                                &entry.microphones,
                                &mut config,
                                scale,
                                color,
                            );
                            x += width + 3. * fit;
                        }
                    }
                },
            );
        });
    if config != before && !actions.applied && (!app.editor.is_editing() || owned) {
        if !owned {
            app.commit_lyric();
            app.editor.begin(crate::i18n::t("Mic Mixer"));
            ctx.data_mut(|d| d.insert_temp(editing, app.editor.track));
        }
        let track = app
            .editor
            .project
            .tracks
            .iter_mut()
            .find(|t| t.id == app.editor.track)
            .unwrap();
        let mut value = serde_json::to_value(config).expect("finite microphone settings");
        if let Some(saved) = track.mixer.get("micParams") {
            crate::ui::presets::retain_extra(&mut value, saved);
        }
        track.mixer.insert("micParams".into(), value);
    }
    if actions.navigate.is_some() || !ctx.input(|i| i.pointer.any_down()) {
        finish_drag(app, ctx, editing);
    }
    if let Some(track) = actions.navigate {
        app.commit_lyric();
        app.editor.select_track(track);
    }
    if actions.close
        || (!Popup::is_any_open(ctx)
            && !app.control_presets.is_naming()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
    {
        finish_drag(app, ctx, editing);
        app.instrument_mixer = false;
    }
}
