use crate::{
    i18n::t,
    model::{Extra, Track},
    ui::{panels::controls::pair, theme::*, track_color::TrackColors},
};
use eframe::egui::*;

pub(super) fn show(
    ui: &mut Ui,
    tracks: &[Track],
    config: &mut Extra,
    instrument: bool,
) -> Vec<(usize, bool)> {
    let initial = config.get("exportMixDown").and_then(serde_json::Value::as_bool).unwrap_or(true);
    let mut master = initial;
    let mut change = None;
    let mut all = None;
    let fill = if instrument { Color32::TRANSPARENT } else { BACKGROUND() };
    ui.spacing_mut().item_spacing.y = 10.;
    Frame::new().fill(fill).inner_margin(if instrument { 0 } else { 4 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = if instrument { 6. } else { 2. };
        if !instrument {
            ui.set_min_height(184.);
        }
        let mut entries = ScrollArea::vertical().id_salt("render-targets").max_height(if instrument {
            202.
        } else {
            184.
        });
        if !instrument {
            entries = entries.auto_shrink([false, false]);
        }
        entries.show_rows(ui, 32., tracks.len() + 1, |ui, rows| {
            for n in rows {
                if n == 0 {
                    if row(ui, t("Master"), TEXT(), master, instrument) {
                        master = !master;
                    }
                } else {
                    let track = &tracks[n - 1];
                    let enabled = selected(track);
                    if row(ui, &track.name, TrackColors::new(track).accent, enabled, instrument) {
                        change = Some((n - 1, !enabled));
                    }
                }
            }
        });
    });
    let height = if instrument { 32. } else { 28. };
    pair(ui, |ui, width| {
        for (enabled, label) in [(true, "全选"), (false, "取消全选")] {
            if ui.add_sized(vec2(width, height), Button::new(t(label)).corner_radius(4)).clicked() {
                master = enabled;
                all = Some(enabled);
            }
        }
    });
    if initial != master {
        config.insert("exportMixDown".into(), master.into());
    }
    if let Some(enabled) = all {
        tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| selected(t) != enabled)
            .map(|(i, _)| (i, enabled))
            .collect()
    } else {
        change.into_iter().collect()
    }
}

fn selected(track: &Track) -> bool {
    track.extra.get("renderEnabled").and_then(serde_json::Value::as_bool).unwrap_or(false)
}

fn row(ui: &mut Ui, name: &str, color: Color32, enabled: bool, instrument: bool) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, enabled, name));
    let hover = response.hovered() || response.has_focus();
    let base = if instrument { BUTTON() } else { CANVAS() };
    let ink = if enabled || hover { TEXT() } else { MUTED() };
    let marker = if enabled { color } else { color.lerp_to_gamma(base, 0.42) };
    ui.painter().rect_filled(r, 3, if hover { BUTTON_HOVER() } else { base });
    ui.painter().rect_filled(
        Rect::from_min_size(r.min, vec2(if instrument { 8. } else { 4. }, r.height())),
        CornerRadius { nw: 3, sw: 3, ne: 0, se: 0 },
        marker,
    );
    super::form::mark(ui, r.left_center() + vec2(19., 0.), enabled, false, ink);
    let bounds = Rect::from_min_max(r.min + vec2(32., 0.), r.max - vec2(5., 0.));
    let mut text = crate::ui::child(ui, bounds, response.id.with("label"));
    text.horizontal_centered(|ui| {
        ui.add(
            Label::new(RichText::new(name).color(ink)).selectable(false).sense(Sense::hover()).truncate(),
        );
    });
    response.clicked()
}
