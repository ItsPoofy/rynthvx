use crate::app::App;
use eframe::egui::Context;

pub fn shortcuts(app: &mut App, ctx: &Context) {
    if ctx.text_edit_focused() || app.lyric.is_some() || app.rocoflex.text_edit_focused(ctx) {
        return;
    }
    if crate::ui::instruments::articulation::shortcuts(app, ctx) {
        return;
    }
    crate::ui::chrome::dispatch(app, ctx, true);
}
