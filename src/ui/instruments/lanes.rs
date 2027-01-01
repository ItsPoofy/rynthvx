use crate::{app::App, model::Parameter, ui::{state::Lane, icons::Icon}};
use eframe::egui::*;
use serde::{Serialize,Deserialize};

#[derive(Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
pub enum Kind { Dynamics, Vibrato, Gain, Noise }
impl Kind {
    const ALL:[Self;4]=[Self::Dynamics,Self::Vibrato,Self::Gain,Self::Noise];
    pub fn label(self)->&'static str {crate::i18n::t(match self {
        Self::Dynamics=>"Dynamics",Self::Vibrato=>"Vibrato",Self::Gain=>"Gain",Self::Noise=>"Noise",
    })}
    fn parameter(self)->Option<Parameter> {match self {
        Self::Vibrato=>Some(Parameter::Vibrato),Self::Gain=>Some(Parameter::Loudness),
        Self::Noise=>Some(Parameter::Breathiness),Self::Dynamics=>None,
    }}
}
#[derive(Clone,Serialize,Deserialize)]
pub struct InstrumentLanes {
    pub open:Vec<Kind>,
    pub active:Option<Kind>,
    pub curve:Lane,
}
impl Default for InstrumentLanes {
    fn default()->Self {Self {open:Kind::ALL.to_vec(),active:Some(Kind::Dynamics),
        curve:Lane {foreground:Parameter::Loudness,background:Parameter::Loudness,visible:false,..Lane::new()}}}
}
impl InstrumentLanes {
    pub fn valid(&self)->bool {
        self.open.len()<=4 && self.open.iter().enumerate().all(|(i,k)|!self.open[..i].contains(k))
            && self.active.is_none_or(|k|self.open.contains(&k))
            && self.curve.height.is_finite()&&(64.0..=600.0).contains(&self.curve.height)
            && self.curve.zoom.is_finite()&&(50.0..=200.0).contains(&self.curve.zoom)
    }
    fn select(&mut self,kind:Option<Kind>) {
        self.active=kind;
        self.curve.visible=kind.and_then(Kind::parameter).is_some();
        if let Some(p)=kind.and_then(Kind::parameter) {self.curve.foreground=p.clone();self.curve.background=p;}
    }
}
pub fn tabs(app:&mut App,ui:&mut Ui) {
    ui.style_mut().always_scroll_the_only_direction=true;
    let mut choice=None;
    let mut replace=None;
    let mut close=None;
    ui.spacing_mut().interact_size.y=ui.available_height().min(40.);
    ScrollArea::horizontal().id_salt("instrument-lane-tabs").show(ui,|ui|ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x=0.0;
        for &kind in &app.view.instrument_lanes.open {
            let active=app.view.instrument_lanes.active==Some(kind);
            let icon=if kind==Kind::Dynamics {Icon::Dynamics}else{Icon::InstrumentAutomation};
            let response=crate::ui::lane_tabs::instrument_tab(ui, icon, kind.label(), active);
            if response.clicked() || response.drag_started_by(PointerButton::Primary){choice=Some(if active {None}else{Some(kind)});}
            crate::ui::chrome::context_menu(&response, |ui| {
                ui.set_width(129.);
                if kind!=Kind::Dynamics {
                    if let Some(next)=options(ui,&app.view.instrument_lanes.open,Some(kind)) {
                        replace=Some((kind,next));
                    }
                    ui.separator();
                }
                if ui.button(crate::i18n::t("Remove lane")).clicked() {
                    close=Some(kind);ui.close();
                }
            });
        }
        if app.view.instrument_lanes.open.len()<Kind::ALL.len() {
            let button=ui.add(crate::ui::icons::IconButton::new(Icon::Plus,crate::i18n::t("新增参数区域"))
                .size(vec2(32.,30.)).icon_size(15.));
            Popup::menu(&button).style(crate::ui::chrome::menu_style).width(129.).show(|ui|{
                if let Some(kind)=options(ui,&app.view.instrument_lanes.open,None) {
                    app.view.instrument_lanes.open.push(kind);
                    choice=Some(Some(kind));
                }
            });
        }
    }));
    if let Some((old,next))=replace && let Some(k)=app.view.instrument_lanes.open.iter_mut().find(|k|**k==old) {
        *k=next;
        choice=Some(Some(next));
    }
    if let Some(kind)=close {
        app.view.instrument_lanes.open.retain(|k|*k!=kind);
        if app.view.instrument_lanes.active==Some(kind) {choice=Some(None);}
    }
    if let Some(choice)=choice {
        crate::ui::lanes::switch_instrument_lane(app);
        app.view.instrument_lanes.select(choice);
        if choice.is_some() {crate::ui::lane_tabs::reveal_lane(ui,None);}
    }
}

fn options(ui:&mut Ui,open:&[Kind],current:Option<Kind>)->Option<Kind>{
    ui.set_min_width(118.);
    let mut selected=None;
    for kind in Kind::ALL {
        if kind==Kind::Dynamics && (open.contains(&kind)||current.is_some()) {continue;}
        let checked=current==Some(kind);
        let enabled=checked || !open.contains(&kind);
        let row=ui.add_enabled_ui(enabled,|ui|crate::ui::choice_row(ui,kind.label(),checked)).inner;
        if row.clicked() {
            if !checked {selected=Some(kind);}
            ui.close();
        }
    }
    selected
}

pub fn show(app:&mut App,ui:&mut Ui) {
    app.view.instrument_lanes.select(app.view.instrument_lanes.active);
    match app.view.instrument_lanes.active {
        Some(Kind::Dynamics)=>super::dynamics::show(app,ui),
        Some(Kind::Vibrato|Kind::Gain|Kind::Noise)=>{
            let id=app.view.instrument_lanes.curve.id;
            crate::ui::lanes::show(app,ui,id);
        },
        None=>{},
    }
}
