use crate::{app::App, model::Track, ui};
use eframe::egui::*;

pub fn show(app: &mut App, ui: &mut Ui, track: &Track) {
    if !app.editor.selected_tracks.contains(&track.id) {
        app.editor.select_track_header(track.id, false, false);
    }
    app.editor.track_focus = true;
    let space = ui.ctx().content_rect().size() - vec2(22., 24.);
    let width = space.x.clamp(182., 364.);
    ui.set_width(width);
    ui.set_max_height(space.y.max(90.));
    ScrollArea::vertical()
        .id_salt(("track-menu", track.id))
        .max_height(space.y.max(90.))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_width(width);
            controls(app, ui, track);
        });
}

fn controls(app: &mut App, ui: &mut Ui, track: &Track) {
    for (label, unlinked) in [("Duplicate Track", false), ("Duplicate Track (Unlinked)", true)] {
        if ui.button(crate::i18n::t(label)).clicked() {
            app.commit_lyric();
            app.editor.duplicate_tracks(unlinked);
            ui.close();
        }
    }
    if ui.add_enabled(app.editor.can_delete_tracks(), Button::new(crate::i18n::t("删除音轨"))).clicked() {
        app.commit_lyric();
        app.editor.delete_tracks();
        ui.close();
    }
    ui::chrome::separator(ui);
    if ui.button(crate::i18n::t("重命名音轨…")).clicked() {
        app.rename = Some(ui::rename::Rename::track(track.id, &track.name));
        ui.close();
    }
    ui::instrumental::create_menu(app, ui);
    ui::rocoflex::track_menu(app, ui, track);
    let Some(index) = app.editor.project.tracks.iter().position(|t| t.id == track.id) else {
        return;
    };
    for (enabled, direction, label) in
        [(index > 0, -1, "上移音轨"), (index + 1 < app.editor.project.tracks.len(), 1, "下移音轨")]
    {
        if ui.add_enabled(enabled, Button::new(crate::i18n::t(label))).clicked() {
            app.editor.reorder_track(track.id, direction);
            ui.close();
        }
    }
    ui::chrome::separator(ui);
    if let Some((color, close)) = ui::track_color::picker(ui, track.disp_color) {
        app.commit_lyric();
        app.editor.set_track_color(track.id, color);
        if close {
            ui.close();
        }
    }
}
