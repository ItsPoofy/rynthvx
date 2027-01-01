use crate::{
    synthesis::instruments::microphones::{Configuration, split},
    ui::theme::*,
};
use eframe::egui::*;

pub(super) fn groups(names: &[String]) -> Vec<(String, f32)> {
    let mut sizes = std::collections::BTreeMap::new();
    for name in names {
        *sizes.entry(split(name).0).or_insert(0usize) += 1;
    }
    let mut groups = Vec::new();
    for group in ["Close", "Decca", "Wide", "Ambi"] {
        if let Some(n) = sizes.remove(group) {
            groups.push((group, n));
        }
    }
    groups.extend(sizes);
    let last = groups.len().saturating_sub(1);
    groups
        .into_iter()
        .enumerate()
        .map(|(i, (group, n))| {
            let gutter = if i == 0 || i == last { 0. } else { 2. * n.saturating_sub(1) as f32 };
            (group.to_owned(), 72. * n.max(2) as f32 - gutter)
        })
        .collect()
}

pub(super) fn show(
    ui: &mut Ui,
    rect: Rect,
    name: &str,
    names: &[String],
    config: &mut Configuration,
    fit: f32,
    color: Color32,
) {
    let scale = 0.75 * fit;
    let mut channels: Vec<_> = names.iter().filter(|n| split(n).0 == name).collect();
    channels.sort_by_key(|n| match split(n).1 {
        "L" => 0,
        "C" => 1,
        "R" => 2,
        _ => 0,
    });
    if channels.is_empty() {
        return;
    }
    let group = config.group_mut(name).expect("materialized microphone group");
    ui.painter().rect_filled(
        rect,
        match name {
            "Close" => CornerRadius { nw: 10, sw: 10, ..Default::default() },
            "Ambi" => CornerRadius { ne: 10, se: 10, ..Default::default() },
            _ => CornerRadius::ZERO,
        },
        BUTTON().lerp_to_gamma(BORDER(), 0.8),
    );
    let margin = 10. * fit;
    let heading =
        Rect::from_min_max(rect.min + vec2(margin, 9. * fit), rect.right_top() + vec2(-margin, 31. * fit));
    super::strip_header::show(ui, heading, name, group, channels.len() > 1, scale);
    let mut spacing = 72. * fit;
    if channels.len() > 1 {
        spacing = spacing.min(rect.width() / (channels.len() - 1) as f32);
    }
    let offset = (channels.len() - 1) as f32 * spacing * 0.5;
    for (index, channel) in channels.iter().enumerate() {
        let x = rect.center().x - offset + index as f32 * spacing;
        let cell = |y: f32, height: f32| {
            Rect::from_center_size(
                pos2(x, rect.top() + y * fit),
                vec2((spacing - 2. * fit).max(2.), height * fit),
            )
        };
        let mut column = crate::ui::child(ui, rect, ("microphone-channel", name, channel));
        let key = split(channel).1;
        let mic = group.mics.iter().find(|v| v.key == key).unwrap().value.clone();
        let mut gain = if mic.gain > 0. { 20. * mic.gain.log10() } else { -60. };
        let side = match key {
            "" | "Front" => "Mic_Front",
            "Back" => "Mic_Back",
            "C" => "Mic_Center",
            "L" => "Mic_Left",
            "R" => "Mic_Right",
            _ => key,
        };
        let text = super::super::native_label(side);
        column.painter().text(
            cell(61., 24.).center(),
            Align2::CENTER_CENTER,
            text,
            FontId::new(12. * fit, FontFamily::Name("Instrument".into())),
            MUTED(),
        );
        let changed = fader(&mut column, &mut gain, cell(242.5, 315.), fit, color, channel, text);
        let edited = column
            .scope(|ui| {
                let inactive = &mut ui.visuals_mut().widgets.inactive;
                inactive.bg_fill = Color32::TRANSPARENT;
                inactive.weak_bg_fill = Color32::TRANSPARENT;
                inactive.bg_stroke = Stroke::NONE;
                ui.style_mut().drag_value_text_style = TextStyle::Body;
                ui.visuals_mut().override_text_color = Some(MUTED());
                ui.put(
                    cell(411., 26.),
                    DragValue::new(&mut gain).range(-60. ..=6.).speed(0.1).fixed_decimals(1),
                )
                .changed()
            })
            .inner;
        if changed || edited {
            let next = 10f32.powf(gain / 20.);
            for other in &mut group.mics {
                if other.key == key {
                    other.value.gain = next;
                } else if group.link {
                    other.value.gain =
                        (other.value.gain * next / mic.gain.max(0.001)).clamp(0.001, 10f32.powf(0.3));
                }
            }
        }
    }
}

fn fader(
    ui: &mut Ui,
    db: &mut f32,
    rect: Rect,
    fit: f32,
    color: Color32,
    channel: &str,
    side: &str,
) -> bool {
    let scale = 0.75 * fit;
    let response = ui.interact(rect, ui.make_persistent_id("gain-slider"), Sense::click_and_drag());
    let top = rect.top() + 15. * fit;
    let bottom = rect.bottom() - 15. * fit;
    let mut changed = false;
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let right_press =
        response.contains_pointer() && ui.input(|i| i.pointer.button_pressed(PointerButton::Secondary));
    if (right_press
        || response.clicked_by(PointerButton::Primary)
        || response.dragged_by(PointerButton::Primary))
        && let Some(p) = ui.input(|i| i.pointer.interact_pos())
    {
        let fraction = ((bottom - p.y) / (bottom - top)).clamp(0., 1.);
        let next = -60. + 66. * fraction.sqrt();
        changed = *db != next;
        *db = next;
    }
    if crate::ui::double_click(&response) {
        changed = *db != 0.;
        *db = 0.;
    }
    if response.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                response.id,
                EventFilter { vertical_arrows: true, ..Default::default() },
            )
        });
        let step = if ui.input(|i| i.modifiers.shift) { 0.1 } else { 1.0 };
        let delta = ui.input_mut(|i| {
            let modifiers = i.modifiers;
            if i.consume_key(modifiers, Key::ArrowUp) {
                step
            } else if i.consume_key(modifiers, Key::ArrowDown) {
                -step
            } else if i.consume_key(modifiers, Key::Home) {
                -60. - *db
            } else if i.consume_key(modifiers, Key::End) {
                6. - *db
            } else {
                0.0
            }
        });
        if delta != 0.0 {
            let new = (*db + delta).clamp(-60., 6.);
            changed |= new != *db;
            *db = new;
        }
    }
    let y = bottom - (((*db + 60.) / 66.).clamp(0., 1.)).powi(2) * (bottom - top);
    let x = rect.center().x;
    let painter = ui.painter();
    painter.line_segment(
        [pos2(x, top), pos2(x, bottom)],
        Stroke::new(5. * scale, ROW().lerp_to_gamma(BACKGROUND(), 0.22)),
    );
    painter.line_segment([pos2(x, y), pos2(x, bottom)], Stroke::new(3. * scale, color));
    for v in [6., 0., -6., -12., -24., -36., -60.] {
        let y = bottom - ((v + 60.) / 66f32).powi(2) * (bottom - top);
        painter.line_segment(
            [pos2(x + 15. * scale, y), pos2(x + 20. * scale, y)],
            Stroke::new(scale, MUTED().gamma_multiply(0.7)),
        );
    }
    let handle = Rect::from_center_size(pos2(x, y + fit), vec2(26., 43.) * scale);
    painter.add(
        Shadow { offset: [0, 2], blur: 6, spread: 0, color: Color32::from_black_alpha(96) }
            .as_shape(handle, 20. * scale),
    );
    painter.rect_filled(
        handle,
        20. * scale,
        if response.hovered() || response.has_focus() {
            BUTTON_ACTIVE().lerp_to_gamma(TEXT(), 0.12)
        } else {
            BUTTON_ACTIVE().gamma_multiply(0.87)
        },
    );
    painter.rect_stroke(
        handle,
        20. * scale,
        Stroke::new(scale, BUTTON_ACTIVE().lerp_to_gamma(ICON_TOOL(), 0.08)),
        StrokeKind::Inside,
    );
    painter.line_segment(
        [pos2(x - 8. * scale, y + fit), pos2(x + 8. * scale, y + fit)],
        Stroke::new(2.5 * scale, TEXT()),
    );
    response.widget_info(|| {
        let group = format!("Mic_{}", split(channel).0);
        WidgetInfo::slider(
            ui.is_enabled(),
            f64::from(*db),
            format!("{} · {side} · {}", super::super::native_label(&group), crate::i18n::t("Gain")),
        )
    });
    changed
}
