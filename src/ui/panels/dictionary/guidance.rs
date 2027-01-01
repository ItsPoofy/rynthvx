use crate::{
    i18n::t,
    synthesis::advanced_dictionary::ReadingGuidance,
    ui::theme::{BORDER, MUTED, TEXT, accent},
};
use eframe::egui::*;

pub(super) fn show(ui: &mut Ui, syllable: &ReadingGuidance) {
    let mut details = Vec::new();
    if let Some(value) = &syllable.tone {
        details.push(match syllable.tone_label {
            Some(label) => format!("{} {}", t(label), value.strip_prefix(['L', 'D', 'C']).unwrap_or(value)),
            None => value.clone(),
        });
    }
    if let Some(value) = &syllable.accent {
        details.push(format!("{} {value}", t("Pitch accent")));
    }
    let active = syllable.timing_eligible || syllable.pitch_eligible;
    let row = ui
        .horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("/{}/", syllable.ipa)).color(TEXT()));
            if !details.is_empty() {
                ui.weak(details.join(" · "));
            }
        })
        .response;
    if syllable.reference.is_some() || active {
        row.on_hover_ui(|ui| {
            if let Some(reference) = syllable.reference {
                ui.label(t(reference));
            }
            if let Some(source) = &syllable.source {
                ui.weak(source);
            }
            if active {
                let controls = [(syllable.timing_eligible, "时值"), (syllable.pitch_eligible, "音高")]
                    .into_iter()
                    .filter_map(|(enable, name)| enable.then(|| t(name)))
                    .collect::<Vec<_>>();
                ui.label(format!("{} · {}", t("Eligible adjustments"), controls.join(" / ")));
            }
        });
    }
    if syllable.boundaries.is_none() && syllable.f0_cents.is_none() {
        return;
    }
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::hover());
    let painter = ui.painter();
    let inner = rect.shrink(5.);
    let color = if active { accent(ui) } else { MUTED() };
    painter.rect_filled(rect, 3, BORDER());
    let span = if let Some([a, b]) = syllable.boundaries {
        let range = lerp(inner.x_range(), a)..=lerp(inner.x_range(), b);
        painter.rect_filled(
            Rect::from_x_y_ranges(range.clone(), inner.y_range()),
            2,
            color.gamma_multiply(0.22),
        );
        painter.hline(range.clone(), inner.bottom(), Stroke::new(2., color));
        Some(format!("{}  {:.0}% – {:.0}%", t("Vowel span"), a * 100., b * 100.))
    } else {
        None
    };
    let pitch = syllable.f0_cents.map(|knots| {
        let maximum = knots.iter().map(|v| v.abs()).fold(10_f32, f32::max);
        let points: Vec<_> = knots
            .iter()
            .enumerate()
            .map(|(i, v)| {
                pos2(
                    lerp(inner.x_range(), i as f32 / 4.),
                    inner.center().y - v / maximum * inner.height() * 0.4,
                )
            })
            .collect();
        painter.hline(inner.x_range(), inner.center().y, Stroke::new(0.5, MUTED().gamma_multiply(0.46)));
        for &p in &points {
            painter.circle_filled(p, 1.65, color);
        }
        painter.add(Shape::line(points, Stroke::new(1.25, color)));
        format!("F0  {} ct", knots.map(|v| format!("{v:+.0}")).join(" / "))
    });
    response.on_hover_ui(|ui| {
        if let Some(text) = span {
            ui.label(text);
        }
        if let Some(text) = pitch {
            ui.label(text);
        }
        if let Some(label) = syllable.reference {
            ui.weak(t(label));
        }
    });
    if !active {
        ui.small(t("Suggestion only"));
    }
}
