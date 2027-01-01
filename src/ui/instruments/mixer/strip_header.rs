use crate::{
    synthesis::instruments::microphones::Group,
    ui::{icons::Icon, theme::*},
};
use eframe::egui::*;

pub(super) fn show(
    ui: &mut Ui,
    rect: Rect,
    name: &str,
    group: &mut Group,
    linked_channels: bool,
    scale: f32,
) {
    let font_scale = scale / 0.75;
    let mut header = crate::ui::child(ui, rect, ("microphone-heading", name));
    header.spacing_mut().interact_size = Vec2::ZERO;
    header.spacing_mut().button_padding = Vec2::ZERO;
    let gap = 4. * scale;
    let mut right = rect.right();
    for (value, label, action) in [(&mut group.solo, "S", "Solo"), (&mut group.mute, "M", "Mute")] {
        let button =
            Rect::from_center_size(pos2(right - 11.5 * scale, rect.center().y), vec2(23., 24.) * scale);
        let response = header.interact(button, header.make_persistent_id(action), Sense::click());
        if response.clicked() {
            *value = !*value;
        }
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::Checkbox, header.is_enabled(), *value, crate::i18n::t(action))
        });
        let highlighted = response.hovered() || response.has_focus();
        let rest = if *value {
            ICON_TOOL().lerp_to_gamma(BUTTON(), 0.06)
        } else {
            BUTTON_HOVER().lerp_to_gamma(BUTTON_ACTIVE(), 0.16)
        };
        let fill = if highlighted { rest.lerp_to_gamma(TEXT(), 0.17) } else { rest };
        header.painter().rect(
            button,
            3,
            fill,
            Stroke::new(0.5, fill.lerp_to_gamma(TEXT(), 0.09)),
            StrokeKind::Inside,
        );
        header.painter().text(
            button.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::new(12. * font_scale, FontFamily::Name("Instrument".into())),
            if *value { ROW() } else { ICON_TOOL() },
        );
        right = button.left() - gap;
    }
    if linked_channels {
        let button =
            Rect::from_center_size(pos2(right - 14. * scale, rect.center().y), vec2(28., 24.) * scale);
        let response = header.interact(button, header.make_persistent_id("link"), Sense::click());
        if response.clicked() {
            group.link = !group.link;
        }
        response.widget_info(|| {
            WidgetInfo::selected(
                WidgetType::Checkbox,
                header.is_enabled(),
                group.link,
                crate::i18n::t("Link"),
            )
        });
        if response.hovered() || response.has_focus() {
            header.painter().rect_filled(button, 3, BUTTON_HOVER());
        }
        Icon::Link.paint(
            &header,
            Rect::from_center_size(button.center(), Vec2::splat(22. * scale)),
            if group.link { TEXT() } else { MUTED().lerp_to_gamma(BUTTON(), 0.14) },
        );
        right = button.left() - gap;
    }
    let title = Rect::from_min_max(rect.min, pos2(right, rect.bottom()));
    let mut label = crate::ui::child(&mut header, title, ("microphone-title", name));
    label.with_layout(Layout::left_to_right(Align::Center), |ui| {
        ui.add(
            Label::new(
                RichText::new(super::super::native_label(&format!("Mic_{name}")))
                    .font(FontId::new(13. * font_scale, FontFamily::Name("Instrument".into())))
                    .color(TEXT()),
            )
            .truncate(),
        );
    });
}
