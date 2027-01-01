use super::theme::*;
use eframe::egui::*;

#[derive(Clone, Copy)]
pub enum Choice {
    Cancel,
    Discard,
    Save,
}

pub(crate) fn form_frame() -> Frame {
    Frame::new().fill(Color32::from_rgb(61, 59, 64)).corner_radius(4).inner_margin(24)
}

pub(super) fn action_button(
    ui: &mut Ui,
    button: Button<'_>,
    size: Vec2,
    enabled: bool,
    fill: Color32,
) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for (visuals, color) in [
            (&mut widgets.inactive, fill),
            (&mut widgets.hovered, fill.lerp_to_gamma(Color32::WHITE, 0.16)),
            (&mut widgets.active, fill.lerp_to_gamma(Color32::BLACK, 0.16)),
        ] {
            visuals.bg_fill = color;
            visuals.weak_bg_fill = color;
        }
        if !enabled {
            ui.disable();
        }
        ui.add_sized(size, button)
    }).inner
}

pub(super) fn confirm_row(ui:&mut Ui,enabled:bool,stretch:bool)->(bool,bool) {
    let width=((ui.available_width()-8.)/2.).max(40.);
    let size=vec2(if stretch{width}else{width.min(100.)},32.);
    ui.horizontal(|ui|{
        ui.spacing_mut().item_spacing.x=8.;
        ui.add_space((ui.available_width()-size.x*2.-8.).max(0.));
        let cancel=ui.add_sized(size,Button::new(crate::i18n::t("取消")).corner_radius(4)).clicked();
        let ink=accent(ui);
        let ok=Button::new(RichText::new(crate::i18n::t("确定")).color(CANVAS())).corner_radius(4);
        let apply=action_button(ui,ok,size,enabled,ink).clicked();
        (apply,cancel)
    }).inner
}

pub fn preset_name(ctx:&Context,id:&str,text:&mut String,focus:&mut bool)->Option<bool> {
    let mut answer=None;
    let response=Modal::new(Id::new(id))
        .frame(form_frame())
        .show(ctx,|ui|{
            ui.set_width(340.);ui.spacing_mut().item_spacing.y=12.;
            ui.label(RichText::new(crate::i18n::t("保存为新的预设")).font(section_title_font()));
            ui.label(crate::i18n::t("预设名称"));
            let input=ui.add_sized(vec2(ui.available_width(),28.),crate::ui::text_field(text));
            if *focus {
                input.request_focus();
                if let Some(mut state)=TextEdit::load_state(ctx,input.id){
                    state.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0),text::CCursor::new(text.chars().count()))));
                    state.store(ctx,input.id);
                }
                *focus=false;
            }
            ui.add_space(8.);
            let valid=!text.trim().is_empty()&&!text.chars().any(char::is_control);
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                let accent = accent(ui);
                let confirm = Button::new(RichText::new(crate::i18n::t("确定")).color(CANVAS())).corner_radius(4);
                if action_button(ui, confirm, vec2(80., 28.), valid, accent).clicked(){answer=Some(true);}
                if ui.add_sized(vec2(80.,28.),Button::new(crate::i18n::t("取消"))).clicked(){answer=Some(false);}
            });
            if valid&&ui.input(|i|i.key_pressed(Key::Enter)){answer=Some(true);}
        });
    if (response.is_top_modal && !response.any_popup_open && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))&&answer.is_none(){answer=Some(false);}
    answer
}

pub fn unsaved(ctx: &Context, title: &str) -> Option<Choice> {
    choices(
        ctx,
        "unsaved",
        title,
        crate::i18n::t("Unsaved Project Prompt"),
        [
            crate::i18n::t("Unsaved Project Cancel"),
            crate::i18n::t("Unsaved Project Discard"),
            crate::i18n::t("Unsaved Project Save"),
        ],
        false,
    )
    .map(|i| [Choice::Cancel, Choice::Discard, Choice::Save][i])
}

#[derive(Clone, Copy)]
pub enum ImportChoice {
    Cancel,
    NewProject,
    NewTracks,
}

pub fn project_import(ctx: &Context) -> Option<ImportChoice> {
    use crate::i18n::t;
    let labels = if palette::tokens().instrument {
        ["Project Import Cancel", "Instrument Import New Project", "Instrument Import New Tracks"]
    } else {
        ["Project Import Cancel", "Project Import New Project", "Project Import New Tracks"]
    };
    let labels = labels.map(|label| t(label).to_uppercase());
    choices(
        ctx,
        "project-import",
        t("Project Import Title"),
        t(if palette::tokens().instrument { "Instrument Import Prompt" } else { "Project Import Prompt" }),
        labels.each_ref().map(String::as_str),
        true,
    )
    .map(|i| [ImportChoice::Cancel, ImportChoice::NewProject, ImportChoice::NewTracks][i])
}

fn choices(
    ctx: &Context,
    id: &str,
    title: &str,
    message: &str,
    labels: [&str; 3],
    import: bool,
) -> Option<usize> {
    let instrument = palette::tokens().instrument;
    let mut choice = None;
    let response = Modal::new(Id::new(id))
        .frame(modal_frame(instrument))
        .show(ctx, |ui| {
            let font = FontId::new(13.0, FontFamily::Name("SectionTitle".into()));
            let japanese_import = import && crate::i18n::language() == crate::i18n::Language::Japanese;
            let widths = if import && (instrument || japanese_import) { [75., 150., 100.] } else { [100.; 3] };
            let width = 420.;
            let left = if instrument { 24.0 } else { 64.0 };
            let text = ui.painter().layout(message.into(), FontId::proportional(12.0), MUTED(), width - left - 24.0);
            let minimum = if instrument && crate::i18n::language() == crate::i18n::Language::English {169.} else {172.};
            let height = if import {
                (minimum + 18. * text.rows.len().saturating_sub(1) as f32)
                    .max(if japanese_import { 190. } else { minimum })
            } else {
                (text.size().y + 130.).max(minimum)
            };
            let (r, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            if !instrument {
                paint_rail(ui, r, "?", Color32::from_rgb(49, 70, 72), Color32::from_rgb(44, 157, 166));
            }
            let p = ui.painter();
            p.text(r.min + vec2(left, 35.0), Align2::LEFT_CENTER, title, FontId::new(17.0, section_title_font().family), TEXT());
            p.galley(r.min + vec2(left, 62.0), text, MUTED());
            let mut x = r.right() - 24.0 - widths.iter().sum::<f32>() - 16.0;
            for (i, label) in labels.into_iter().enumerate() {
                let rect = Rect::from_min_size(pos2(x, r.bottom() - 56.0), vec2(widths[i], 32.0));
                x += widths[i] + 8.0;
                let mut button = super::child(ui, rect, (id, "choice", i));
                button.spacing_mut().button_padding.x = 4.;
                let accent = i == 2 || import && i == 1;
                let color = if accent && !instrument { Color32::from_rgb(30, 30, 30) }
                    else if !import && (i == 1 || i == 0 && matches!(crate::i18n::language(),
                        crate::i18n::Language::Spanish | crate::i18n::Language::Portuguese)) { Color32::from_rgb(255, 91, 38) }
                    else { TEXT() };
                let fill = if accent { modal_accent(&button, instrument) } else { modal_button(instrument) };
                let available = rect.width() - 2.0 * button.spacing().button_padding.x;
                let painter = button.painter();
                let mut face = font.clone();
                let mut text = painter.layout_no_wrap(label.into(), face.clone(), color);
                while text.size().x > available {
                    face.size *= (available - 0.5) / text.size().x;
                    text = painter.layout_no_wrap(label.into(), face.clone(), color);
                }
                let action = Button::new(WidgetText::Galley(text)).corner_radius(4);
                if action_button(&mut button, action, rect.size(), true, fill).clicked() {
                    choice = Some(i);
                }
            }
        });
    if response.is_top_modal && !response.any_popup_open && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        choice = Some(0);
    }
    choice
}
pub(super) fn modal_frame(instrument: bool) -> Frame {
    Frame::NONE
        .fill(if instrument { Color32::from_rgb(57, 57, 61) } else { Color32::from_rgb(63, 60, 64) })
        .corner_radius(4)
        .stroke(Stroke::new(0.5, if instrument { Color32::from_rgb(86, 86, 89) } else { Color32::from_rgb(91, 89, 92) }))
}

pub(super) fn modal_button(instrument: bool) -> Color32 {
    if instrument { Color32::from_rgb(67, 67, 70) } else { Color32::from_rgb(73, 73, 77) }
}

pub(super) fn modal_accent(ui: &Ui, instrument: bool) -> Color32 {
    let color = accent(ui);
    if instrument && color == Color32::from_rgb(72, 156, 229) {
        Color32::from_rgb(0, 165, 242)
    } else if !instrument && color == Color32::from_rgb(125, 178, 53) {
        Color32::from_rgb(114, 209, 30)
    } else { color }
}

fn paint_rail(ui: &Ui, rect: Rect, glyph: &str, background: Color32, ink: Color32) {
    let strip = Rect::from_min_size(rect.min, vec2(40.0, rect.height()));
    ui.painter().rect_filled(strip, CornerRadius { nw: 4, ne: 0, sw: 4, se: 0 }, background);
    ui.painter().text(strip.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(29.0), ink);
}

pub fn error(ctx: &Context, message: &str) -> bool {
    alert(ctx, crate::i18n::t("操作未完成"), message, true)
}

pub fn notice(ctx: &Context, title: &str, message: &str) -> bool {
    alert(ctx, title, message, false)
}

fn alert(ctx: &Context, title: &str, message: &str, error: bool) -> bool {
    let message = crate::i18n::message(message);
    let instrument = palette::tokens().instrument;
    let mut accepted = false;
    let response = Modal::new(Id::new("error"))
        .frame(modal_frame(instrument))
        .show(ctx, |ui| {
            let left = if error { 64. } else { 24. };
            let mut layout = text::LayoutJob::default();
            layout.wrap.max_width = 420. - left - 24.;
            layout.append(&message, 0., TextFormat {
                font_id: FontId::proportional(12.),
                color: MUTED(),
                line_height: Some(18.),
                ..Default::default()
            });
            let body = ui.painter().layout_job(layout);
            let height = 154. + (body.rows.len().max(1) as f32) * 18.;
            let (r, _) = ui.allocate_exact_size(vec2(420., height), Sense::hover());
            if error {
                paint_rail(ui, r, "!", Color32::from_rgb(115, 66, 49), Color32::from_rgb(255, 91, 38));
            }
            ui.painter().text(r.min + vec2(left, 35.), Align2::LEFT_CENTER, title,
                FontId::new(17., section_title_font().family), TEXT());
            ui.painter().galley(r.min + vec2(left, 62.), body, MUTED());
            let rect = Rect::from_min_size(pos2(r.right() - 124., r.bottom() - 56.), vec2(100., 32.));
            let mut button = super::child(ui, rect, "error-acknowledgement");
            let ink = if instrument { TEXT() } else { CANVAS() };
            let action = Button::new(RichText::new(crate::i18n::t("确定").to_uppercase())
                .font(FontId::new(13., section_title_font().family)).color(ink)).corner_radius(4);
            let fill = modal_accent(&button, instrument);
            accepted = action_button(&mut button, action, rect.size(), true, fill).clicked();
        });
    accepted || (response.is_top_modal && !response.any_popup_open && ctx.input_mut(|i| {
        i.consume_key(Modifiers::NONE, Key::Escape) || i.consume_key(Modifiers::NONE, Key::Enter)
    }))
}
