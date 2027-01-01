use eframe::egui::*;

#[derive(Clone, Copy)]
struct Remainder {
    step: f64,
    time: f64,
    lines: f64,
}

pub(in crate::ui) fn wheel(
    ui: &Ui,
    id: Id,
    value: f64,
    (low, high): (f64, f64),
    steps: [f64; 4],
) -> Option<f64> {
    let key = id.with("wheel");
    let (now, adjustment) = ui.input_mut(|input| {
        let mut adjustment = Vec::new();
        for event in &input.raw.events {
            let Event::MouseWheel { unit, delta, modifiers, .. } = event else { continue };
            let ctrl = modifiers.ctrl || modifiers.command;
            let step = match (ctrl, modifiers.shift, modifiers.alt) {
                (true, true, true) => steps[3],
                (true, _, _) => steps[1],
                (_, true, _) => steps[2],
                _ => steps[0],
            };
            let dy = if delta.y == 0. && modifiers.shift { delta.x } else { delta.y };
            if dy == 0. || !dy.is_finite() {
                continue;
            }
            let lines = match unit {
                MouseWheelUnit::Line => f64::from(dy),
                MouseWheelUnit::Page => f64::from(dy.signum()),
                MouseWheelUnit::Point => f64::from(dy) / 24.,
            };
            adjustment.push((step, lines));
        }
        input.smooth_scroll_delta = Vec2::ZERO;
        (input.time, adjustment)
    });
    if adjustment.is_empty() {
        return None;
    }
    let mut next = value;

    ui.data_mut(|data| {
        let mut rem = data.get_temp::<Remainder>(key).unwrap_or(Remainder { step: 0., time: 0., lines: 0. });
        for (step, lines) in adjustment {
            if step != rem.step || now - rem.time > 0.4 || lines * rem.lines < 0. {
                rem.lines = 0.;
            }
            rem.lines += lines;
            let clicks = rem.lines.trunc();
            rem.lines -= clicks;
            rem.step = step;
            rem.time = now;
            if clicks != 0. {
                next = ((next + step * clicks) * 1e6).round().clamp(low * 1e6, high * 1e6) / 1e6;
            }
        }
        data.insert_temp(key, rem);
    });
    (next != value).then_some(next)
}
