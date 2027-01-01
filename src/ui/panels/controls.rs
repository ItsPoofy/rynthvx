use crate::ui::{icons::Icon, theme::*};
use eframe::egui::*;

pub(crate) fn constrain(ui: &mut Ui) {
    let mut clip = ui.clip_rect();
    clip.min.x = clip.left().max(ui.max_rect().left());
    clip.max.x = clip.right().min(ui.max_rect().right());
    let width = ui.available_width().min(clip.width()).max(1.);
    ui.set_clip_rect(clip);
    ui.set_width(width);
    ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
    ui.spacing_mut().combo_width = width;
    ui.spacing_mut().text_edit_width = width;
}

pub(crate) fn padded(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    Frame::new().inner_margin(16).show(ui, |ui| {
        constrain(ui);
        ui.spacing_mut().item_spacing.y = 12.0;
        content(ui);
    });
}

pub(crate) fn section(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui)) {
    section_with_action(ui,title,None,content)
}

pub(crate) fn section_with_action(ui:&mut Ui,title:&str,action:Option<fn(&mut Ui)>,content:impl FnOnce(&mut Ui)) {
    section_body(ui,title,action,23,content)
}

pub(super) fn section_body(ui:&mut Ui,title:&str,action:Option<fn(&mut Ui)>,bottom:i8,content:impl FnOnce(&mut Ui)) {
    let id=ui.make_persistent_id(("section",title));
    let mut state=collapsing_header::CollapsingState::load_with_default_open(ui.ctx(),id,true);
    let width = ui.available_width().min(ui.clip_rect().width());
    let padding = if action.is_some() { 96. } else { 56. };
    let text = ui.painter().layout(title.into(), section_title_font(), TEXT(), (width - padding).max(1.));
    let (rect, _) = ui.allocate_exact_size(vec2(width, (text.size().y + 12.).max(39.)), Sense::hover());
    ui.painter().hline(rect.x_range(),rect.top()+0.5,Stroke::new(1.,EDGE()));
    let mut button=rect;
    if let Some(action)=action {
        let menu=Rect::from_center_size(rect.right_center()-vec2(34.,0.),vec2(32.,24.));
        button.max.x=menu.left()-3.;
        action(&mut crate::ui::child(ui,menu,id.with("action")));
    }
    let response=ui.interact(button,id.with("toggle"),Sense::click());
    response.widget_info(||WidgetInfo::selected(WidgetType::Button,ui.is_enabled(),state.is_open(),title));
    if response.clicked(){ state.toggle(ui); }
    let label=button.left_center()+vec2(38.,0.);
    let arrow=if state.is_open(){Icon::ComboDown}else{Icon::ChevronRight};
    arrow.paint(ui,Rect::from_center_size(button.left_center()+vec2(24.,0.),Vec2::splat(11.)),
        if response.hovered(){TEXT()}else{MUTED()});
    ui.painter().galley(label - vec2(0., text.size().y * 0.5), text, TEXT());
    state.show_body_unindented(ui,|ui| {
        Frame::new().inner_margin(Margin{left:18,right:18,top:0,bottom}).show(ui,|ui|{
            constrain(ui);
            ui.spacing_mut().item_spacing.y=8.;
            content(ui);
        });
    });
}

pub(crate) fn field(ui: &mut Ui, text: &mut String) -> Response {
    ui.add_sized(
        vec2(ui.available_width(), 28.0),
        crate::ui::text_field(text)
            .background_color(BORDER()),
    )
}

pub(super) fn pair(ui: &mut Ui, content: impl FnOnce(&mut Ui, f32)) {
    let width = ((ui.available_width() - ui.spacing().item_spacing.x) * 0.5).max(1.0);
    ui.horizontal(|ui| content(ui, width));
}

pub(super) fn error(ui: &mut Ui, message: &str) {
    ui.colored_label(
        Color32::from_rgb(218, 142, 126),
        crate::i18n::message(message),
    );
}

pub(super) fn combo<T: PartialEq + Clone>(
    ui: &mut Ui,
    id: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    let label = options
        .iter()
        .find(|(v, _)| v == value)
        .map_or(crate::i18n::t("未支持的值"), |(_, label)| *label);
    ComboBox::from_id_salt(id).icon(chevron)
        .width(ui.available_width())
        .selected_text(label)
        .show_ui(ui, |ui| {
            for (v, label) in options {
                ui.selectable_value(value, v.clone(), *label);
            }
        });
}

const CONTROL_FILL: Color32 = Color32::from_rgb(58, 56, 59);

pub(crate) fn disabled_field(ui: &mut Ui, value: &str, dropdown: bool, reason: &str) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    ui.painter().rect(
        rect,
        4,
        CONTROL_FILL,
        Stroke::new(0.6, BUTTON()),
        StrokeKind::Inside,
    );
    let text_rect = Rect::from_min_max(
        rect.min + vec2(8.0, 0.0),
        rect.max - vec2(if dropdown { 24.0 } else { 8.0 }, 0.0),
    );
    ui.painter()
        .with_clip_rect(text_rect.intersect(ui.clip_rect()))
        .text(
            text_rect.left_center(),
            Align2::LEFT_CENTER,
            value,
            FontId::proportional(12.0),
            TEXT(),
        );
    if dropdown {
        Icon::ComboDown.paint(
            ui,
            Rect::from_center_size(rect.right_center() - vec2(17.0, 0.0), Vec2::splat(12.0)),
            MUTED(),
        );
    }
    response.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, false, value));
    response
        .on_hover_cursor(CursorIcon::NotAllowed)
        .on_hover_text(crate::i18n::message(reason));
}

pub(crate) fn chevron(ui:&eframe::egui::Ui, rect:eframe::egui::Rect,
    visuals:&eframe::egui::style::WidgetVisuals, _open:bool)
{
    crate::ui::icons::Icon::ComboDown.paint(ui,rect,visuals.fg_stroke.color);
}
