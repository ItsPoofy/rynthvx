use crate::{
    i18n::t,
    ui::{
        icons::{Icon, IconButton},
        theme::*,
    },
};
use eframe::egui::*;
use std::path::Path;

pub enum Edit {
    Browse,
    Clear,
}

pub fn location(ui: &mut Ui, label: &str, path: Option<&Path>, automatic: bool) -> Option<Edit> {
    let width = ui.available_width().max(1.);
    let stacked = !label.is_empty() && width < 336.;
    if stacked {
        ui.add(Label::new(label).wrap().selectable(false));
    }
    let name_width = if label.is_empty() || stacked { 0. } else { (width * 0.38).min(204.) };
    let (row, base) = ui.allocate_exact_size(vec2(width, 32.), Sense::hover());
    if name_width > 0. {
        let mut job = text::LayoutJob::simple_singleline(label.to_owned(), FontId::proportional(12.), TEXT());
        job.wrap = text::TextWrapping::truncate_at_width((name_width - 8.).max(1.));
        let title = ui.painter().layout_job(job);
        if title.elided {
            base.clone().on_hover_text(label);
        }
        ui.painter().galley(row.left_center() - vec2(0., title.size().y * 0.5), title, TEXT());
    }
    location_field(ui, row, base.id, name_width, label, path, automatic)
}

fn location_field(
    ui: &mut Ui,
    row: Rect,
    id: Id,
    name_width: f32,
    label: &str,
    path: Option<&Path>,
    automatic: bool,
) -> Option<Edit> {
    let clear = path.is_some() && !automatic;
    let button = Rect::from_min_max(
        pos2(row.left() + name_width, row.top()),
        row.right_bottom() - vec2(if clear { 31. } else { 0. }, 0.),
    );
    let choose = ui.interact(button, id.with("choose"), Sense::click());
    let prompt = if automatic { t("自动查找") } else { t("尚未指定") };
    let display = path.map(|p| p.file_name().unwrap_or(p.as_os_str()).to_string_lossy());
    let value = display.as_deref().unwrap_or(prompt);
    let foreground = if path.is_some() { TEXT() } else { MUTED() };
    let hover = choose.hovered() || choose.has_focus();
    ui.painter().rect(
        button,
        4,
        if hover { BUTTON_ACTIVE() } else { BUTTON_HOVER() },
        Stroke::new(0.5, if choose.has_focus() { accent(ui) } else { palette::tokens().divider }),
        StrokeKind::Inside,
    );
    let icon = Rect::from_center_size(button.right_center() - vec2(17., 0.), vec2(17., 17.));
    Icon::RenderFolder.paint(ui, icon, if hover { TEXT() } else { MUTED() });
    let mut job = text::LayoutJob::simple_singleline(value.to_owned(), FontId::proportional(12.), foreground);
    if let Some(parent) = path.and_then(|p| p.parent()?.file_name()) {
        job.append(
            &format!("    {}", parent.to_string_lossy()),
            0.,
            TextFormat::simple(FontId::proportional(11.), MUTED()),
        );
    }
    job.wrap = text::TextWrapping::truncate_at_width((button.width() - 43.).max(1.));
    let name = ui.painter().layout_job(job);
    ui.painter().galley(button.left_center() + vec2(10., -name.size().y / 2.), name, foreground);
    choose.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), format!("{label} {value}")));
    let clicked = choose.clicked();
    let choose = choose.on_hover_cursor(CursorIcon::PointingHand);
    if let Some(path) = path {
        choose.on_hover_ui(|ui| {
            ui.label(path.display().to_string());
        });
    }
    if clicked {
        return Some(Edit::Browse);
    }
    if clear {
        let r = Rect::from_center_size(row.right_center() - vec2(13., 0.), Vec2::splat(26.));
        if ui.put(r, IconButton::new(Icon::Close, t("Remove")).size(r.size()).icon_size(12.)).clicked() {
            return Some(Edit::Clear);
        }
    }
    None
}
