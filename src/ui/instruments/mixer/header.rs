use crate::{
    app::App,
    ui::icons::{Icon, IconButton},
};
use eframe::egui::*;

pub(super) struct Actions {
    pub close: bool,
    pub applied: bool,
    pub navigate: Option<u64>,
}

pub(super) fn show(app: &mut App, ui: &mut Ui, rect: Rect, color: Color32, fit: f32) -> Actions {
    let mut actions = Actions { close: false, applied: false, navigate: None };
    let mut header = crate::ui::child(ui, rect, "microphone-header");
    let center = rect.center().y;
    let button = |x: f32, w: f32, h: f32| Rect::from_center_size(pos2(x, center), vec2(w, h) * fit);
    let tracks: Vec<_> =
        app.editor.project.tracks.iter().filter(|t| t.is_instrument()).map(|t| t.id).collect();
    let index = tracks.iter().position(|id| *id == app.editor.track);
    for (i, (icon, label)) in
        [(Icon::ChevronLeft, "Previous Track"), (Icon::ChevronRight, "Next Track")].into_iter().enumerate()
    {
        let neighbor = index
            .and_then(|n| if i == 0 { n.checked_sub(1) } else { n.checked_add(1) })
            .and_then(|n| tracks.get(n).copied());
        let r = button(rect.left() + (24. + 22. * i as f32) * fit, 22., 28.);
        let mut cell = crate::ui::child(&mut header, r, ("mic-track", i));
        if cell
            .add_enabled(
                neighbor.is_some(),
                IconButton::new(icon, crate::i18n::t(label)).size(r.size()).icon_size(12. * fit),
            )
            .clicked()
        {
            actions.navigate = neighbor;
        }
    }
    let close = button(rect.right() - 24. * fit, 26., 30.);
    let selector_w = (176. * fit).min((rect.width() * 0.30).max(1.));
    let bank_w = 68. * fit + selector_w;
    let bank_left = (rect.center().x - bank_w * 0.5)
        .max(rect.left() + 63. * fit)
        .min((close.left() - bank_w - 4. * fit).max(rect.left()));
    let title = Rect::from_min_max(
        pos2(rect.left() + 66. * fit, rect.top()),
        pos2(bank_left - 6. * fit, rect.bottom()),
    );
    if title.is_positive() {
        let mut cell = crate::ui::child(&mut header, title, "mic-track-name");
        cell.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(
                Label::new(
                    RichText::new(&app.editor.current_track().name)
                        .color(color)
                        .font(FontId::new(13. * fit, FontFamily::Name("Instrument".into()))),
                )
                .truncate(),
            );
        });
    }
    let selector =
        Rect::from_min_size(pos2(bank_left + 68. * fit, center - 16. * fit), vec2(selector_w, 32. * fit));
    let mut picker = crate::ui::child(&mut header, selector, "mic-preset-select");
    let (applied, edges) =
        crate::ui::presets::show_with_navigation(app, &mut picker, crate::ui::presets::Kind::Microphones);
    actions.applied = applied;
    for (i, (icon, label, direction)) in
        [(Icon::ChevronLeft, "Previous Preset", -1), (Icon::ChevronRight, "Next Preset", 1)]
            .into_iter()
            .enumerate()
    {
        let r = button(bank_left + (16. + 34. * i as f32) * fit, 32., 32.);
        let mut cell = crate::ui::child(&mut header, r, ("mic-preset", i));
        let fill = crate::ui::theme::BORDER();
        cell.painter().rect_filled(r, 3, fill);
        if cell
            .add_enabled(
                edges[i],
                IconButton::new(icon, crate::i18n::t(label))
                    .size(r.size())
                    .icon_size(13. * fit)
                    .framed()
                    .background(fill),
            )
            .clicked()
        {
            actions.applied |=
                crate::ui::presets::cycle(app, crate::ui::presets::Kind::Microphones, direction);
        }
    }
    let mut cell = crate::ui::child(&mut header, close, "mic-close");
    actions.close = cell
        .add(IconButton::new(Icon::Close, crate::i18n::t("Close")).size(close.size()).icon_size(13. * fit))
        .clicked();
    actions
}
