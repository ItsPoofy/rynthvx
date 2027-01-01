use crate::ui::{icons::Icon, theme::*};
use eframe::egui::*;
pub fn show(anchor: &Response, desired: Vec2, contents: impl FnOnce(&mut Ui)) {
    let popup = Popup::menu(anchor);
    let card = popup.get_anchor_rect().unwrap_or(anchor.rect);
    let screen = anchor.ctx.content_rect().shrink(4.0);
    let gap = 8.0;
    let left = card.left() - screen.left() - gap;
    let right = screen.right() - card.right() - gap;
    let below = screen.bottom() - card.bottom() - gap;
    let above = card.top() - screen.top() - gap;
    let (align, width, height) = if left.max(right) >= 216.0 {
        let side = if right >= left { RectAlign::RIGHT_START } else { RectAlign::LEFT_START };
        (side, desired.x.min(left.max(right)), desired.y.min((screen.bottom() - card.top()).max(360.0)))
    } else {
        let side = if below >= above { RectAlign::BOTTOM_START } else { RectAlign::TOP_START };
        (side, desired.x.min(screen.width()), desired.y.min(below.max(above).max(180.0)))
    };
    let frame = frame(&anchor.ctx).fill(palette::tokens().surface);
    let inner = (vec2(width, height.min(screen.height())) - frame.total_margin().sum()).max(vec2(1.0, 1.0));
    popup
        .align(align)
        .align_alternatives(&[])
        .gap(gap)
        .width(width)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(frame)
        .show(|ui| {
            ui.set_width(inner.x);
            ui.set_height(inner.y);
            ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
            if inner.y < 340.0 {
                ScrollArea::vertical().id_salt("compact-picker").show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(360.0);
                    contents(ui);
                });
            } else {
                contents(ui);
            }
        });
}

pub fn start_search(ctx: &Context, id: Id) {
    ctx.data_mut(|data| {
        data.remove::<String>(id);
        data.remove::<String>(id.with("cursor"));
        data.remove::<bool>(id.with("composing"));
        data.insert_temp(id.with("focus"), true);
    });
}

pub struct Search {
    id: Id,
    pub text: String,
    changed: bool,
    opening: bool,
    step: i8,
    enter: bool,
}

impl Search {
    pub fn show(ui: &mut Ui, id: Id, hint: &str) -> Self {
        let (mut text, opening) = ui.data(|d| {
            (
                d.get_temp::<String>(id).unwrap_or_default(),
                d.get_temp::<bool>(id.with("focus")).unwrap_or(false),
            )
        });
        let input = id.with("input");
        if opening {
            ui.memory_mut(|m| m.request_focus(input));
        }
        let composing = ui.data(|d| d.get_temp::<bool>(id.with("composing")).unwrap_or(false));
        let ime = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    Event::Ime(ImeEvent::Preedit { text, .. }) => Some(!text.is_empty()),
                    Event::Ime(ImeEvent::Commit(_)) => Some(false),
                    _ => None,
                })
                .last()
        });
        if let Some(active) = ime {
            ui.data_mut(|d| d.insert_temp(id.with("composing"), active));
        }
        let (step, enter) = if ui.memory(|m| m.has_focus(input)) && !composing && ime.is_none() {
            ui.input_mut(|i| {
                let step = i.consume_key(Modifiers::NONE, Key::ArrowDown) as i8
                    - i.consume_key(Modifiers::NONE, Key::ArrowUp) as i8;
                (step, i.consume_key(Modifiers::NONE, Key::Enter))
            })
        } else {
            (0, false)
        };
        let field = ui.add_sized(
            vec2(ui.available_width(), 28.0),
            TextEdit::singleline(&mut text).id(input).hint_text(hint).vertical_align(Align::Center),
        );
        if opening {
            field.request_focus();
            if !ui.is_sizing_pass() && ui.is_visible() && ui.is_enabled() {
                ui.data_mut(|d| d.remove::<bool>(id.with("focus")));
            }
        }
        if field.changed() {
            ui.data_mut(|d| d.insert_temp(id, text.clone()));
        }
        Self { id, text, changed: field.changed(), opening, step, enter }
    }

    pub fn cursor<'a>(
        &self,
        ui: &Ui,
        filtered: bool,
        enabled: impl Iterator<Item = (&'a str, bool)>,
    ) -> Cursor<'a> {
        let id = self.id.with("cursor");
        let old = ui.data(|d| d.get_temp::<String>(id));
        let reset = self.changed || self.opening || filtered;
        let mut rows = enabled.peekable();
        let mut key = rows.peek().map(|&(k, _)| k);
        let mut previous = None;
        while let Some((row, selected)) = rows.next() {
            let cursor = !reset && old.as_deref() == Some(row);
            if cursor || selected {
                key = Some(match self.step {
                    -1 => previous.unwrap_or(row),
                    1 => rows.peek().map_or(row, |&(k, _)| k),
                    _ => row,
                });
                if cursor {
                    break;
                }
            }
            previous = Some(row);
        }
        if filtered {
            ui.memory_mut(|m| m.request_focus(self.id.with("input")));
        }
        let moved = old.as_deref() != key;
        if moved {
            ui.data_mut(|d| match key {
                Some(k) => {
                    d.insert_temp(id, k.to_owned());
                }
                None => d.remove::<String>(id),
            });
        }
        Cursor { key, reveal: reset || moved || self.step != 0, enter: self.enter }
    }
}

pub struct Cursor<'a> {
    key: Option<&'a str>,
    reveal: bool,
    enter: bool,
}

impl Cursor<'_> {
    pub fn focus(&self, key: &str) -> bool {
        self.key == Some(key)
    }

    pub fn activate(&self, row: &Response, key: &str) -> bool {
        let focus = self.focus(key);
        if focus && self.reveal {
            row.scroll_to_me_animation(None, style::ScrollAnimation::none());
        }
        row.clicked() || (focus && self.enter)
    }
}
pub fn frame(ctx: &Context) -> Frame {
    Frame::popup(&ctx.style_of(Theme::Dark))
        .fill(Color32::from_rgb(61, 59, 64))
        .stroke(Stroke::new(0.8, BUTTON_ACTIVE()))
        .corner_radius(5)
        .inner_margin(4)
}
pub(crate) fn selection_card(
    ui: &mut Ui,
    name: &str,
    hint: Option<&str>,
    tooltip: Option<String>,
    label: &str,
    artwork: impl FnOnce(&Ui, Rect),
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::click());
    ui.painter().rect(
        rect,
        4,
        if response.hovered() { BUTTON_HOVER() } else { BUTTON() },
        Stroke::new(0.5, palette::tokens().divider),
        StrokeKind::Inside,
    );
    let art = Rect::from_min_size(rect.min, Vec2::splat(60.0));
    artwork(ui, art);
    let label_rect = Rect::from_min_max(pos2(art.right() + 8.0, rect.top()), rect.max - vec2(26.0, 0.0));
    let painter = ui.painter().with_clip_rect(label_rect.intersect(ui.clip_rect()));
    painter.text(
        label_rect.left_center() - vec2(0.0, if hint.is_some() { 9.0 } else { 0.0 }),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(13.0),
        TEXT(),
    );
    if let Some(hint) = hint {
        painter.text(
            label_rect.left_center() + vec2(0.0, 12.0),
            Align2::LEFT_CENTER,
            hint,
            FontId::proportional(10.5),
            MUTED(),
        );
    }
    Icon::ComboDown.paint(
        ui,
        Rect::from_center_size(rect.right_center() - vec2(16.0, 0.0), Vec2::splat(12.0)),
        MUTED(),
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    let response = if let Some(tooltip) = tooltip { response.on_hover_text(tooltip) } else { response };
    response.on_hover_cursor(CursorIcon::Default)
}

pub fn card(ui: &mut Ui, selected: bool, focused: bool, enabled: bool) -> (Response, Rect, Rect) {
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), 76.),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    if selected || (enabled && response.hovered()) {
        ui.painter().rect_filled(rect, 5, if selected { BUTTON_HOVER() } else { BUTTON() });
    }
    if focused && !selected {
        ui.painter().rect_stroke(rect, 5, Stroke::new(1.0, BUTTON_HOVER()), StrokeKind::Inside);
    }
    let art = Rect::from_min_size(rect.min + vec2(8., 6.), Vec2::splat(64.));
    let content = Rect::from_min_max(pos2(art.right() + 12., rect.top() + 7.), rect.max - vec2(6., 4.));
    (response, art, content)
}

pub fn row_text(ui: &Ui, bounds: Rect, lines: [&str; 3], enabled: bool) -> [bool; 3] {
    let paint = ui.painter().with_clip_rect(bounds.intersect(ui.clip_rect()));
    let fonts = [section_title_font(), FontId::proportional(12.0), FontId::proportional(11.5)];
    let mut elided = [false; 3];
    for (index, (label, font)) in lines.into_iter().zip(fonts).enumerate() {
        if label.is_empty() {
            continue;
        }
        let color = if index == 0 && enabled { TEXT() } else { MUTED() };
        let mut job = text::LayoutJob::simple_singleline(label.to_owned(), font, color);
        job.wrap = text::TextWrapping::truncate_at_width(bounds.width().max(1.0));
        let galley = paint.layout_job(job);
        elided[index] = galley.elided;
        paint.galley(bounds.min + vec2(0.0, [0.0, 23.0, 44.0][index]), galley, color);
    }
    elided
}
pub fn header(ui: &mut Ui, title: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
    ui.painter().text(
        rect.left_center() + vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        title,
        section_title_font(),
        TEXT(),
    );
    let origin = rect.right_center() - vec2(24.0, 7.0);
    for row in 0..3 {
        let p = origin + vec2(0.0, row as f32 * 5.0);
        ui.painter().rect_filled(Rect::from_min_size(p, vec2(5.0, 4.0)), 0, ICON_TOOL());
        ui.painter().rect_filled(Rect::from_min_size(p + vec2(7.0, 0.0), vec2(9.0, 2.0)), 0, ICON_TOOL());
    }
}

pub fn menu_row(ui: &mut Ui, label: &str, icon: Option<Icon>, enabled: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), 32.0),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    if enabled && response.hovered() {
        ui.painter().rect_filled(rect, 3, BUTTON_HOVER());
    }
    let mut x = rect.left() + 8.0;
    if let Some(icon) = icon {
        icon.paint(ui, Rect::from_center_size(pos2(x + 10.0, rect.center().y), Vec2::splat(20.0)), TEXT());
        x += 28.0;
    }
    ui.painter().text(
        pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        if enabled { TEXT() } else { MUTED() },
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    response.on_hover_cursor(CursorIcon::Default)
}

pub fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, BUTTON_ACTIVE()));
}
