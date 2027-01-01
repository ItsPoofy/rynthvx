use crate::{
    i18n::t,
    ui::{
        icons::{Icon, IconButton},
        theme::*,
    },
};
use eframe::egui::*;
use std::path::{Path, PathBuf};

pub enum Edit {
    Browse,
    Clear,
}

pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(5.);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(section_title_font()));
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width().max(0.), 1.), Sense::hover());
        ui.painter().hline(line.x_range(), line.center().y, Stroke::new(0.5, palette::tokens().divider));
    });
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

pub fn named_folder(ui: &mut Ui, title: &mut String, path: &Path) -> (Response, Option<Edit>) {
    let width = ui.available_width();
    let stacked = width < 336.;
    let (row, base) = ui.allocate_exact_size(vec2(width, if stacked { 64. } else { 32. }), Sense::hover());
    let split = if stacked { 0. } else { (width * 0.38).min(204.) };
    let rect = Rect::from_min_size(row.min + vec2(0., 2.), vec2(if stacked { width } else { split - 8. }, 28.));
    let input = ui.put(rect, crate::ui::text_field(title).char_limit(96).hint_text(t("Custom Phoneme Data")));
    if input.gained_focus() {
        let mut state = TextEdit::load_state(ui.ctx(), input.id).unwrap_or_default();
        state.cursor.set_char_range(Some(text::CCursorRange::two(
            text::CCursor::new(0),
            text::CCursor::new(title.chars().count()),
        )));
        state.store(ui.ctx(), input.id);
    }
    let event =
        location_field(ui, row.with_min_y(row.bottom() - 32.), base.id, split, title, Some(path), false);
    (input, event)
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
        if ui.put(r, IconButton::new(Icon::Close, t("移除")).size(r.size()).icon_size(12.)).clicked() {
            return Some(Edit::Clear);
        }
    }
    None
}

pub fn folder(ui: &mut Ui, title: &str, path: Option<&Path>) -> Option<Option<PathBuf>> {
    match location(ui, title, path, false)? {
        Edit::Browse => choose_folder(path).map(Some),
        Edit::Clear => Some(None),
    }
}

pub fn choose_folder(path: Option<&Path>) -> Option<PathBuf> {
    let dialog = rfd::FileDialog::new();
    match path {
        Some(folder) => dialog.set_directory(folder),
        None => dialog,
    }
    .pick_folder()
}

pub fn add_folder(ui: &mut Ui) -> Option<PathBuf> {
    if ui.button(t("Add Folder...")).clicked() { choose_folder(None) } else { None }
}

pub fn folders(
    ui: &mut Ui,
    title: &str,
    paths: &mut Vec<PathBuf>,
    automatic: bool,
    scan: bool,
) -> (bool, bool) {
    section(ui, title);
    let mut next = None;
    let mut rescan = false;
    ui.horizontal_wrapped(|ui| {
        next = add_folder(ui).map(|p| (paths.len(), Some(p)));
        rescan = ui.add_enabled(scan, Button::new(t("Rescan"))).clicked();
    });
    for (index, path) in paths.iter().enumerate() {
        match location(ui, "", Some(path), automatic) {
            Some(Edit::Browse) => next = choose_folder(Some(path)).map(|p| (index, Some(p))),
            Some(Edit::Clear) => next = Some((index, None)),
            None => {}
        }
    }
    let Some((index, value)) = next else { return (false, rescan) };
    if let Some(path) = value {
        let absolute = path.canonicalize().unwrap_or_else(|_| path.clone());
        if paths.iter().any(|p| *p == path || p.canonicalize().is_ok_and(|p| p == absolute)) {
            return (false, rescan);
        }
        if let Some(slot) = paths.get_mut(index) {
            *slot = path;
        } else {
            paths.push(path);
        }
    } else {
        paths.remove(index);
    }
    (true, false)
}
