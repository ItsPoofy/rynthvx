mod header;
mod plan;
mod strip;
mod strip_header;
use crate::{
    app::App,
    synthesis::instruments::microphones::Configuration,
    ui::{theme::*, track_color::TrackColors},
};
use eframe::egui::*;
use std::{path::PathBuf, sync::Arc};

const PLAN_WIDTH: f32 = 384.0;

#[derive(Clone)]
struct RoomList {
    setting: Option<PathBuf>,
    frame: u64,
    names: Result<Arc<[String]>, String>,
}

fn rooms(app: &App, ctx: &Context) -> Result<Arc<[String]>, String> {
    let settings = &app.synthesis.library.settings.instruments;
    let frame = ctx.cumulative_frame_nr();
    let id = Id::new("mic-room-list");
    if let Some(result) = ctx.data_mut(|d| {
        let mut item = d.get_temp::<RoomList>(id)?;
        if item.setting != settings.room_pack || item.frame.saturating_add(1) < frame {
            return None;
        }
        item.frame = frame;
        let names = item.names.clone();
        d.insert_temp(id, item);
        Some(names)
    }) {
        return result;
    }
    let names =
        settings.room_pack().map(|p| crate::synthesis::instruments::rooms::load(&p)).transpose().map(
            |pack| match pack {
                Some(pack) => pack.rooms.iter().map(|r| r.name.clone()).collect::<Arc<[_]>>(),
                None => Arc::from([]),
            },
        );
    ctx.data_mut(|d| {
        d.insert_temp(id, RoomList { setting: settings.room_pack.clone(), frame, names: names.clone() })
    });
    names
}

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
    if !app.instrument_mixer || app.settings {
        if app.editor.is_editing() {
            finish_drag(app, ctx, editing);
        }
        return;
    }
    let Some(entry) = super::current(app) else {
        app.instrument_mixer = false;
        finish_drag(app, ctx, editing);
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
            app.instrument_mixer = false;
            finish_drag(app, ctx, editing);
            return;
        }
    };
    let groups = strip::groups(&entry.microphones);
    let width = 18.0 + PLAN_WIDTH + groups.iter().map(|(_, w)| w + 4.0).sum::<f32>();
    let names = rooms(app, ctx);
    let before = config.clone();
    let mut actions = header::Actions { close: false, applied: false, navigate: None };
    let viewport = ctx.content_rect().shrink(8.);
    let fit = (viewport.width() / width).min(viewport.height() / 506.).clamp(0.75, 1.);
    let size = (vec2(width, 506.) * fit).min(viewport.size()).max(Vec2::splat(1.0));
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
        .frame(Frame::new().fill(BUTTON()).corner_radius(10).inner_margin(0))
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.spacing_mut().item_spacing = vec2(3., 3.) * fit;
            let header_rect = Rect::from_min_size(rect.min, vec2(size.x, 45. * fit));
            actions = header::show(app, ui, header_rect, color, fit);
            ui.painter().hline(rect.x_range(), header_rect.bottom(), Stroke::new(0.8, ROW()));
            let body = Rect::from_min_max(rect.min + vec2(9., 55.) * fit, rect.max - vec2(9., 9.) * fit);
            if !body.is_positive() {
                return;
            }
            let mut content = crate::ui::child(ui, body, "microphone-body");
            let Some(entry) = super::current(app) else {
                return;
            };
            content.add_enabled_ui(!actions.applied && (!app.editor.is_editing() || owned), |ui| {
                ScrollArea::both().id_salt("microphone-scroll").auto_shrink([false, false]).show(
                    ui,
                    |ui| {
                        let (layout, _) =
                            ui.allocate_exact_size(vec2(width - 18., 442.) * fit, Sense::hover());
                        let plan_rect =
                            Rect::from_min_size(layout.min, vec2(PLAN_WIDTH * fit, layout.height()));
                        plan::show(
                            ui,
                            entry,
                            &mut config,
                            names.as_deref().map_err(String::as_str),
                            plan_rect,
                            color,
                            fit,
                        );
                        let mut x = plan_rect.right() + 4. * fit;
                        for (group, width) in &groups {
                            let width = width * fit;
                            let strip_rect =
                                Rect::from_min_size(pos2(x, layout.top()), vec2(width, layout.height()));
                            strip::show(ui, strip_rect, group, &entry.microphones, &mut config, fit, color);
                            x += width + 4. * fit;
                        }
                    },
                );
            });
        });
    if config != before && !actions.applied && (!app.editor.is_editing() || owned) {
        if !owned {
            app.commit_lyric();
            app.editor.begin(crate::i18n::t("Mic Mixer"));
            ctx.data_mut(|d| d.insert_temp(editing, app.editor.track));
        }
        let track = app.editor.project.tracks.iter_mut().find(|t| t.id == app.editor.track).unwrap();
        let mut value = serde_json::to_value(config).expect("finite microphone settings");
        if let Some(saved) = track.mixer.get("micParams") {
            crate::ui::presets::retain_extra(&mut value, saved);
        }
        track.mixer.insert("micParams".into(), value);
    }
    if !ctx.input(|i| i.pointer.any_down()) {
        finish_drag(app, ctx, editing);
    }
    if let Some(track) = actions.navigate {
        app.commit_lyric();
        app.editor.select_track(track);
    }
    if actions.close {
        app.instrument_mixer = false;
    }
}
