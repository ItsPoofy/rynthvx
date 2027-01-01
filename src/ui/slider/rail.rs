use crate::ui::theme::*;
use eframe::egui::*;

#[derive(Clone, Copy)]
pub(crate) enum Appearance {
    Voice,
    Predicted,
    Instrument(Color32),
    Vibrato(Color32),
}
#[derive(Clone, Copy)]
pub(crate) struct Range {
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub step: f64,
    pub fixed_step_keys: bool,
}
impl Range {
    pub fn quantize(self, value: f64) -> f64 {
        (if self.step > 0. {
            let start = self.min / self.step;
            let base = if self.min < 0. && self.max > 0. && (start-start.round()).abs() < 1.0e-8 {
                0.
            } else {
                self.min
            };
            base + ((value - base) / self.step).round() * self.step
        } else {
            value
        })
        .clamp(self.min, self.max)
    }
    pub fn text(self, value: f64) -> String {
        if self.step >= 1. {
            format!("{value:.0}")
        } else {
            format!("{value:.3}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        }
    }
}

pub(crate) fn rail(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    value: &mut f64,
    range: Range,
    appearance: Appearance,
    origin: Option<f64>,
    mixed: bool,
) -> Response {
    let mut response = ui.interact(rect, id, Sense::click_and_drag());
    let inset: f32 = match appearance {
        Appearance::Instrument(_)=>9.5,
        Appearance::Vibrato(_)=>6.,
        _=>9.,
    };
    let bounds = rect.shrink2(vec2(inset.min((rect.width()-1.).max(0.)*0.5), 0.));
    let original = *value;
    let mut reset = false;
    if ui.is_enabled() {
        let press = id.with("press");
        if response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed())
            && let Some(o)=ui.input(|i| i.pointer.press_origin()) {
            ui.data_mut(|d|d.insert_temp(press,o.x));
        }
        if crate::ui::double_click(&response) {
            *value = range.default;
            reset = true;
        } else if (response.clicked() || response.dragged())
            && let Some(p) = response.interact_pointer_pos()
        {
            let fraction=((*value-range.min)/(range.max-range.min)).clamp(0.,1.) as f32;
            let thumb=lerp(bounds.x_range(),fraction).round();
            let grab=id.with("grab");
            if response.drag_started() {
                let dx=ui.input(|i|i.pointer.press_origin().map_or(0.,|o|o.x-thumb));
                ui.data_mut(|d|d.insert_temp(grab,if dx.abs()<9.5 {dx}else{0.}));
            }
            let start = if response.clicked() { ui.data_mut(|d|d.remove_temp::<f32>(press)) } else { None };
            let short_drag = start.filter(|x| (p.x-*x).abs()>=1. && (*x-thumb).abs()<9.5);
            if response.dragged() || short_drag.is_some() || mixed || (p.x-thumb).abs()>=9.5 {
                let origin=if response.dragged() {ui.data(|d|d.get_temp::<f32>(grab)).unwrap_or_default()}else{short_drag.map_or(0., |x| x-thumb)};
                *value = range.quantize(
                    range.min
                        + f64::from(((p.x-origin-bounds.left()) / bounds.width().max(1.)).clamp(0., 1.))
                            * (range.max - range.min),
                );
            }
        }
        if response.clicked() || response.drag_started() {
            response.request_focus();
        }
        if response.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                        ..Default::default()
                    },
                )
            });
            ui.input(|i| {
                let delta = i32::from(i.key_pressed(Key::ArrowRight))
                    + i32::from(i.key_pressed(Key::ArrowUp))
                    - i32::from(i.key_pressed(Key::ArrowLeft))
                    - i32::from(i.key_pressed(Key::ArrowDown));
                if delta != 0 {
                    let step = if range.step > 0. {
                        range.step
                    } else {
                        (range.max - range.min) / 100.
                    };
                    let fine = i.modifiers.shift && !range.fixed_step_keys;
                    let next = *value + f64::from(delta) * step * if fine { 0.1 } else { 1. };
                    *value = if range.fixed_step_keys {
                        range.quantize(next)
                    } else {
                        next.clamp(range.min, range.max)
                    };
                }
                if i.key_pressed(Key::Home) {
                    *value = range.default;
                    reset = true;
                }
            });
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                *value = original;
                response.surrender_focus();
            }
        }
        if *value != original || reset || mixed && (response.clicked() || response.dragged()) {
            response.mark_changed();
        }
    }
    let y = bounds.center().y;
    let fraction = ((*value - range.min) / (range.max - range.min)).clamp(0., 1.) as f32;
    let center = pos2(lerp(bounds.x_range(), fraction), y);
    let bipolar = origin.is_some();
    let rail_span = if matches!(appearance, Appearance::Instrument(_)) { bounds } else { rect };
    let origin = origin.map_or(rail_span.left(), |value| {
        lerp(bounds.x_range(), ((value - range.min) / (range.max - range.min)) as f32)
    });
    let painter = ui.painter();
    if mixed && !response.changed() && !response.dragged() {
        match appearance {
            Appearance::Instrument(_) | Appearance::Vibrato(_) => painter.hline(rail_span.x_range(), y, Stroke::new(2., BUTTON())),
            _ => painter.hline(rect.x_range(), y, Stroke::new(2., EDGE())),
        };
        return response.on_hover_cursor(CursorIcon::PointingHand);
    }
    match appearance {
        Appearance::Voice | Appearance::Predicted => {
            painter.hline(rect.x_range(), y, Stroke::new(2., EDGE()));
            if matches!(appearance,Appearance::Voice) {
                painter.line_segment(
                    [pos2(if bipolar {origin}else{rect.left()}, y), center],
                    Stroke::new(2., if bipolar { TEXT() } else { MUTED() }),
                );
            }
            painter.circle(center, 9.5, EDGE(), Stroke::NONE);
            painter.circle(
                center,
                8.5,
                Color32::from_rgb(65, 63, 68),
                Stroke::new(0.7, BUTTON_ACTIVE()),
            );
            painter.circle_filled(center, 3., TEXT());
        }
        Appearance::Instrument(color) | Appearance::Vibrato(color) => {
            painter.hline(rail_span.x_range(), y, Stroke::new(2., BUTTON()));
            painter.line_segment([pos2(origin, y), center], Stroke::new(2., color));
            painter.circle(center, 6., color, Stroke::new(0.5, EDGE()));
        }
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}
