mod entry;
mod rail;
use crate::ui::theme::*;
use eframe::egui::*;
pub(crate) use rail::{Appearance, Range, rail};

#[derive(Clone)]
struct Drag {
    version: u64,
    value: f64,
    frame: u64,
}

pub(crate) fn preview(ui: &Ui, id: Id, source: f64) -> f64 {
    drag_value(ui, id, source.to_bits()).unwrap_or(source)
}

fn drag_value(ui: &Ui, id: Id, version: u64) -> Option<f64> {
    let frame = ui.ctx().cumulative_frame_nr();
    ui.ctx()
        .data(|d| d.get_temp::<Drag>(id.with("drag")))
        .filter(|d| d.version == version && d.frame + 1 >= frame)
        .map(|d| d.value)
}

pub(crate) struct Change {
    pub value: f64,
    pub reset: bool,
}
pub(crate) struct Output {
    pub response: Response,
    pub change: Option<Change>,
}

pub(crate) struct Slider<'a> {
    id: Id,
    label: &'a str,
    source: f64,
    edit_version: u64,
    range: Range,
    suffix: &'a str,
    appearance: Appearance,
    origin: Option<f64>,
    mixed: bool,
    numeric: bool,
    live: bool,
    formatter: Option<&'a dyn Fn(f64) -> String>,
}
impl<'a> Slider<'a> {
    pub fn new(id: Id, label: &'a str, source: f64, min: f64, max: f64, default: f64) -> Self {
        Self {
            id,
            label,
            source,
            edit_version: source.to_bits(),
            range: Range {
                min,
                max,
                default,
                step: 0.,
                fixed_step_keys: false,
            },
            suffix: "",
            appearance: Appearance::Voice,
            origin: None,
            mixed: false,
            numeric: false,
            live: false,
            formatter: None,
        }
    }
    pub fn step(mut self, step: f64) -> Self {
        self.range.step = step;
        self
    }
    pub fn edit_revision(mut self, revision: u64) -> Self {
        self.edit_version = revision;
        self
    }
    pub fn fixed_step_keys(mut self) -> Self {
        self.range.fixed_step_keys = true;
        self
    }
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }
    pub fn appearance(mut self, appearance: Appearance) -> Self {
        self.appearance = appearance;
        self
    }
    pub fn bipolar(self) -> Self {
        let default=self.range.default;
        self.origin(default)
    }
    pub fn origin(mut self, value:f64) -> Self {
        self.origin=Some(value.clamp(self.range.min,self.range.max));
        self
    }
    pub fn mixed(mut self, enabled:bool) -> Self {
        self.mixed=enabled;
        self
    }
    pub fn numeric(mut self, numeric: bool) -> Self {
        self.numeric = numeric;
        self
    }
    pub fn live(mut self) -> Self {
        self.live = true;
        self
    }
    pub fn format(mut self, format: &'a dyn Fn(f64) -> String) -> Self {
        self.formatter = Some(format);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Output {
        let compact = self.label.is_empty();
        let width = ui.available_width().min(ui.clip_rect().width()).max(1.);
        let font = FontId::proportional(12.);
        let format = |v| self.formatter.map_or_else(|| self.range.text(v), |f| f(v));
        let caption_text = |v| {
            let mut number = format(v);
            if !self.suffix.is_empty() {
                use crate::i18n::{language, Language};
                let compact_unit = matches!(language(), Language::Japanese | Language::SimplifiedChinese
                    | Language::TraditionalChinese | Language::Korean);
                if !compact_unit || self.suffix.starts_with(' ') { number.push(' '); }
                number.push_str(self.suffix.trim_start());
            }
            number
        };
        let value_width = if compact {
            70_f32.min((width - 28.).max(1.))
        } else {
            [self.range.min, self.range.max, self.source].into_iter()
                .map(|v| ui.painter().layout_no_wrap(caption_text(v), font.clone(), MUTED()).size().x + 5.)
                .fold(36_f32, f32::max)
                .min((width - 34.).max(1.))
        };
        let title = (!compact).then(|| ui.painter().layout(
            self.label.into(), font, MUTED(), (width - value_width - 6.).max(1.),
        ));
        let height = title.as_ref().map_or(0., |t| t.size().y.max(18.));
        let (rect, _) = ui.allocate_exact_size(vec2(width, if compact { 28. } else { height + 33. }), Sense::hover());
        let caption = Rect::from_min_size(
            rect.right_top() + vec2(-value_width, if compact { 0. } else { 1. }),
            vec2(value_width, if compact { rect.height() } else { height }),
        );
        let right = if compact { caption.left() - 6. } else { rect.right() };
        let rail_rect = Rect::from_center_size(
            pos2(0.5 * (rect.left() + right), rect.top() + height + 14.),
            vec2((right - rect.left()).max(1.), 22.),
        );
        let mut value = drag_value(ui, self.id, self.edit_version).unwrap_or(self.source);
        let cancel = ui.memory(|m| m.has_focus(self.id.with("rail")))
            && ui.input(|i| i.key_pressed(Key::Escape));
        let mut response = rail(
            ui,
            self.id.with("rail"),
            rail_rect,
            &mut value,
            self.range,
            self.appearance,
            self.origin,
            self.mixed,
        );
        let reset = crate::ui::double_click(&response)
            || response.has_focus() && ui.input(|i| i.key_pressed(Key::Home));
        if cancel {
            value = self.source;
        }
        let mut change = None;
        if ui.is_enabled() && !cancel {
            if response.dragged() {
                let frame = ui.ctx().cumulative_frame_nr();
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        self.id.with("drag"),
                        Drag {
                            version: self.edit_version,
                            value,
                            frame,
                        },
                    )
                });
            }
            if response.drag_stopped()
                || reset
                || response.changed() && !response.dragged()
                || self.live && value != self.source
            {
                change = Some(Change { value, reset });
            }
        }
        if !response.dragged() || cancel {
            ui.ctx()
                .data_mut(|d| d.remove::<Drag>(self.id.with("drag")));
        }
        if let Some(title) = title {
            ui.painter().galley(pos2(rect.left(), caption.center().y - title.size().y * 0.5), title, MUTED());
        }
        let hover = response.hovered() || ui.rect_contains_pointer(
            if compact { caption } else { caption.with_min_x(rect.center().x) }
        );
        if let Some(next) = entry::show(
            ui,
            self.id,
            caption,
            self.label,
            self.edit_version,
            value,
            self.range,
            &caption_text,
            self.mixed && !response.changed() && !response.dragged(),
            self.numeric || compact || hover || response.dragged(),
            hover && !response.dragged(),
        ) {
            change = Some(Change {
                value: next,
                reset: false,
            });
        }
        if change.is_some() {
            response.mark_changed();
        }
        response
            .widget_info(|| WidgetInfo::labeled(WidgetType::Slider, ui.is_enabled(), self.label));
        Output { response, change }
    }
}

pub(crate) fn value<N: emath::Numeric>(
    ui: &mut Ui,
    label: &str,
    value: &mut N,
    min: f64,
    max: f64,
    default: N,
    step: f64,
    suffix: &str,
) -> Response {
    named(ui, label, "", value, min, max, default, step, suffix)
}

pub(crate) fn named<N: emath::Numeric>(
    ui: &mut Ui, key: &str, label: &str, value: &mut N, min: f64, max: f64, default: N, step: f64, suffix: &str,
) -> Response {
    let id = ui.make_persistent_id(key);
    let output = Slider::new(id, label, value.to_f64(), min, max, default.to_f64())
        .step(step)
        .suffix(suffix)
        .live()
        .show(ui);
    if let Some(change) = output.change {
        *value = N::from_f64(change.value);
    }
    output.response
}
