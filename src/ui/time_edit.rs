use crate::{app::App, editor::Editor, model::TimeAxis, ui::theme::*};
use eframe::egui::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Meter(i32),
    Tempo(i64),
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Value,
    Denominator,
}

pub struct TimeEdit {
    target: Target,
    adding: bool,
    value: String,
    denominator: String,
    focus: Option<Field>,
    error: Option<String>,
}
impl TimeEdit {
    pub fn new(target: Target, time: &TimeAxis) -> Self {
        let adding = match target {
            Target::Meter(index) => !time.meter.iter().any(|m| m.index == index),
            Target::Tempo(position) => !time.tempo.iter().any(|t| t.position == position),
        };
        let (value, denominator) = match target {
            Target::Meter(index) => {
                let meter = time.meter_at(index);
                (meter.numerator.to_string(), meter.denominator)
            }
            Target::Tempo(position) => (time.bpm_at(position).to_string(), 4),
        };
        Self {
            target,
            adding,
            value,
            denominator: denominator.to_string(),
            focus: Some(Field::Value),
            error: None,
        }
    }

    fn commit(&self, editor: &mut Editor) -> Result<(), (Field, String)> {
        match self.target {
            Target::Tempo(position) => {
                let bpm = self
                    .value
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| (Field::Value, crate::i18n::t("请输入有效的 BPM 数值").into()))?;
                editor.set_tempo(position, bpm).map_err(|e| (Field::Value, e))
            }
            Target::Meter(index) => {
                let numerator = self
                    .value
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| (Field::Value, crate::i18n::t("拍号分子须为 1–64 的整数").into()))?;
                let denominator = self.denominator.trim().parse::<u32>().map_err(|_| {
                    (
                        Field::Denominator,
                        crate::i18n::t("拍号分子须为 1–64，分母须为 1、2、4、8、16、32 或 64").into(),
                    )
                })?;
                editor.set_meter(index, numerator, denominator).map_err(|e| {
                    (if (1..=64).contains(&numerator) { Field::Denominator } else { Field::Value }, e)
                })
            }
        }
    }
}

pub fn open(app: &mut App, target: Target) {
    super::tempo_input::finish(app);
    app.commit_lyric();
    app.time_edit = Some(TimeEdit::new(target, &app.editor.project.time));
}

fn number(ui: &mut Ui, rect: Rect, value: &mut String, id: &str) -> Response {
    let mut field = super::child(ui, rect, id);
    field.visuals_mut().extreme_bg_color = PANEL().lerp_to_gamma(BUTTON_HOVER(), 0.16);
    field.visuals_mut().widgets.inactive.corner_radius = CornerRadius::same(4);
    field.add_sized(
        rect.size(),
        crate::ui::number_editor(value)
            .id(Id::new(id))
            .font(FontId::proportional(13.0))
            .horizontal_align(Align::Center)
            .vertical_align(Align::Center)
            .margin(vec2(6.0, 0.0))
            .char_limit(32),
    )
}

pub fn show(app: &mut App, ctx: &Context) {
    let Some(mut edit) = app.time_edit.take() else {
        return;
    };
    let mut submit = false;
    let mut cancel = false;
    let meter = matches!(edit.target, Target::Meter(_));
    let width = (ctx.content_rect().width() - 16.0).clamp(1.0, 360.0);
    let modal = Modal::new(Id::new("time-event-editor"))
        .frame(
            Frame::NONE
                .fill(palette::tokens().surface.lerp_to_gamma(BUTTON_HOVER(), 0.10))
                .corner_radius(4),
        )
        .backdrop_color(Color32::TRANSPARENT)
        .show(ctx, |ui| {
            ui.set_width(width);
            let pad = (width / 6.0).min(24.0);
            let error = edit.error.as_ref().map(|error| {
                ui.painter().layout(
                    crate::i18n::message(error),
                    FontId::proportional(12.0),
                    ui.visuals().error_fg_color,
                    (width - 2.0 * pad).max(1.0),
                )
            });
            let extra = error.as_ref().map_or(0.0, |text| text.size().y + 12.0);
            let instruction_height = if edit.adding { 34.0 } else { 0.0 };
            let height = if meter { 258.0 } else { 194.0 } + extra + instruction_height;
            let visible = (ctx.content_rect().height() - 16.0).clamp(1.0, height);
            ScrollArea::vertical()
                .id_salt("time-event-scroll")
                .max_height(visible)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                    ui.painter().rect_stroke(
                        rect,
                        4,
                        Stroke::new(0.5, palette::tokens().divider),
                        StrokeKind::Inside,
                    );
                    let x = rect.left() + pad;
                    let w = (rect.width() - 2.0 * pad).max(1.0);
                    let title = if meter {
                        crate::i18n::t("编辑拍号")
                    } else {
                        crate::i18n::t("编辑曲速标记")
                    };
                    ui.painter().text(
                        pos2(x, rect.top() + 34.0),
                        Align2::LEFT_CENTER,
                        title,
                        FontId::new(16.0, FontFamily::Name("SectionTitle".into())),
                        TEXT(),
                    );
                    let draw_label = |ui: &Ui, label: &str, y: f32| {
                        ui.painter().text(
                            pos2(x, rect.top() + y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(12.0),
                            MUTED(),
                        );
                    };
                    let field_at = |dy| {
                        Rect::from_min_size(pos2(x, rect.top() + dy + instruction_height), vec2(w, 28.0))
                    };
                    if edit.adding {
                        let instruction = if meter {
                            "A time signature will be added."
                        } else {
                            "A tempo marker will be added."
                        };
                        draw_label(ui, crate::i18n::t(instruction), 66.0);
                    }
                    draw_label(
                        ui,
                        if meter { crate::i18n::t("分子") } else { "BPM" },
                        66.0 + instruction_height,
                    );
                    let first = number(ui, field_at(81.5), &mut edit.value, "time-event-value");
                    if edit.focus == Some(Field::Value) {
                        first.request_focus();
                        edit.focus = None;
                    }
                    let mut changed = first.changed();
                    let mut entered = first.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if meter {
                        draw_label(ui, crate::i18n::t("分母"), 130.0 + instruction_height);
                        let second =
                            number(ui, field_at(145.5), &mut edit.denominator, "time-event-denominator");
                        if edit.focus == Some(Field::Denominator) {
                            second.request_focus();
                            edit.focus = None;
                        }
                        changed |= second.changed();
                        entered |= second.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    }
                    if changed {
                        edit.error = None;
                    }
                    if let Some(text) = error {
                        ui.painter().galley(
                            pos2(x, rect.bottom() - 56.0 - extra),
                            text,
                            ui.visuals().error_fg_color,
                        );
                    }
                    let buttons = Rect::from_min_size(pos2(x, rect.bottom() - 56.0), vec2(w, 32.0));
                    let mut row = super::child(ui, buttons, "time-event-actions");
                    let (apply, dismiss) = super::prompt::confirm_row(&mut row, true, true);
                    submit = entered || apply;
                    cancel = dismiss;
                });
        });
    cancel |= modal.is_top_modal
        && !modal.any_popup_open
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    if cancel {
        return;
    }
    if submit {
        match edit.commit(&mut app.editor) {
            Ok(()) => return,
            Err((field, error)) => {
                edit.error = Some(error);
                edit.focus = Some(field);
            }
        }
    }
    app.time_edit = Some(edit);
}
