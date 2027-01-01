use crate::{i18n::t, synthesis::voice::session_identity::parse_identity};
use eframe::egui::*;

pub(crate) fn edit(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    enabled: bool,
    value: u64,
) -> Option<(bool, u64)> {
    let id = ui.id().with(id);
    let mut draft =
        ui.data(|d| d.get_temp::<(bool, String)>(id)).unwrap_or_else(|| (enabled, value.to_string()));
    crate::ui::settings::toggle(ui, t(label), &mut draft.0);
    let mut commit = false;
    let mut valid = true;
    let mut next = value;
    let mut editing = false;
    if draft.0 || enabled {
        ui.horizontal_wrapped(|ui| {
            if draft.0 {
                let width = (ui.available_width() - 92.).clamp(172., 285.).min(ui.available_width());
                let input =
                    ui.add_sized(vec2(width, 28.), crate::ui::text_field(&mut draft.1).id(id.with("value")));
                editing = input.has_focus();
                commit = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if let Ok(n) = parse_identity(&draft.1) {
                    next = n;
                } else {
                    valid = false;
                }
            }
            let button = Button::new(t("Apply")).min_size(vec2(78., 28.));
            commit |= ui.add_enabled(valid && (enabled, value) != (draft.0, next), button).clicked();
        });
    }
    if !valid {
        super::error_label(ui, t("请输入 0 到 18446744073709551615 之间的整数。"));
    }
    let changed = (enabled, value) != (draft.0, next);
    if commit && changed && valid {
        ui.data_mut(|d| d.remove::<(bool, String)>(id));
        Some((draft.0, next))
    } else {
        if editing || changed || !valid {
            ui.data_mut(|d| {
                d.insert_temp(id, draft);
            });
        } else {
            ui.data_mut(|d| d.remove::<(bool, String)>(id));
        }
        None
    }
}
