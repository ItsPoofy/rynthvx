use super::state::ViewState;
use crate::i18n::t;
use eframe::egui::*;

fn label(value: i32, triplet: bool) -> String {
    if triplet {
        crate::lformat!("1/{value} triplet")
    } else {
        crate::lformat!("1/{value} note")
    }
}

pub fn choices(ui: &mut Ui, view: &mut ViewState) {
    ui.set_min_width(142.0);
    for n in [4, 8, 16, 32, 64, 128] {
        for three in [false, true] {
            if three && (n == 4 || n == 128) {
                continue;
            }
            if crate::ui::choice_row(
                ui,
                &label(n, three),
                !view.auto_grid && view.grid == n && view.triplet == three,
            )
            .clicked()
            {
                view.grid = n;
                view.triplet = three;
                view.auto_grid = false;
                ui.close();
            }
        }
    }
    if crate::ui::choice_row(ui, t("Adaptive"), view.auto_grid).clicked() {
        view.auto_grid = true;
        view.triplet = false;
        ui.close();
    }
}

pub fn picker(ui: &mut Ui, view: &mut ViewState, width: f32) {
    let value = if view.auto_grid {
        t("Adaptive").into()
    } else {
        label(view.grid, view.triplet)
    };
    super::theme::dropdown("grid")
        .width(width)
        .truncate()
        .selected_text(value)
        .show_ui(ui, |ui| choices(ui, view));
}
