use super::{RetakeSelection, label};
use crate::ui::{icons::Icon, theme::*};
use eframe::egui::*;

fn tone(color: Color32, offset: [i16; 3]) -> Color32 {
    let channels = [color.r(), color.g(), color.b()];
    let [r, g, b] = std::array::from_fn(|i| (i16::from(channels[i]) + offset[i]).clamp(0, 255) as u8);
    Color32::from_rgb(r, g, b)
}

fn fill(response: &Response, idle: Color32, open: bool) -> Color32 {
    if response.is_pointer_button_down_on() {
        BUTTON_ACTIVE()
    } else if open || response.hovered() || response.has_focus() {
        BUTTON_HOVER()
    } else {
        idle
    }
}

pub(in crate::ui) fn card_ink(instrument: bool) -> Color32 {
    tone(TEXT(), if instrument { [54, 56, 51] } else { [-38, -42, -38] })
}

pub(in crate::ui) fn card_surface(
    ui: &Ui,
    response: &Response,
    rect: Rect,
    corners: CornerRadius,
    instrument: bool,
) {
    let base = tone(BORDER(), if instrument { [0, 2, 2] } else { [2, 2, 2] });
    let line = tone(base, [13, 13, 13]);
    ui.painter().rect(
        rect,
        corners,
        fill(response, base, false),
        Stroke::new(0.5, line),
        StrokeKind::Inside,
    );
}

pub(super) fn take_item(ui: &mut Ui, name: &str, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), selected, name));
    if selected || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(
            rect,
            3,
            if response.hovered() || response.has_focus() { BUTTON_HOVER() } else { BUTTON() },
        );
    }
    if selected {
        Icon::TakeCheck.paint(
            ui,
            Rect::from_center_size(pos2(rect.left() + 9.0, rect.center().y), Vec2::splat(14.0)),
            TEXT(),
        );
    }
    ui.painter().text(
        pos2(rect.left() + 20.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(13.0),
        TEXT(),
    );
    response
}

pub(super) fn selection_row(
    ui: &mut Ui,
    instrument: bool,
    selection: Option<&RetakeSelection>,
) -> (Response, Option<i32>) {
    let height = if instrument { 32.0 } else { 28.0 };
    let width = ui.available_width().max(1.0);
    let (row, group) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let nav_width = (if instrument { 68.0_f32 } else { 56.0_f32 }).min(width * 0.65);
    let inner = row.right() - nav_width;
    let split = inner + nav_width * 0.5;
    let rect = |left, right| Rect::from_min_max(pos2(left, row.top()), pos2(right, row.bottom()));
    let first = rect(row.left(), inner);
    let field = ui.interact(
        first,
        group.id.with("take"),
        if selection.is_some() { Sense::click() } else { Sense::hover() },
    );
    let name = match selection {
        Some(s) => s.active_take_id.map_or_else(|| crate::i18n::t("多个采样").into(), label),
        None if instrument => String::new(),
        None => label(0),
    };
    field.widget_info(|| {
        WidgetInfo::labeled(WidgetType::ComboBox, selection.is_some() && ui.is_enabled(), &name)
    });
    let radius = if instrument { 4 } else { 3 };
    let left_round = CornerRadius { nw: radius, sw: radius, ne: 0, se: 0 };
    let right_round = CornerRadius { nw: 0, sw: 0, ne: radius, se: radius };
    let base = tone(BORDER(), if instrument { [-5, -3, -2] } else { [0, 0, 0] });
    let edge = if instrument { tone(base, [10, 10, 10]) } else { tone(base, [13, 14, 13]) };
    let open = selection.is_some() && Popup::from_toggle_button_response(&field).is_open();
    let paint = |r, corners, color| {
        ui.painter().rect(r, corners, color, Stroke::new(0.5, edge), StrokeKind::Inside);
    };
    paint(first, left_round, fill(&field, base, open));
    let label_tone = if instrument { [-18, -16, -20] } else { [38, 33, 38] };
    let reserve = 24.0_f32.min(first.width() * 0.45);
    let clip = rect(first.left(), first.right() - reserve);
    ui.painter().with_clip_rect(ui.clip_rect().intersect(clip)).text(
        pos2(first.left() + 9.0, first.center().y),
        Align2::LEFT_CENTER,
        &name,
        FontId::proportional(13.0),
        tone(TEXT(), label_tone),
    );
    let quiet = tone(MUTED(), if instrument { [-18, -16, -20] } else { [-22, -25, -24] });
    let down = if instrument { Icon::InstrumentTakeDown } else { Icon::VoiceTakeDown };
    down.paint(
        ui,
        Rect::from_center_size(pos2(first.right() - reserve * 0.75, first.center().y), Vec2::splat(12.0)),
        tone(MUTED(), if instrument { [-37, -35, -38] } else { [-9, -7, -13] }),
    );
    if !instrument {
        paint(rect(inner + 1.0, row.right()), right_round, base);
    }
    let mut chosen = None;
    for (direction, left, right, icon, hint) in [
        (
            -1,
            inner,
            split,
            if instrument { Icon::InstrumentTakePrevious } else { Icon::InspectorPrevious },
            crate::i18n::t("上一个采样"),
        ),
        (
            1,
            split,
            row.right(),
            if instrument { Icon::InstrumentTakeNext } else { Icon::InspectorNext },
            crate::i18n::t("下一个采样"),
        ),
    ] {
        let area = rect(left, right);
        let usable = selection.and_then(|s| s.adjacent_id(direction)).is_some() && ui.is_enabled();
        let arrow = ui.interact(
            area,
            group.id.with(direction),
            if usable { Sense::click() } else { Sense::hover() },
        );
        arrow.widget_info(|| WidgetInfo::labeled(WidgetType::Button, usable, hint));
        let corners = if direction > 0 { right_round } else { CornerRadius::ZERO };
        if instrument || (usable && (arrow.hovered() || arrow.has_focus())) {
            let gap = if instrument { 2.0 } else { 1.0 };
            let part = rect((left + gap).min(right), right);
            paint(part, corners, if usable { fill(&arrow, base, false) } else { base });
        }
        let ink = if usable { tone(quiet, [4, 8, 3]) } else { quiet };
        let center = area.center()
            + vec2(
                if instrument {
                    1.0
                } else if direction < 0 {
                    2.0
                } else {
                    -2.0
                },
                0.0,
            );
        icon.paint(ui, Rect::from_center_size(center, Vec2::splat(16.0)), ink);
        if usable && arrow.clicked() {
            chosen = Some(direction);
        }
        arrow.on_hover_text(hint);
    }
    (field, chosen)
}
