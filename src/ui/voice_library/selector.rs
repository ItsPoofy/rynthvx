use crate::ui::resource_picker::{self, menu_row, separator};
use std::collections::BTreeMap;

use super::{
    artwork, error_label,
    family_filter::{self, FamilyFilter, LABELS},
    family_name, selected_entry, weak,
};
use crate::{
    app::App,
    synthesis::{
        settings::VoiceSelection,
        voice::{VoiceCatalog, VoiceCatalogEntry},
    },
    ui::icons::Icon,
};
use eframe::egui::*;

pub(super) fn selected_card(app: &mut App, ui: &mut Ui) {
    let entry = selected_entry(app);
    let saved_name = if entry.is_none() {
        let track = app.editor.current_track();
        let reference = app.editor.active_ref().unwrap_or(&track.main_ref);
        if app.synthesis.voice_not_installed(track, reference) {
            None
        } else {
            crate::model::singer_database(&track.main_ref.database, &reference.database)
                .get("name")
                .and_then(serde_json::Value::as_str)
                .filter(|name| !name.is_empty())
        }
    } else {
        None
    };
    let response = selection_card(ui, entry, saved_name.unwrap_or(crate::i18n::t("选择歌声")));
    if std::mem::take(&mut app.resource_picker_requested) {
        let id = Popup::menu(&response).get_id();
        resource_picker::start_search(ui.ctx(), id.with("voice-name-search"));
        Popup::open_id(ui.ctx(), id);
    }
    popup(app, &response);
}

fn selection_card(ui: &mut Ui, entry: Option<&VoiceCatalogEntry>, name: &str) -> Response {
    crate::ui::resource_picker::selection_card(
        ui,
        entry.map_or(name, |entry| entry.localized_display_name()),
        None,
        entry.map(source_hint),
        crate::i18n::t("选择歌声"),
        |ui, rect| artwork::paint(ui, rect, entry.and_then(|entry| entry.icon.as_ref())),
    )
}

enum Choice {
    Voice(VoiceSelection),
    Manage,
    Clear,
}

pub(crate) fn group_voices(app: &mut App, ui: &mut Ui, ids: &[crate::model::EntityId]) {
    let Some(targets) = app.editor.group_voice_targets(ids) else { return };
    let mut choice = None;
    let title = crate::i18n::t("选择歌声").trim_end_matches(['.', '…']);
    ui.add_enabled_ui(targets.editable, |ui| {
        ui.menu_button(title, |ui| {
            let mut voices = targets
                .references
                .iter()
                .map(|(track, reference)| app.synthesis.resolve_voice(track, reference).ok().flatten());
            let current = voices.next().flatten().filter(|first| voices.all(|v| v.as_ref() == Some(first)));
            let entries = representative_entries(
                app.synthesis.library.catalog(),
                current.as_ref(),
                true,
                FamilyFilter::default(),
            );
            let manage = crate::i18n::t("管理歌声…");
            let width = entries
                .iter()
                .map(|e| e.localized_display_name())
                .chain([manage])
                .map(|name| {
                    ui.painter()
                        .layout_no_wrap(name.to_owned(), FontId::proportional(12.), Color32::WHITE)
                        .size()
                        .x
                        + 32.
                })
                .fold(142., f32::max)
                .min(320.)
                .min(ui.ctx().content_rect().width());
            ui.set_width(width);
            if !entries.is_empty() {
                ScrollArea::vertical()
                    .id_salt("group-voice-banks")
                    .max_height((ui.ctx().content_rect().height() - 64.).max(48.))
                    .min_scrolled_height(0.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for entry in entries {
                            let checked = current.as_ref().is_some_and(|v| {
                                v.database_id == entry.database_id && v.revision == entry.revision
                            });
                            if crate::ui::choice_row(ui, entry.localized_display_name(), checked).clicked()
                            {
                                if !checked {
                                    choice = Some(Choice::Voice(entry.selection()));
                                }
                                ui.close();
                            }
                        }
                    });
                separator(ui);
            }
            if crate::ui::choice_row(ui, manage, false).clicked() {
                choice = Some(Choice::Manage);
                ui.close();
            }
        })
    });
    match choice {
        Some(Choice::Voice(voice)) => app.select_group_voice(ids, voice),
        Some(Choice::Manage) => app.resources.voices(),
        _ => {}
    }
}

pub fn popup(app: &mut App, anchor: &Response) {
    if !anchor.clicked() && !Popup::menu(anchor).is_open() {
        return;
    }
    let selected = app.voice_selection();
    match voice_picker(
        anchor,
        app.synthesis.library.catalog(),
        selected.as_ref(),
        true,
        app.has_voice(),
        app.synthesis.library.is_scanning(),
        app.synthesis.library.catalog_error().is_some(),
        None,
    ) {
        Some(Choice::Voice(voice)) => app.select_voice(voice),
        Some(Choice::Manage) => app.resources.voices(),
        Some(Choice::Clear) => app.unload_voice(),
        None => {}
    }
}

pub(crate) fn donor_picker(ui: &mut Ui, catalog: &VoiceCatalog, donor: &mut Option<VoiceSelection>) {
    let anchor = donor_card(ui, Some(catalog), donor.as_ref(), None);
    if let Some(Choice::Voice(voice)) =
        voice_picker(&anchor, Some(catalog), donor.as_ref(), false, false, false, false, None)
    {
        *donor = Some(voice);
    }
}

pub(crate) fn vocoder_picker(
    ui: &mut Ui,
    catalog: Option<&VoiceCatalog>,
    donor: &mut Option<VoiceSelection>,
    scanning: bool,
    r3: bool,
) {
    let anchor = donor_card(ui, catalog, donor.as_ref(), Some(r3));
    if let Some(Choice::Voice(voice)) =
        voice_picker(&anchor, catalog, donor.as_ref(), false, false, scanning, false, Some(r3))
    {
        *donor = Some(voice);
    }
}

fn donor_card(
    ui: &mut Ui,
    catalog: Option<&VoiceCatalog>,
    donor: Option<&VoiceSelection>,
    r3: Option<bool>,
) -> Response {
    let candidate = donor.and_then(|key| catalog?.entry(key));
    let entry = candidate.filter(|entry| {
        entry.availability.is_loadable() && r3.is_none_or(|r3| FamilyFilter::vocoder(r3).includes(entry))
    });
    let card = selection_card(ui, entry, crate::i18n::t("选择歌声"));
    if candidate.is_some_and(|entry| !entry.availability.is_loadable()) {
        card.on_hover_text(crate::i18n::t("加载异常 · 管理歌声…"))
    } else {
        card
    }
}

fn voice_picker(
    anchor: &Response,
    catalog: Option<&VoiceCatalog>,
    selected: Option<&VoiceSelection>,
    track_actions: bool,
    can_clear: bool,
    scanning: bool,
    catalog_error: bool,
    generation: Option<bool>,
) -> Option<Choice> {
    let popup = Popup::menu(anchor);
    let search_id = popup.get_id().with("voice-name-search");
    if !popup.is_open() {
        if !anchor.clicked() {
            return None;
        }
        resource_picker::start_search(&anchor.ctx, search_id);
    }
    let mut choice = None;
    let filter_id = popup.get_id().with("voice-family-filter");
    let mut filter = if let Some(r3) = generation {
        FamilyFilter::vocoder(r3)
    } else {
        anchor.ctx.data(|data| data.get_temp::<FamilyFilter>(filter_id)).unwrap_or_default()
    };
    resource_picker::show(anchor, vec2(288.0, 760.0), |ui| {
        resource_picker::header(ui, crate::i18n::t("歌声"));
        let search = resource_picker::Search::show(ui, search_id, crate::i18n::t("搜索歌声名称"));
        let filter_changed = if let Some(r3) = generation {
            FamilyFilter::show_vocoder(ui, r3);
            false
        } else {
            filter.show(ui)
        };
        ui.ctx().data_mut(|data| data.insert_temp(filter_id, filter));
        separator(ui);
        if track_actions {
            if menu_row(ui, crate::i18n::t("管理歌声"), Some(Icon::Cloud), true).clicked() {
                choice = Some(Choice::Manage);
                ui.close();
            }
            separator(ui);
            if menu_row(ui, crate::i18n::t("取消当前音轨歌声"), None, can_clear).clicked() {
                choice = Some(Choice::Clear);
                ui.close();
            }
            separator(ui);
        }
        if scanning {
            ui.horizontal(|ui| {
                ui.spinner();
                weak(ui, crate::i18n::t("正在扫描歌声…"));
            });
        }
        let needle = search.text.trim().to_lowercase();
        let representatives = representative_entries(catalog, selected, !track_actions, filter);
        let entries: Vec<_> = representatives
            .iter()
            .copied()
            .filter(|entry| {
                needle.is_empty()
                    || entry.localized_display_name().to_lowercase().contains(&needle)
                    || entry.display_name.to_lowercase().contains(&needle)
            })
            .collect();
        let selected_row = |e: &VoiceCatalogEntry| {
            selected.is_some_and(|s| s.database_id == e.database_id && s.revision == e.revision)
        };
        let cursor = search.cursor(
            ui,
            filter_changed,
            entries.iter().filter(|e| e.availability.is_loadable()).map(|e| {
                (e.database_id.as_str(), selected.is_some_and(|s| s.database_id == e.database_id))
            }),
        );
        if catalog_error {
            error_label(
                ui,
                if entries.is_empty() {
                    crate::i18n::t("无法读取声库目录，请在“管理歌声”中查看原因。")
                } else {
                    crate::i18n::t("部分声库目录无法读取，已列出可读取的歌声。")
                },
            );
        }
        let list = ScrollArea::vertical()
            .id_salt("voice-picker-list")
            .max_height(ui.available_height())
            .auto_shrink([false, false]);
        list.show(ui, |ui| {
            ui.set_width(ui.available_width());
            if entries.is_empty() && !scanning {
                weak(
                    ui,
                    if track_actions && needle.is_empty() && catalog.is_none_or(|c| c.entries.is_empty()) {
                        crate::i18n::t("没有可选歌声，请在“管理歌声”中设置 databases 目录。")
                    } else {
                        crate::i18n::t("没有匹配的歌声")
                    },
                );
            }
            let mut last_category = None;
            for entry in entries.iter().copied() {
                let category = category_of(entry);
                if last_category != Some(category) {
                    separator(ui);
                    let title = LABELS
                        .get(category as usize)
                        .copied()
                        .unwrap_or_else(|| crate::i18n::t("其他歌声 · 暂不可用"));
                    menu_row(ui, title, None, false);
                    last_category = Some(category);
                }
                let response = card(ui, entry, selected_row(entry), cursor.focus(&entry.database_id));
                if entry.availability.is_loadable() && cursor.activate(&response, &entry.database_id) {
                    choice = Some(Choice::Voice(entry.selection()));
                    ui.close();
                }
            }
        });
    });
    choice
}

pub(super) fn category_of(entry: &VoiceCatalogEntry) -> u8 {
    family_filter::category_of(entry)
}

fn representative_entries<'a>(
    catalog: Option<&'a VoiceCatalog>,
    selected: Option<&VoiceSelection>,
    loadable_only: bool,
    filter: FamilyFilter,
) -> Vec<&'a VoiceCatalogEntry> {
    let mut banks: BTreeMap<&str, &VoiceCatalogEntry> = BTreeMap::new();
    let rank = |entry: &VoiceCatalogEntry| {
        (
            entry.availability.is_loadable(),
            selected.is_some_and(|s| s.database_id == entry.database_id && s.revision == entry.revision),
            entry.revision,
        )
    };
    if let Some(catalog) = catalog {
        for entry in &catalog.entries {
            if !filter.includes(entry)
                || entry.incompatible_model().is_some()
                || (loadable_only && !entry.availability.is_loadable())
            {
                continue;
            }
            let current = banks.entry(&entry.database_id).or_insert(entry);
            if rank(entry) > rank(current) {
                *current = entry;
            }
        }
    }
    let mut entries: Vec<_> = banks.into_values().collect();
    entries.sort_by_cached_key(|&e| {
        (
            category_of(e),
            e.localized_display_name().to_lowercase(),
            e.localized_display_name(),
            e.database_id.as_str(),
        )
    });
    entries
}

fn card(ui: &mut Ui, entry: &VoiceCatalogEntry, selected: bool, focused: bool) -> Response {
    let enabled = entry.availability.is_loadable();
    let (response, art, content) = resource_picker::card(ui, selected, focused, enabled);
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::Button, enabled, selected, entry.localized_display_name())
    });
    if !ui.is_rect_visible(response.rect) {
        return response;
    }
    artwork::paint(ui, art, entry.icon.as_ref());
    let genres = entry.genres.iter().map(|g| crate::i18n::t(g)).collect::<Vec<_>>().join(", ");
    let details = entry
        .pitch_range
        .as_deref()
        .into_iter()
        .chain(entry.languages.iter().map(|lang| super::language_name(lang)))
        .collect::<Vec<_>>()
        .join("  ");
    let lines: [&str; 3] = [entry.localized_display_name(), &genres, &details];
    let elided = resource_picker::row_text(ui, content, lines, enabled);
    response.on_hover_cursor(CursorIcon::Default).on_hover_ui(|ui| {
        for (line, clipped) in lines.into_iter().zip(elided) {
            if clipped {
                ui.label(line);
            }
        }
        if !entry.localized_vendor().is_empty() {
            ui.label(entry.localized_vendor());
        }
        ui.label(format!("v{}", entry.revision));
        if !enabled {
            ui.label(crate::i18n::t("加载异常 · 管理歌声…"));
        }
    })
}

pub(super) fn source_hint(entry: &VoiceCatalogEntry) -> String {
    let family = family_name(entry);
    format!("{} · {}", family, entry.revision)
}
