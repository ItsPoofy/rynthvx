use crate::{app::App, ui::theme::*};
use eframe::egui::*;
pub fn show(app: &mut App, ui: &mut Ui) {
    super::inspector::section(ui, crate::i18n::t("Instrument"), |ui| {
        super::selector::card(app, ui);
        let current = super::current(app);
        ui.label(crate::i18n::t("Version"));
        let previous = current
            .map(|e| e.selection.clone())
            .or_else(|| app.synthesis.instruments.requested_selection(app.editor.current_track()));
        let mut selected = previous.clone();
        let catalog = &app.synthesis.instruments.catalog;
        let failure = previous
            .as_ref()
            .filter(|_| current.is_none())
            .and_then(|s| catalog.unavailable.iter().find(|failed| &failed.selection == s));
        let version_label = selected
            .as_ref()
            .map(|selection| {
                let version = selection.revision.to_string();
                if current.is_some_and(|e| e.auxiliary.is_none()) {
                    return version + crate::i18n::t(" · 不可用");
                }
                if let Some(failed) = failure {
                    let state =
                        if failed.incompatible_model().is_some() { "Invalid" } else { "加载失败" };
                    return format!("{version} · {}", crate::i18n::t(state));
                }
                if current.is_none() && app.synthesis.instruments.scan_finished() {
                    return crate::lformat!("{} (未安装)", version);
                }
                version
            })
            .unwrap_or_else(|| "—".into());
        let has_versions = current.is_some()
            || previous.as_ref().is_some_and(|s| {
                catalog.entries.iter().any(|e| e.selection.database_id == s.database_id)
                    || catalog.unavailable.iter().any(|e| {
                        e.selection.database_id == s.database_id && e.incompatible_model().is_none()
                    })
            });
        ui.add_enabled_ui(has_versions, |ui| {
        ComboBox::from_id_salt("instrument-version")
            .icon(crate::ui::panels::controls::chevron)
            .width(ui.available_width())
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .selected_text(version_label)
            .show_ui(ui, |ui| {
                if let Some(previous) = &previous {
                    let mut revisions = std::collections::HashSet::new();
                    for entry in &app.synthesis.instruments.catalog.entries {
                        if entry.selection.database_id == previous.database_id && revisions.insert(entry.selection.revision) {
                            let playable = entry.auxiliary.is_some();
                            let row = ui.add_enabled_ui(playable, |ui| crate::ui::choice_row(ui, &entry.selection.revision.to_string(),
                                selected.as_ref() == Some(&entry.selection))).inner;
                            if playable && row.clicked() {
                                selected = Some(entry.selection.clone());
                                ui.close();
                            } else if !playable {
                                row.on_disabled_hover_text(crate::i18n::t("Instrument auxiliary model is not installed in the selected version directory"));
                            }
                        }
                    }
                    super::unavailable_versions(ui, &app.synthesis.instruments, &previous.database_id);
                }
            });
        });
        if selected != previous
            && let Some(selected) = selected
            && let Some(entry) = app.synthesis.instruments.entry(&selected).cloned()
        {
            app.editor.select_instrument(&entry);
        }
        ui.label(crate::i18n::t("Preset"));
        crate::ui::presets::show(app, ui, crate::ui::presets::Kind::Instrument);
        for reference in app.editor.current_track().references() {
            if let Some(error) = app.synthesis.instruments.errors.get(&reference.id) {
                ui.colored_label(Color32::LIGHT_RED, crate::i18n::message(error));
            }
        }
    });
    super::inspector::group_header(app, ui);
    super::inspector::section(ui, crate::i18n::t("Ensemble"), |ui| {
        super::ensemble::players(app, ui);
    });
    super::inspector::section(ui, crate::i18n::t("Performance Direction"), |ui| {
        super::controls::direction(app, ui);
    });
    super::inspector::section(ui, crate::i18n::t("Parameters"), |ui| {
        use crate::synthesis::parameters::ParameterSpec;
        for spec in [
            ParameterSpec { key: "paramLoudness", label: "Gain", limit: 12., step: 0.05, unit: "dB" },
            ParameterSpec { key: "paramBreathiness", label: "Roughness", limit: 1., step: 0.005, unit: "" },
        ] {
            crate::ui::voice_library::parameter_control(app, ui, spec);
        }
    });
    super::inspector::section(ui, crate::i18n::t("Tuning"), |ui| {
        let reference = app.editor.active_ref().unwrap_or(&app.editor.current_track().main_ref);
        let transpose = crate::synthesis::instruments::tuning_transposition(reference).unwrap_or(0.);
        let semitones = reference
            .extra
            .get("voice")
            .and_then(|v| v.get("transposeSemitones"))
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.)
            .round() as i64;
        let tonic = crate::ui::scale::Tonic::ALL[semitones.rem_euclid(12) as usize].short_label();
        let frequency = 440. * 2f64.powf(transpose / 12.);
        let frequency = format!("{frequency:.3}");
        let text = format!(
            "{}: {tonic}, A4 = {} Hz",
            crate::i18n::t("Key"),
            frequency.trim_end_matches('0').trim_end_matches('.')
        );
        Frame::new().fill(BORDER()).corner_radius(4).inner_margin(8).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(text);
        });
        super::controls::tuning(app, ui);
    });
    super::inspector::section(ui, crate::i18n::t("Scale"), |ui| {
        crate::ui::scale::controls::instrument(app, ui)
    });
}
