use crate::{
    app::App,
    model::Track,
    ui::{icons::Icon, theme::*},
};
use eframe::egui::*;

pub(super) fn show(app: &mut App, ui: &mut Ui, rect: Rect, text_rect: Rect, track: &Track) {
    let missing = !track.is_instrumental()
        && !track.is_instrument()
        && app.synthesis.voice_not_installed(track, &track.main_ref);
    let (icon, name, key, hint) = if track.is_instrumental() {
        let name = track.audio_clip().map_or(crate::i18n::t("导入伴奏…"), |clip| clip.name());
        (Icon::Waveform, name, "track-audio-file", "导入 / 替换伴奏音频")
    } else if track.is_instrument() {
        let name = app
            .synthesis
            .instruments
            .for_track(track)
            .map(|entry| entry.localized_name())
            .unwrap_or_else(|| crate::i18n::t("Select Instrument"));
        (Icon::Instrument, name, "track-instrument", "Select Instrument")
    } else {
        let name = track
            .main_ref
            .database
            .get("name")
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(crate::i18n::t("未指定歌声"));
        let icon = if missing { Icon::Warning } else { Icon::TrackVoice };
        (icon, name, "track_voice", if missing { "未安装" } else { "选择歌声" })
    };
    let at = rect.min + vec2(29., 39.);
    let width = (text_rect.right() - at.x - 2.).max(1.);
    let mut job =
        text::LayoutJob::simple_singleline(name.into(), FontId::proportional(12.), Color32::PLACEHOLDER);
    job.wrap = text::TextWrapping::truncate_at_width(width);
    let text = ui.painter().layout_job(job);
    let area = Rect::from_center_size(pos2(at.x + text.size().x * 0.5, at.y), text.size())
        .expand2(vec2(2., 2.))
        .intersect(text_rect);
    let response =
        ui.interact(area, Id::new((key, track.id)), Sense::click()).on_hover_cursor(CursorIcon::Default);
    let ink = if response.hovered() || response.has_focus() { TEXT() } else { MUTED() };
    icon.paint(ui, Rect::from_center_size(rect.min + vec2(18., 39.), Vec2::splat(12.)), MUTED());
    let clipped = text.elided;
    ui.painter().with_clip_rect(text_rect.intersect(ui.clip_rect())).galley(
        at - vec2(0., text.size().y * 0.5),
        text,
        ink,
    );
    let response = response.on_hover_text(if clipped { name } else { crate::i18n::t(hint) });
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), name));
    if response.clicked() {
        app.commit_lyric();
        app.editor.select_track(track.id);
        if track.is_instrumental() {
            app.import_audio(Some(track.id), ui.ctx());
        }
    }
    if track.is_instrument() {
        crate::ui::instruments::popup(app, &response);
    } else if !track.is_instrumental() {
        crate::ui::voice_library::popup(app, &response);
    }
}
