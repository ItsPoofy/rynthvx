use super::{panels::controls::chevron, state::ViewState};
use crate::i18n::t;
use eframe::egui::*;

fn label(value: i32, triplet: bool) -> String {
    if triplet { crate::lformat!("{value} 分三连音") } else { crate::lformat!("{value} 分音符") }
}

pub fn choices(ui: &mut Ui, view: &mut ViewState, arrangement: bool) {
    ui.set_min_width(142.0);
    let (division, triplet) = if arrangement {
        (&mut view.arrangement_grid, &mut view.arrangement_triplet)
    } else {
        (&mut view.grid, &mut view.triplet)
    };
    for n in [4, 8, 16, 32, 64, 128] {
        for three in [false, true] {
            if three && (n == 4 || n == 128) {
                continue;
            }
            if crate::ui::choice_row(
                ui,
                &label(n, three),
                (arrangement || !view.auto_grid) && *division == n && *triplet == three,
            )
            .clicked()
            {
                *division = n;
                *triplet = three;
                if !arrangement {
                    view.auto_grid = false;
                }
                ui.close();
            }
        }
    }
    if arrangement {
        if crate::ui::choice_row(ui, t("关闭"), *division == 0).clicked() {
            *division = 0;
            *triplet = false;
            ui.close();
        }
    } else if crate::ui::choice_row(ui, t("Adaptive"), view.auto_grid).clicked() {
        view.auto_grid = true;
        view.triplet = false;
        ui.close();
    }
}

pub fn picker(ui: &mut Ui, view: &mut ViewState, width: f32) {
    let value = if view.auto_grid { t("Adaptive").into() } else { label(view.grid, view.triplet) };
    ComboBox::from_id_salt("grid")
        .width(width)
        .icon(chevron)
        .truncate()
        .selected_text(value)
        .show_ui(ui, |ui| choices(ui, view, false));
}
