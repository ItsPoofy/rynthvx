use crate::ui::{icons::Icon, theme::*};
use eframe::egui::*;

#[derive(Clone, Copy)]
pub(super) struct Style {
    pub instrument: bool,
    pub tile: f32,
}
#[derive(Clone, Copy)]
pub(super) enum Display {
    Meter,
    Tempo,
    Time,
}

fn corners(left: bool, right: bool) -> CornerRadius {
    let a = if left { 4 } else { 0 };
    let b = if right { 4 } else { 0 };
    CornerRadius { nw: a, sw: a, ne: b, se: b }
}

impl Style {
    fn block(self, ui: &Ui, r: Rect, radius: CornerRadius, response: &Response, active: bool) {
        let fill = if self.instrument && active {
            Color32::from_gray(164)
        } else if response.is_pointer_button_down_on() {
            BUTTON_ACTIVE()
        } else if response.hovered() {
            BUTTON_HOVER()
        } else if self.instrument {
            palette::tokens().inspector
        } else {
            PANEL()
        };
        ui.painter().rect_filled(r, radius, fill);
        if self.instrument || response.has_focus() {
            ui.painter().rect_stroke(
                r,
                radius,
                Stroke::new(0.5, if response.has_focus() { MUTED() } else { BORDER() }),
                StrokeKind::Inside,
            );
        }
    }

    fn ink(self, ui: &Ui, active: bool) -> Color32 {
        if self.instrument {
            if active { PANEL() } else { ICON_TOOL() }
        } else if active {
            accent(ui)
        } else {
            MUTED().lerp_to_gamma(BACKGROUND(), 0.19)
        }
    }

    pub fn control(
        self,
        ui: &mut Ui,
        icon: Icon,
        command: crate::ui::shortcuts::Command,
        prefs: &crate::ui::settings::Preferences,
        index: u8,
        active: bool,
        enabled: bool,
    ) -> Response {
        let label = command.label(self.instrument);
        let history = index >= 6;
        let size = if history { 31. } else { self.tile };
        let (r, response) =
            ui.allocate_exact_size(vec2(size, 32.), if enabled { Sense::click() } else { Sense::hover() });
        response.widget_info(|| WidgetInfo::selected(WidgetType::Button, enabled, active, label));
        if self.instrument && !history {
            self.block(ui, r, corners(index == 0, index == 5), &response, active);
            if index < 5 {
                ui.add_space(1.);
            }
        } else if enabled && (response.hovered() || response.has_focus()) {
            ui.painter().rect_filled(r.shrink(1.), 4, BUTTON_HOVER());
        }
        let mut ink = self.ink(ui, active);
        if active && index == 2 {
            ink = Color32::from_rgb(239, 82, 75);
        }
        if !enabled {
            ink = ink.lerp_to_gamma(BACKGROUND(), 0.55);
        }
        icon.paint_selected(
            ui,
            Rect::from_center_size(r.center(), Vec2::splat(if history { 18. } else { 21. })),
            ink,
            active,
        );
        command.hint(response, prefs, self.instrument)
    }

    pub fn option(self, ui: &mut Ui, icon: Icon, label: &str, selected: bool, side: f32) -> Response {
        let (r, response) = ui.allocate_exact_size(
            vec2(if self.tile < 32. { 32. } else { 40. }, if self.instrument { 32. } else { 28. }),
            Sense::click(),
        );
        response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, selected, label));
        self.block(ui, r, corners(self.instrument, true), &response, selected);
        icon.paint(ui, Rect::from_center_size(r.center(), Vec2::splat(side)), self.ink(ui, selected));
        response.on_hover_text(label)
    }

    pub fn display(self, ui: &mut Ui, text: &str, width: f32, kind: Display) -> Response {
        let time = matches!(kind, Display::Time);
        let (r, response) = ui.allocate_exact_size(
            vec2(width, if self.instrument { 32. } else { 28. }),
            if time { Sense::hover() } else { Sense::click() },
        );
        let left = matches!(kind, Display::Meter | Display::Time);
        if self.instrument {
            let field = if matches!(kind, Display::Meter) {
                Rect::from_min_size(r.min, vec2(width + super::super::tempo_input::WIDTH, r.height()))
            } else {
                r
            };
            if left {
                ui.painter().rect_stroke(field, 4, Stroke::new(1., BORDER()), StrokeKind::Inside);
            }
            if !time && (response.hovered() || response.has_focus()) {
                ui.painter().rect_filled(r.shrink(1.), 3, BUTTON_HOVER());
            }
        } else {
            self.block(ui, r, corners(left, false), &response, false);
        }
        let font = if self.instrument {
            FontId::new(14., FontFamily::Name("Instrument".into()))
        } else {
            FontId::new(17., FontFamily::Name("Transport".into()))
        };
        let ink = if self.instrument { ICON_TOOL() } else { MUTED() };
        let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let mut label = painter.layout_no_wrap(text.into(), font.clone(), ink);
        if label.size().x > width - 4. {
            let scaled = FontId::new(font.size * (width - 4.) / label.size().x, font.family);
            label = painter.layout_no_wrap(text.into(), scaled, ink);
        }
        painter.galley(r.center() - label.size() * 0.5, label, ink);
        response
    }
}
