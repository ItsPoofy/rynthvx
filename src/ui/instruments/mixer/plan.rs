use crate::{
    synthesis::instruments::{
        Entry,
        microphones::{Configuration, split},
    },
    ui::theme::*,
};
use eframe::egui::*;

pub(super) fn show(
    ui: &mut Ui,
    entry: &Entry,
    config: &mut Configuration,
    rooms: Result<&[String], &str>,
    rect: Rect,
    color: Color32,
    fit: f32,
) {
    let mut content = crate::ui::child(ui, rect, "microphone-plan");
    let ui = &mut content;
    ui.spacing_mut().interact_size.y = 32. * fit;

    ui.horizontal(|ui| {
        let inactive = &mut ui.visuals_mut().widgets.inactive;
        inactive.bg_fill = Color32::TRANSPARENT;
        inactive.weak_bg_fill = Color32::TRANSPARENT;
        inactive.bg_stroke = Stroke::NONE;
        ui.visuals_mut().widgets.open.weak_bg_fill = Color32::TRANSPARENT;
        ui.visuals_mut().widgets.open.bg_stroke = Stroke::NONE;
        ui.spacing_mut().button_padding = vec2(8. * fit, 4. * fit);
        ComboBox::from_id_salt("instrument-room")
            .width(112. * fit)
            .popup_style(crate::ui::presets::popup_style())
            .icon(crate::ui::panels::controls::chevron)
            .selected_text(super::super::native_label(&format!("Mic_{}", config.room.name)))
            .show_ui(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                if let Some(room) = entry.room.as_deref().filter(|room| !room.is_empty())
                    && !rooms.is_ok_and(|names| names.iter().any(|n| n == room))
                {
                    room_choice(ui, room, &mut config.room.name, fit);
                }
                if let Ok(names) = rooms {
                    for room in names {
                        room_choice(ui, room, &mut config.room.name, fit);
                    }
                }
                if let Err(error) = rooms {
                    ui.separator();
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
            });
        if let Err(error) = rooms {
            ui.colored_label(ui.visuals().error_fg_color, "!").on_hover_text(error);
        }
    });
    let layout = Layout::room(&config.room.name);
    let to_screen = |p: Vec2| rect.min + p * fit;
    let center = to_screen(vec2(186., layout.as_ref().map_or(72.5, |p| p.source_y)));
    let radius = 28.5 * fit;
    let mut pin = vec![center + vec2(0., radius + 7.5 * fit)];
    pin.extend((0..=72).map(|i| {
        let angle = std::f32::consts::FRAC_PI_2 + 0.18 + (std::f32::consts::TAU - 0.36) * i as f32 / 72.;
        center + vec2(angle.cos(), angle.sin()) * radius
    }));
    ui.painter().circle_filled(center, radius, color.gamma_multiply(0.05));
    ui.painter().add(Shape::closed_line(pin, Stroke::new(2.5 * fit, color)));
    let badge_source = entry
        .name
        .split_whitespace()
        .rev()
        .find(|word| word.chars().all(char::is_alphabetic))
        .or(entry.category.as_deref())
        .unwrap_or_else(|| entry.localized_name());
    let abbreviation = badge_source.chars().take(2).collect::<String>();
    ui.painter().text(
        center,
        Align2::CENTER_CENTER,
        abbreviation,
        FontId::new(12. * fit, FontFamily::Name("Instrument".into())),
        color,
    );
    let active = config.mix(&entry.microphones);
    let mut groups = std::collections::BTreeMap::<String, Vec<Pos2>>::new();
    for name in &entry.microphones {
        let (group, side) = split(name);
        let Some((offset, angle)) = layout.as_ref().and_then(|p| p.position(group, side)) else {
            continue;
        };
        let point = to_screen(offset);
        groups.entry(group.into()).or_default().push(point);
        let tint = if active.iter().any(|v| v.name == *name) {
            color.gamma_multiply(0.75)
        } else {
            MUTED().gamma_multiply(0.30)
        };
        microphone(ui, point, angle, matches!(group, "Wide" | "Ambi"), tint, fit);
    }
    for points in groups.values() {
        if points.len() > 1 {
            let left = points.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
            let right = points.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
            let y = points.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
            ui.painter().line_segment(
                [pos2(left + 10.5 * fit, y), pos2(right - 10.5 * fit, y)],
                Stroke::new(0.6 * fit, MUTED().gamma_multiply(0.55)),
            );
            for point in points.iter().filter(|p| p.y < y - 18. * fit) {
                ui.painter().line_segment(
                    [*point + vec2(0., 18. * fit), pos2(point.x, y)],
                    Stroke::new(0.6 * fit, MUTED().gamma_multiply(0.55)),
                );
            }
        }
    }
    let count = entry.close_microphones.len();
    for (index, (name, mic)) in entry.close_microphones.iter().enumerate() {
        let point = to_screen(vec2(
            186. + (index as f32 - (count.saturating_sub(1)) as f32 / 2.) * 18.,
            layout.as_ref().map_or(137., |p| p.source_y + 64.5),
        ));
        microphone(
            ui,
            point,
            0.,
            mic.kind == "condenser",
            if active.iter().any(|v| v.name == *name) {
                color.gamma_multiply(0.75)
            } else {
                MUTED().gamma_multiply(0.30)
            },
            fit,
        );
    }
}

fn room_choice(ui: &mut Ui, room: &str, selected: &mut String, fit: f32) {
    let key = format!("Mic_{room}");
    let label = super::super::native_label(&key);
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26. * fit), Sense::click());
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(r, 3, BUTTON_HOVER());
    }
    if *selected == room {
        crate::ui::icons::Icon::MenuCheck.paint(
            ui,
            Rect::from_center_size(r.left_center() + vec2(10. * fit, fit), Vec2::splat(14. * fit)),
            ICON_TOOL(),
        );
    }
    ui.painter().text(
        r.left_center() + vec2(19. * fit, 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::new(12. * fit, FontFamily::Name("Instrument".into())),
        ICON_TOOL(),
    );
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), *selected == room, label)
    });
    if response.clicked() {
        room.clone_into(selected);
        ui.close();
    }
}

struct Layout {
    source_y: f32,
    decca_center: f32,
    decca: [f32; 3],
    wide: [f32; 3],
    ambient: [f32; 3],
}

impl Layout {
    fn room(name: &str) -> Option<Self> {
        let (source_y, decca_center, decca, wide, ambient) = match name {
            "Studio A" => (72.5, 272., [52.5, 311.5, 13.], [105., 355., 21.], [15.5, 365.5, 3.]),
            "Studio B" => (81.5, 217.5, [53.5, 285., 15.], [149.5, 343.5, 30.], [15.5, 356., 3.]),
            "Studio C" => (72.5, 303.5, [66.5, 365.5, 13.], [133., 303.5, 30.], [17.5, 361., 3.]),
            "Hall" => (72.5, 185.5, [50., 206., 21.], [100.5, 240., 31.], [15.5, 365.5, 3.]),
            _ => return None,
        };
        Some(Self { source_y, decca_center, decca, wide, ambient })
    }
    fn position(&self, group: &str, side: &str) -> Option<(Vec2, f32)> {
        if (group, side) == ("Decca", "C") {
            return Some((vec2(186., self.decca_center), 0.));
        }
        let [span, y, degrees] = match group {
            "Decca" => self.decca,
            "Wide" => self.wide,
            "Ambi" => self.ambient,
            _ => return None,
        };
        let sign = match side {
            "L" => -1.,
            "R" => 1.,
            _ => return None,
        };
        Some((vec2(186. + span * sign, y), -degrees.to_radians() * sign))
    }
}

fn microphone(ui: &Ui, point: Pos2, angle: f32, large: bool, color: Color32, scale: f32) {
    let (image, size) = if large {
        (
            Image::new(include_image!("../../../../assets/icons/rinstx/microphone-condenser.svg")),
            vec2(12., 29.),
        )
    } else {
        (Image::new(include_image!("../../../../assets/icons/rinstx/microphone-pencil.svg")), vec2(8., 32.))
    };
    image
        .tint(color)
        .rotate(angle, vec2(0.5, 0.5))
        .paint_at(ui, Rect::from_center_size(point, size * scale));
}
