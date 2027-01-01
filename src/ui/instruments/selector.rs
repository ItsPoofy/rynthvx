use crate::{
    app::App,
    synthesis::instruments::Entry,
    ui::{icons::Icon, resource_picker, theme::*},
};
use eframe::egui::*;
use std::collections::{BTreeMap, HashSet};

pub(super) fn card(app: &mut App, ui: &mut Ui) {
    let entry = super::current(app);
    let name = entry.map(|e| e.localized_name()).unwrap_or(crate::i18n::t("Select Instrument"));
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 208.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), name));
    ui.painter().rect_filled(rect, 5, if response.hovered() { BUTTON_HOVER() } else { BORDER() });
    if let Some(path) = entry.and_then(|entry| entry.artwork.as_deref()) {
        Image::from_uri(crate::ui::voice_library::artwork::file_uri(path))
            .corner_radius(4)
            .paint_at(ui, rect);
    } else {
        let image = Rect::from_min_max(rect.min + vec2(10.0, 10.0), rect.max - vec2(10.0, 44.0));
        artwork(ui, image, entry);
    }
    let label =
        Rect::from_min_max(pos2(rect.left() + 18.0, rect.bottom() - 43.0), rect.max - vec2(30.0, 0.0));
    ui.painter().with_clip_rect(ui.clip_rect().intersect(label)).text(
        pos2(rect.center().x, rect.bottom() - 23.0),
        Align2::CENTER_CENTER,
        name,
        FontId::proportional(12.0),
        TEXT(),
    );
    Icon::InstrumentTakeDown.paint(
        ui,
        Rect::from_center_size(rect.max - vec2(18.0, 23.0), Vec2::splat(12.0)),
        MUTED(),
    );
    if response.hovered() || response.has_focus() {
        ui.painter().rect_stroke(rect, 4, Stroke::new(1.0, MUTED()), StrokeKind::Inside);
    }
    if std::mem::take(&mut app.resource_picker_requested) {
        app.synthesis.instruments.ensure_scan(ui.ctx());
        let id = Popup::menu(&response).get_id();
        resource_picker::start_search(ui.ctx(), id.with("instrument-search"));
        Popup::open_id(ui.ctx(), id);
    }
    popup(app, &response);
}

pub(super) fn artwork(ui: &Ui, art: Rect, entry: Option<&crate::synthesis::instruments::Entry>) {
    if !ui.is_rect_visible(art) {
        return;
    }
    if let Some(entry) = entry {
        if let Some(path) = &entry.artwork {
            Image::from_uri(crate::ui::voice_library::artwork::file_uri(path))
                .fit_to_exact_size(art.size())
                .paint_at(ui, art);
        } else {
            Icon::Instrument.paint(ui, art.shrink(24.0), TEXT());
        }
    } else {
        Icon::Instrument.paint(ui, art.shrink(24.0), MUTED());
    }
}

pub fn popup(app: &mut App, anchor: &Response) {
    if !anchor.clicked() && !Popup::menu(anchor).is_open() {
        return;
    }
    let selected = super::current(app).map(|e| e.selection.clone());
    if let Some(entry) = pick(app, anchor, selected.as_ref(), true) {
        app.commit_lyric();
        app.editor.select_instrument(&entry);
    }
}

pub fn waveform_picker(
    app: &mut App,
    ui: &mut Ui,
    selected: &mut Option<crate::model::InstrumentSelection>,
) {
    let entry = selected.as_ref().and_then(|selection| app.synthesis.instruments.entry(selection));
    let label = crate::i18n::t("Select Instrument");
    let hint = entry.map(|entry| format!("v{}", entry.selection.revision));
    let anchor = crate::ui::resource_picker::selection_card(
        ui,
        entry.map_or(label, |entry| entry.localized_name()),
        hint.as_deref(),
        None,
        label,
        |ui, rect| artwork(ui, rect, entry),
    );
    if let Some(entry) = pick(app, &anchor, selected.as_ref(), false) {
        *selected = Some(entry.selection);
    }
}

fn variant_labels<'a>(entries: &[&'a Entry]) -> BTreeMap<&'a str, String> {
    let mut labels = BTreeMap::new();
    for names in entries.chunk_by(|a, b| a.localized_name() == b.localized_name()) {
        if names.len() == 1 {
            continue;
        }
        for versions in names.chunk_by(|a, b| a.selection.revision == b.selection.revision) {
            for vendors in versions.chunk_by(|a, b| a.localized_vendor() == b.localized_vendor()) {
                for (i, entry) in vendors.iter().copied().enumerate() {
                    let mut label = format!("v{}", entry.selection.revision);
                    if versions.len() > vendors.len() && !entry.localized_vendor().is_empty() {
                        label.push_str(" · ");
                        label.push_str(entry.localized_vendor());
                    }
                    if vendors.len() > 1 {
                        label.push_str(&format!("  ({}/{})", i + 1, vendors.len()));
                    }
                    labels.insert(entry.selection.database_id.as_str(), label);
                }
            }
        }
    }
    labels
}

fn pick(
    app: &mut App,
    anchor: &Response,
    selected: Option<&crate::model::InstrumentSelection>,
    require_auxiliary: bool,
) -> Option<crate::synthesis::instruments::Entry> {
    if anchor.clicked() {
        app.synthesis.instruments.ensure_scan(&anchor.ctx);
    }
    let popup = Popup::menu(anchor);
    let id = popup.get_id().with("instrument-search");
    if !popup.is_open() {
        if !anchor.clicked() {
            return None;
        }
        resource_picker::start_search(&anchor.ctx, id);
    }
    let mut banks = BTreeMap::new();
    let mut revisions = HashSet::new();
    let available = |entry: &Entry| !require_auxiliary || entry.auxiliary.is_some();
    for entry in &app.synthesis.instruments.catalog.entries {
        if !revisions.insert(&entry.selection) {
            continue;
        }
        let current = banks.entry(entry.selection.database_id.as_str()).or_insert(entry);
        let rank = |e: &crate::synthesis::instruments::Entry| {
            (available(e), selected == Some(&e.selection), e.selection.revision)
        };
        if rank(entry) > rank(current) {
            *current = entry;
        }
    }
    let mut entries: Vec<_> = banks.into_values().collect();
    entries.sort_by_cached_key(|&e| {
        (
            e.localized_name().to_lowercase(),
            e.localized_name(),
            std::cmp::Reverse(e.selection.revision),
            e.localized_vendor(),
            e.selection.database_id.as_str(),
        )
    });
    let variants = variant_labels(&entries);
    let mut choose = None;
    let height = if entries.len() > 5 { 760.0 } else { 500.0 };
    resource_picker::show(anchor, vec2(300.0, height), |ui| {
        resource_picker::header(ui, crate::i18n::t("Instrument"));
        let search = resource_picker::Search::show(ui, id, crate::i18n::t("Search Instruments"));
        crate::ui::resource_picker::separator(ui);
        if require_auxiliary {
            if crate::ui::resource_picker::menu_row(
                ui,
                crate::i18n::t("Manage Instruments"),
                Some(Icon::Cloud),
                true,
            )
            .clicked()
            {
                app.resources.instruments();
                ui.close();
            }
            crate::ui::resource_picker::separator(ui);
        }
        if app.synthesis.instruments.is_scanning() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(crate::i18n::t("正在加载…"));
            });
        }
        if app.synthesis.instruments.scan_error.is_some() {
            ui.colored_label(Color32::LIGHT_RED, crate::i18n::t("加载失败"));
        }
        let needle = search.text.trim().to_lowercase();
        entries.retain(|entry| {
            needle.is_empty()
                || [
                    entry.localized_name(),
                    entry.name.as_str(),
                    entry.localized_vendor(),
                    entry.vendor.as_str(),
                ]
                .iter()
                .any(|s| s.to_lowercase().contains(&needle))
        });
        let cursor = search.cursor(
            ui,
            false,
            entries.iter().filter(|e| available(e)).map(|e| {
                (
                    e.selection.database_id.as_str(),
                    selected.is_some_and(|s| s.database_id == e.selection.database_id),
                )
            }),
        );
        ScrollArea::vertical().id_salt("instrument-picker-list")
                .max_height(ui.available_height()).auto_shrink([false, false]).show(ui, |ui| {
                    if entries.is_empty() && !needle.is_empty() && !app.synthesis.instruments.is_scanning() {
                        ui.weak(crate::i18n::t("No matches"));
                    }
                    for entry in entries.iter().copied() {
                        let key = &entry.selection.database_id;
                        let enabled = available(entry);
                        let (row, art, content) = resource_picker::card(
                            ui, selected == Some(&entry.selection), cursor.focus(key), enabled);
                        row.widget_info(|| WidgetInfo::selected(WidgetType::Button, enabled, selected == Some(&entry.selection), entry.localized_name()));
                        if ui.is_rect_visible(row.rect) {
                            artwork(ui, art, Some(entry));
                            let range = entry.recommended_range.clone().or_else(|| entry.pitch_range.map(|[lo, hi]|
                                format!("{}–{}", crate::ui::pitch_name(lo), crate::ui::pitch_name(hi)))).unwrap_or_default();
                            let class = entry.category.as_deref().map(crate::i18n::t).unwrap_or("");
                            if let Some(variant) = variants.get(key.as_str()) {
                                let details = [range.as_str(), class].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ");
                                resource_picker::row_text(ui, content, [entry.localized_name(), variant, &details], enabled);
                            } else {
                                resource_picker::row_text(ui, content, [entry.localized_name(), &range, class], enabled);
                            }
                        }
                        let row = row.on_hover_ui(|ui| {
                            if !entry.localized_vendor().is_empty() { ui.label(entry.localized_vendor()); }
                            if !variants.contains_key(key.as_str()) { ui.label(format!("v{}", entry.selection.revision)); }
                            if !enabled { ui.label(crate::i18n::t("Instrument auxiliary model is not installed in the selected version directory")); }
                        });
                        if enabled && cursor.activate(&row, key) {
                            choose = Some(entry.clone());
                            ui.close();
                        }
                    }
                });
    });
    choose
}
