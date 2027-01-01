mod dialog;
pub(super) use dialog::show as dialog;
use crate::{app::App, model::EntityId, ui::{icons::{Icon,IconButton}, theme::*}};
use rynthv::style_presets::{StylePreset, StylePresets};
use eframe::egui::*;
use std::path::PathBuf;

#[derive(Default)]
pub struct PresetLibrary {
    library: Option<Result<(PathBuf,StylePresets),String>>,
    naming: Option<Naming>,
    load_error_shown: bool,
}
impl PresetLibrary {
    pub fn is_naming(&self)->bool {self.naming.is_some()}
}
struct Naming { bank:String, revision:String, reference:EntityId, name:String, focus:bool }
fn library(state:&mut PresetLibrary)->Result<&mut (PathBuf,StylePresets),String> {
    if state.library.is_none() {
        state.library=Some(rynthv::platform::config_directory().and_then(|dir| {
            let path=dir.join("singing-style-presets.json");
            StylePresets::load(&path).map(|store|(path,store))
        }));
    }
    state.library.as_mut().unwrap().as_mut().map_err(|e|e.clone())
}
fn defaults(revision:&str)->StylePreset {
    let voice=serde_json::json!({"vocalModeInherited":true,"vocalModePreset":""}).as_object().unwrap().clone();
    StylePreset {revision:revision.into(),modes:Default::default(),voice:voice.into_iter().collect(),experiments:None}
}
fn equivalent(a:&StylePreset,b:&StylePreset)->bool {
    fn canonical(p:&StylePreset)->serde_json::Value {
        let mut v=serde_json::Map::from_iter(p.voice.clone());

        if v.get("choirSeatingSeparation").and_then(serde_json::Value::as_f64)
            .is_some_and(|value|value as f32==0.7_f32) {v.remove("choirSeatingSeparation");}
        for key in ["relaxedPronunciation","europeanPronunciation"] {
            if v.get(key).and_then(serde_json::Value::as_str)==Some("default") {v.remove(key);}
        }
        for (key,value) in [
            ("vocalModeInherited",serde_json::json!(true)),("vocalModePreset",serde_json::json!("")),
            ("choirNumStems",serde_json::json!(1)),("choirPartName",serde_json::json!("")),
            ("choirSeatingSeed",serde_json::json!(0)),("choirSeatingFullSize",serde_json::json!(0)),
            ("choirSeatingCenterIndex",serde_json::json!(0))] {
            if v.get(key)==Some(&value) {v.remove(key);}
        }
        v.retain(|key,value|!(key.starts_with("param") || key.starts_with("consonant") || key.starts_with("transpose")) || value.as_f64()!=Some(0.0));
        v.insert("vocalModeParams".into(),serde_json::to_value(&p.modes).unwrap());v.into()
    }
    canonical(a)==canonical(b) && a.experiments==b.experiments
}
pub(super) fn show(app:&mut App,ui:&mut Ui) {
    let Some(voice)=app.voice_selection() else {crate::ui::panels::controls::disabled_field(ui,crate::i18n::t("默认"),true,crate::i18n::t("先选择歌声"));return;};
    let bank=voice.database_id.to_string();let revision=voice.revision.to_string();
    let Some(inventory)=app.voice_inventory() else {crate::ui::panels::controls::disabled_field(ui,crate::i18n::t("默认"),true,crate::i18n::t("歌声正在加载，请稍候"));return;};
    let names=inventory.configuration.as_ref().map(|c|c.vocal_mode_names().to_vec()).unwrap_or_default();
    let Ok((reference,name,mut current))=app.editor.voice_preset(&revision) else {return;};
    current.modes.retain(|mode,_| names.contains(mode));
    let mut state=std::mem::take(&mut app.preset_library);
    let result=(||->Result<(),String> {
        let (_,store)=library(&mut state)?;
        let selected=if name.is_empty() || store.get(&bank,&name).is_some(){name.as_str()}else{""};
        let program=defaults(&revision);let saved=store.get(&bank,selected).unwrap_or(&program);
        let modified=!equivalent(&current,saved);
        let label=format!("{}{}",if selected.is_empty(){crate::i18n::t("默认")}else{selected},if modified{"*"}else{""});
        let mut action=None;
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y=28.0;
            let fill=BUTTON().lerp_to_gamma(MUTED(),0.10);
            ui.visuals_mut().widgets.inactive.bg_fill=fill;
            ui.visuals_mut().widgets.inactive.weak_bg_fill=fill;
            ui.visuals_mut().widgets.open.weak_bg_fill=fill;
            ui.visuals_mut().widgets.inactive.corner_radius=CornerRadius::same(4);
            let opening=!ComboBox::is_open(ui.ctx(),ui.make_persistent_id(IdSalt::new("voice-preset")));
            ComboBox::from_id_salt("voice-preset")
                .icon(|ui,rect,_,_| {
                    let ink=MUTED().lerp_to_gamma(PANEL(),0.30);
                    Icon::ComboDown.paint(ui,Rect::from_center_size(rect.center(),Vec2::splat(9.)),ink);
                })
                .popup_style(eframe::egui::style::StyleModifier::new(|style|{
                    crate::ui::presets::popup_style().apply(style);
                    style.visuals.window_fill=BUTTON().lerp_to_gamma(MUTED(),0.04);
                    style.visuals.override_text_color=Some(TEXT().lerp_to_gamma(Color32::WHITE,0.12));
                    style.visuals.widgets.noninteractive.bg_stroke=Stroke::new(1.,style.visuals.window_fill.lerp_to_gamma(MUTED(),0.18));
                    style.spacing.interact_size.y=26.;
                }))
                .width(ui.available_width()).selected_text(label)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside).show_ui(ui,|ui| {
                    ui.set_min_width(ui.available_width().max(180.0));
                    ui.spacing_mut().item_spacing.y=0.;
                    let width=ui.available_width();
                    let editable=!app.editor.is_editing();
                    let user_preset=store.get(&bank,selected).is_some();
                    for (id,label,enabled) in [(1,"保存",user_preset),(2,"保存为新的预设",true)] {
                        if crate::ui::presets::picker_row(ui,width,crate::i18n::t(label),editable&&enabled,None).clicked(){
                            action=Some((id,selected.to_owned()));
                            ui.close();
                        }
                    }
                    ui.separator();
                    let row=crate::ui::presets::picker_row(ui,width,crate::i18n::t("默认"),editable,Some(selected.is_empty()&&!modified));
                    if opening && editable && selected.is_empty(){row.request_focus();}
                    if row.clicked(){action=Some((3,String::new()));ui.close();}
                    for (label,preset) in store.list(&bank).filter(|(label,_)|!label.is_empty()) {
                        let compatible=preset.validate_for(&revision,&names);
                        ui.horizontal(|ui| {
                            let width=(ui.available_width()-24.0).max(20.0);
                            let response=crate::ui::presets::picker_row(ui,width,label,editable&&compatible.is_ok(),Some(selected==label&&!modified));
                            if opening && editable && compatible.is_ok() && selected==label{response.request_focus();}
                            if response.clicked(){action=Some((3,label.clone()));ui.close();}
                            if let Err(reason)=compatible {response.on_disabled_hover_text(crate::i18n::message(&reason));}
                            if ui.add(IconButton::new(Icon::Close,crate::i18n::t("删除")).size(vec2(20.0,24.0)).icon_size(12.0)).clicked(){action=Some((4,label.clone()));}
                        });
                    }
                    if !selected.is_empty() || !equivalent(&current,&program) {
                        ui.separator();
                        if crate::ui::presets::picker_row(ui,width,crate::i18n::t("重置"),editable,None).clicked(){
                            action=Some((0,String::new()));
                            ui.close();
                        }
                    }
                });
        });
        match action {
            Some((0,_))=>{app.commit_lyric();app.editor.apply_voice_preset(reference,&names,&program,"")?;},
            Some((1,label))=>save(app,&mut state,&bank,&revision,reference,&label,&names)?,
            Some((2,label))=>state.naming=Some(Naming {bank,revision,reference,name:label,focus:true}),
            Some((3,label))=>{
                let preset=library(&mut state)?.1.get(&bank,&label).cloned().unwrap_or(program);
                preset.validate_for(&revision,&names)?;app.commit_lyric();app.editor.apply_voice_preset(reference,&names,&preset,&label)?;
            },
            Some((4,label))=>{let (path,store)=library(&mut state)?;let mut next=store.clone();next.remove(&bank,&label)?;next.save(path)?;*store=next;},
            _=>(),
        }
        Ok(())
    })();
    if let Err(error)=result {
        if state.library.as_ref().is_some_and(Result::is_err) {
            crate::ui::panels::controls::disabled_field(ui,crate::i18n::t("默认"),true,&error);
            if !state.load_error_shown {app.error=Some(error);state.load_error_shown=true;}
        }else {app.error=Some(error);}
    }
    app.preset_library=state;
}
fn save(app:&mut App,state:&mut PresetLibrary,bank:&str,revision:&str,reference:EntityId,name:&str,catalogue:&[String])->Result<(),String> {
    let (selected,_,mut preset)=app.editor.voice_preset(revision)?;
    if reference!=selected {return Err(crate::i18n::t("选中的音符组已经改变").into());}
    preset.modes.retain(|mode,_| catalogue.contains(mode));
    let (path,store)=library(state)?;let mut next=store.clone();next.store(bank,name,preset,catalogue)?;next.save(path)?;*store=next;
    app.editor.name_current_voice_preset(reference,name)?;Ok(())
}
