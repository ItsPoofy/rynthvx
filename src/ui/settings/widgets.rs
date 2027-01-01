use crate::ui::{icons::Icon, theme::*};
use eframe::egui::*;

pub(super) fn surface() -> Color32 {
    palette::tokens().surface.lerp_to_gamma(BUTTON_HOVER(), 0.18)
}

pub(super) fn field_color() -> Color32 {
    BUTTON_HOVER()
}

pub(super) fn row(ui: &mut Ui, label: &str, content: impl FnOnce(&mut Ui)) {
    field_row(ui, label, 28., content);
}

pub(super) fn field_row(ui: &mut Ui, label: &str, field_height: f32, content: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    let stacked = width < 345.;
    let controls = if stacked { width } else { (width * 0.47).clamp(148., 250.) };
    let available = if stacked { width } else { width - controls - 12. };
    let text = ui.painter().layout(label.to_owned(), FontId::proportional(12.), TEXT(), available);
    let heading = if stacked { text.size().y + 4. } else { 0. };
    let height = if stacked { heading + field_height } else { (text.size().y + 8.).max(field_height + 8.) };
    let (row, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, ui.is_enabled(), label));
    let y = if stacked { row.top() } else { row.center().y - text.size().y * 0.5 };
    ui.painter().galley(pos2(row.left(), y), text, TEXT());
    let area = Rect::from_center_size(
        pos2(row.right() - controls * 0.5, row.center().y + heading * 0.5), vec2(controls, field_height),
    );
    let mut field = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::right_to_left(Align::Center)));
    field.spacing_mut().interact_size.y = 28.;
    content(&mut field);
}

pub(crate) fn toggle(ui: &mut Ui, label: &str, value: &mut bool) {
    let width = ui.available_width();
    let text =
        ui.painter().layout(label.into(), FontId::proportional(12.0), TEXT(), (width - 40.0).max(1.0));
    let height = (text.size().y + 8.0).max(40.0);
    checkbox(ui, label, value, width, height, text);
}

pub(super) fn checkbox(ui: &mut Ui, label: &str, value: &mut bool, width: f32, height: f32, text: std::sync::Arc<Galley>) {
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *value, label));
    let square = Rect::from_center_size(rect.right_center() - vec2(14.0, 0.0), Vec2::splat(28.0));
    let fill = if response.is_pointer_button_down_on() {
        BUTTON_ACTIVE()
    } else if response.hovered() || response.has_focus() {
        field_color().lerp_to_gamma(TEXT(), 0.12)
    } else {
        field_color()
    };
    ui.painter().galley(pos2(rect.left(), rect.center().y - text.size().y * 0.5), text, TEXT());
    ui.painter().rect(square, 4, fill, Stroke::new(0.5, palette::tokens().divider), StrokeKind::Inside);
    if *value {
        Icon::CheckMark.paint(ui, Rect::from_center_size(square.center(), Vec2::splat(16.0)), TEXT());
    }
    if response.has_focus() {
        ui.painter().rect_stroke(square, 4, Stroke::new(1.0, TEXT()), StrokeKind::Inside);
    }
}

pub(super) fn section(ui: &mut Ui, title: &str) {
    ui.add_space(7.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(section_title_font()));
        ui.add_space(5.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(0.5, palette::tokens().divider));
    });
    ui.add_space(3.0);
}
