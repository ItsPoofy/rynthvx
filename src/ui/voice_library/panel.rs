use super::{language, selected_entry, selector, vocal_modes, weak};
use crate::{
    app::App,
    synthesis::{runtime::VoiceState, settings::VoiceSelection},
    ui::theme::*,
};
use eframe::egui::*;

pub fn show(app: &mut App, ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 0.0;
    Frame::new().inner_margin(18).show(ui, |ui| {
        crate::ui::panels::controls::constrain(ui);
        ui.spacing_mut().item_spacing.y = 8.0;
        selector::selected_card(app, ui);
        weak(ui, crate::i18n::t("版本"));
        let selected = version(app, ui);
        ui.add_space(-2.);
        weak(ui, crate::i18n::t("预设"));
        super::style_presets::show(app, ui);
        status(app, ui, selected.as_ref());
    });
    section(ui, crate::i18n::t("语言"), |ui| language::show(app, ui));
    let config = app.voice_inventory().and_then(|v|v.configuration.as_ref());
    let has_styles = config.is_some_and(|v|!v.vocal_mode_names().is_empty());
    if config.is_some_and(|v| v.family==super::VoiceFamily::Sv2) {
        section(ui, crate::i18n::t("齐唱"), |ui| super::unison::show(app, ui));
    }
    if has_styles && (app.synthesis.library.settings.experiments.enabled
        || !app.voice_inventory().and_then(|v|v.configuration.as_ref()).is_some_and(|c|c.family==super::VoiceFamily::Sv1))
    {
        section(ui, crate::i18n::t("唱法"), |ui| vocal_modes::show(app, ui));
    }
    section(ui, crate::i18n::t("参数"), |ui| super::parameters::show(app, ui));
    section(ui, crate::i18n::t("调音"), |ui| super::tuning::show(app,ui));
    if selected_entry(app).and_then(|entry| entry.family).is_some_and(|family| {
        matches!(family, super::VoiceFamily::Sv1 | super::VoiceFamily::R1Std | super::VoiceFamily::R2Std)
    }) && !app.editor.current_track().is_instrumental() && !app.editor.current_track().is_instrument() {
        section(ui, crate::i18n::t("Manual Pitch Defaults"), |ui| manual_defaults(app, ui));
    }
    if super::experiments::available(app) {
        section(ui,crate::i18n::t("实验功能"),|ui|super::experiments::show(app,ui));
    }
    section(ui, crate::i18n::t("调式音阶"), |ui| {
        crate::ui::scale::controls::panel(app, ui);
    });
}

fn manual_defaults(app: &mut App, ui: &mut Ui) {
    for control in crate::model::MANUAL_PITCH_CONTROLS.into_iter().filter(|c| c.supports_voice_default()) {
        let track = app.editor.current_track();
        let reference = app.editor.active_ref().unwrap_or(&track.main_ref);
        let value = |r: &crate::model::GroupRef| r.extra.get("voice")?.get(control.key)?.as_f64().filter(|v| v.is_finite());
        let inherited = (reference.id != track.main_ref.id).then(|| value(&track.main_ref)).flatten().unwrap_or(control.initial);
        let current = value(reference).unwrap_or(inherited);
        let id = reference.id;
        let output = crate::ui::slider::Slider::new(ui.make_persistent_id((control.key,id,app.editor.revision)),
            crate::i18n::t(control.label), current, control.min, control.max, inherited)
            .suffix(control.unit).show(ui);
        if let Some(change) = output.change {
            app.commit_lyric();
            if let Err(error) = app.editor.set_manual_voice_default(id, control, (!change.reset).then_some(change.value)) {
                app.error = Some(error);
            }
        }
    }
}

fn version(app: &mut App, ui: &mut Ui) -> Option<VoiceSelection> {
    let track=app.editor.current_track();
    let reference=app.editor.active_ref().unwrap_or(&track.main_ref);
    let database=crate::model::effective_singer_database(&track.main_ref.database,&reference.database);
    let requested=database.get("version").and_then(serde_json::Value::as_str).unwrap_or("");
    let Some(assigned) = app.synthesis.library.catalog().and_then(|c|
        c.assigned_entry(&track.main_ref.database, &reference.database).ok().flatten()
    ) else {
        crate::ui::panels::controls::disabled_field(ui, "", true, if app.synthesis.voice_not_installed(track,reference) {
            crate::i18n::t("未安装")
        }else{crate::i18n::t("先选择歌声")});
        return None;
    };
    let rejected = assigned.incompatible_model().is_some();
    let selected = assigned.selection();
    let explicit=!requested.is_empty() && requested!="-2";
    let missing=explicit && app.synthesis.library.catalog().is_some_and(|catalog|
        !catalog.entries.iter().any(|entry|entry.database_id==selected.database_id && entry.revision.to_string()==requested));
    let label=if rejected {format!("{} · {}", selected.revision, crate::i18n::t("Invalid"))}
        else if missing {crate::lformat!("{} (未安装)",requested)}else{selected.revision.to_string()};
    let mut revision = None;
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 28.0;
        ui.visuals_mut().widgets.inactive.bg_fill = BORDER();
        ui.visuals_mut().widgets.inactive.corner_radius = CornerRadius::same(4);
        let combo=ComboBox::from_id_salt("voice-revision")
            .icon(crate::ui::panels::controls::chevron)
            .width(ui.available_width())
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .selected_text(label)
            .show_ui(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if let Some(catalog) = app.synthesis.library.catalog() {
                    let mut revisions = std::collections::HashSet::new();
                    for entry in catalog
                        .entries
                        .iter()
                        .filter(|entry| entry.database_id == selected.database_id && entry.incompatible_model().is_none())
                        .filter(|entry| revisions.insert(entry.revision))
                    {
                        ui.add_enabled_ui(entry.availability.is_loadable(), |ui| {
                            if crate::ui::choice_row(ui, &entry.revision.to_string(),
                                !missing && entry.revision==selected.revision).clicked() {revision=Some(entry.revision);ui.close();}
                        })
                        .response
                        .on_disabled_hover_text(crate::i18n::t("此版本尚未支持合成"));
                    }
                }
            });
        if rejected {
            combo.response.on_hover_text(crate::i18n::t("加载异常 · 管理歌声…"));
        }
    });
    if let Some(revision)=revision {
        let next = VoiceSelection { database_id: selected.database_id, revision };
        app.select_voice(next.clone());
        return Some(next);
    }
    Some(selected)
}

fn status(app: &mut App, ui: &mut Ui, selected: Option<&VoiceSelection>) {
    let entry = selected.and_then(|key| app.synthesis.library.entry(key));
    let failed = entry.is_some_and(|e| !e.availability.is_loadable())
        || matches!(app.voice_state(), VoiceState::Failed(_))
        || app.synthesis.library.settings_error().is_some()
        || app.voice_error().is_some();
    if matches!(app.voice_state(), VoiceState::Loading) || app.synthesis.library.is_scanning() {
        ui.horizontal(|ui| {
            ui.spinner();
            weak(ui, crate::i18n::t("正在加载歌声…"));
        });
    } else if failed {
        if ui
            .button(RichText::new(crate::i18n::t("加载异常 · 管理歌声…")).color(Color32::from_rgb(218, 142, 126)))
            .clicked()
        {
            app.resources.voice_issues(entry);
        }
    }
}

fn section(ui:&mut Ui,title:&str,content:impl FnOnce(&mut Ui)) {
    let snap:Option<fn(&mut Ui)>=(title==crate::i18n::t("唱法")).then_some(super::mode_controls::snap_button);
    crate::ui::panels::controls::section_with_action(ui,title,snap,content);
}
