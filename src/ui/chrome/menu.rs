use crate::{
    app::App,
    i18n::t,
    ui::{icons::Icon, shortcuts::Command, theme::*},
};
use eframe::egui::*;

pub fn style(style: &mut Style) {
    eframe::egui::containers::menu::menu_style(style);
    style.spacing.interact_size.y = 26.;
    style.spacing.button_padding = vec2(12., 2.);
    style.spacing.item_spacing = vec2(4., 0.);
    style.spacing.menu_margin = Margin::symmetric(1, 2);
    style.visuals.override_text_color = Some(palette::tokens().menu_text);
    style.visuals.window_fill = palette::tokens().menu;
    style.visuals.window_stroke = Stroke::new(0.5, BORDER());
    style.visuals.window_corner_radius = CornerRadius::same(3);
    style.visuals.menu_corner_radius = CornerRadius::same(3);
    style.visuals.popup_shadow =
        Shadow { offset: [0, 1], blur: 4, spread: 0, color: Color32::from_black_alpha(42) };
}

pub(super) fn root(ui: &mut Ui, title: &str, width: f32, content: impl FnOnce(&mut Ui)) {
    ui.menu_button(title, |ui| {
        let limit = ui.ctx().content_rect().size() - vec2(16., 42.);
        ui.set_width(width.min(limit.x).max(180.));
        let viewport = limit.y.max(80.);
        ui.set_max_height(viewport);
        ScrollArea::vertical()
            .id_salt(("menu", title))
            .max_height(viewport)
            .min_scrolled_height(viewport)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                content(ui)
            });
    });
}

pub(super) fn heading(ui: &mut Ui, title: &str, first: bool) {
    if !first {
        separator(ui);
    }
    let instrument = palette::tokens().instrument;
    let height = if instrument { 33. } else { 40. };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().text(
        rect.min + vec2(11., 16.),
        Align2::LEFT_CENTER,
        t(title),
        if instrument { section_title_font() } else { FontId::proportional(12.) },
        TEXT(),
    );
}

pub(crate) fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.), Sense::hover());
    let colors = palette::tokens();
    let range = if colors.instrument { rect.x_range() } else { rect.shrink2(vec2(4., 0.)).x_range() };
    ui.painter().hline(range, rect.center().y, Stroke::new(1., colors.menu_rule));
}

pub(crate) fn commands(app: &mut App, ui: &mut Ui, actions: &[Command]) {
    for &action in actions {
        if !action.visible(app.editor.current_track().is_instrument()) {
            continue;
        }
        if item(app, ui, action, action.enabled(app)) {
            ui.close();
            action.perform(app, ui.ctx());
        }
    }
}

fn item_content(app: &App, ui: &Ui, action: Command) -> (&'static str, std::sync::Arc<Galley>, std::sync::Arc<Galley>) {
    let ix = app.editor.current_track().is_instrument();
    let text = if action == Command::MuteNotes && app.editor.group_focus {
        t("Mute Group")
    } else if action == Command::Duplicate
        && !app.editor.group_focus
        && !super::super::lanes::parameter_active(app)
        && !app.piano_tool.is_pitch()
    {
        t("Duplicate Selected Notes")
    } else {
        action.label(ix)
    };
    let hotkey = action.shortcut(&app.preferences, ix);
    let hotkey = hotkey
        .replace("Delete, Backspace", "Delete")
        .replace("Ctrl+", "ctrl + ")
        .replace("Shift+", "shift + ")
        .replace("Alt+", "alt + ")
        .replace("Escape", "escape")
        .replace("Delete", "delete")
        .replace("Space", "space")
        .replace("Tab", "tab");
    let face = if ix { FontFamily::Name("Instrument".into()) } else { FontFamily::Proportional };
    let keys =
        ui.painter().layout_no_wrap(hotkey, FontId::new(9.5, FontFamily::Name("Shortcut".into())), TEXT());
    let title = ui.painter().layout_no_wrap(text.to_owned(), FontId::new(12., face), TEXT());
    (text, title, keys)
}

fn item_width(title: &Galley, keys: &Galley, ix: bool) -> f32 {
    let gap = if keys.text().is_empty() {0.} else {10.};
    23. + title.size().x.ceil() + gap + keys.size().x.ceil() + if ix {12.} else {8.}
}

pub(crate) fn fit_action(app: &App, ui: &mut Ui, action: Command, buttons: &[&str]) {
    let (_, title, keys) = item_content(app, ui, action);
    let width = item_width(&title, &keys, app.editor.current_track().is_instrument());
    let font = TextStyle::Button.resolve(ui.style());
    let padding = 2. * ui.spacing().button_padding.x;
    let width = buttons.iter().map(|key|
        ui.painter().layout_no_wrap(t(key).into(), font.clone(), TEXT()).size().x.ceil() + padding
    ).fold(width, f32::max);
    ui.set_width(width.min((ui.ctx().content_rect().width()-22.).max(1.)));
}

pub(crate) fn item(app: &App, ui: &mut Ui, action: Command, enabled: bool) -> bool {
    let ix = app.editor.current_track().is_instrument();
    let (text, title, keys) = item_content(app, ui, action);
    let check = action.checked(app);
    let width = item_width(&title, &keys, ix).max(ui.available_width())
        .min((ui.ctx().content_rect().width() - 22.).max(140.));
    let (r, response) =
        ui.allocate_exact_size(vec2(width, 26.), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| match check {
        Some(value) => WidgetInfo::selected(WidgetType::Checkbox, enabled, value, text),
        None => WidgetInfo::labeled(WidgetType::Button, enabled, text),
    });
    let hover = enabled && (response.hovered() || response.has_focus());
    let colors = palette::tokens();
    let ink = if !enabled {
        colors.menu_text.lerp_to_gamma(colors.menu, 0.5)
    } else if hover {
        Color32::WHITE
    } else {
        colors.menu_text
    };
    if hover {
        ui.painter().rect_filled(r, 2, BUTTON_ACTIVE());
    }
    if check == Some(true) {
        Icon::MenuCheck.paint(
            ui,
            Rect::from_center_size(r.left_center() + vec2(13., 0.), Vec2::splat(14.)),
            ink,
        );
    }
    let p = r.left_center() + vec2(23., 0.);
    let right = r.right() - (if ix { 12. } else { 8. }) - keys.size().x;
    let title_rect = Rect::from_min_max(pos2(p.x, r.top()), pos2((right - if keys.text().is_empty() { 0. } else { 8. }).max(p.x), r.bottom()));
    let clipped = title.size().x > title_rect.width();
    ui.painter().with_clip_rect(title_rect.intersect(ui.clip_rect())).galley_with_override_text_color(
        p - vec2(0., title.size().y * 0.5),
        title,
        ink,
    );
    if !keys.text().is_empty() {
        ui.painter().galley_with_override_text_color(
            pos2(right, r.center().y - keys.size().y / 2.),
            keys,
            ink,
        );
    }
    let clicked = response.clicked();
    if clipped {
        response.on_hover_text(text);
    } else if action == Command::Undo && enabled {
        response.on_hover_text(crate::i18n::message(app.editor.undo_label()));
    }
    clicked
}
