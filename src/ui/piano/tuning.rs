mod selection;
use crate::{app::App, ui::theme::*};
use eframe::egui::*;
pub(crate) use selection::fine_controls;
pub(super) use selection::lane;

pub(super) fn rows(app: &App, ui: &mut Ui, rect: Rect, keys: bool) -> bool {
    let Some(s) = app.editor.tuning() else {
        return false;
    };
    let painter = ui.painter_at(rect);
    let top = app.view.top_pitch;
    let height = app.view.row_height;
    let first = s.nearest(f64::from((top - rect.height() / height).max(0.))) - 1;
    let last = s.nearest(f64::from(top.min(127.))) + 1;
    for d in first..=last {
        let p = s.pitch(d);
        if !(0.0..=127.).contains(&p) {
            continue;
        }
        let (high, low) = s.bounds(d);
        let y = rect.top() + (top - high) * height;
        let r = Rect::from_min_size(
            pos2(rect.left(), y),
            vec2(rect.width(), (high - low) * height),
        );
        let i = d.rem_euclid(s.size()) as usize;
        let color = if s.highlight.contains(&i) {
            ui.visuals().selection.bg_fill
        } else if i == 0 || i % 2 == 0 {
            ROW()
        } else {
            BLACK_ROW()
        };
        let color = if keys && super::keyboard::tuned_key_active(app, p) {
            crate::ui::theme::accent(ui)
        } else {
            color
        };
        painter.rect_filled(r, 0, color);
        painter.hline(
            r.x_range(),
            y,
            Stroke::new(1., if i == 0 { Color32::GRAY } else { ROW_LINE() }),
        );
        if keys && r.intersects(rect) {
            if r.height() >= 8. {
                painter.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    s.label(d),
                    FontId::proportional(r.height().min(12.)),
                    ui.visuals().text_color(),
                );
            }
        }
    }
    true
}
