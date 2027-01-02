use crate::{
    app::App,
    model::{Language, Note, database_language},
};
use eframe::egui::{self, *};
mod resources;
mod support;
pub(super) use resources::{catalog, resources, xsampa_enabled};
pub(super) use support::{dictionary_text, manual_text, spell_check, validate_text};

pub(super) fn standard_voice(app: &App) -> bool {
    app.voice_selection()
        .and_then(|key| app.synthesis.library.entry(&key))
        .and_then(|entry| entry.family)
        .is_some_and(|family| family.is_standard())
}

pub(super) fn inherited_language(app: &App) -> Option<Language> {
    let track = &app.editor.current_track().main_ref;
    let target = app.editor.active_ref().unwrap_or(track);
    let native = app
        .voice_inventory()
        .and_then(|voice| voice.configuration.as_ref())
        .and_then(|config| Language::parse(&config.default_language))
        .or_else(|| {
            target
                .database
                .get("language")
                .and_then(serde_json::Value::as_str)
                .and_then(Language::parse)
        })
        .or_else(|| {
            track
                .database
                .get("language")
                .and_then(serde_json::Value::as_str)
                .and_then(Language::parse)
        })?;
    let inherited = database_language(&track.database, native).ok()?;
    let inherited = database_language(
        &app.editor.active_ref().unwrap_or(track).database,
        inherited,
    )
    .ok()?;
    Some(inherited)
}

pub(super) fn language(app: &App, note: &Note) -> Option<Language> {
    match note
        .attributes
        .get("languageOverride")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())
    {
        Some(value) => Language::parse(value),
        None => inherited_language(app),
    }
}

use crate::model::{DonorPhone, PhonemeCatalog};
mod inventory;
use inventory::suggestions;
use resources::catalog_for;
fn converting(app: &App) -> bool {
    app.voice_selection()
        .and_then(|key| app.synthesis.library.entry(&key))
        .is_some_and(|entry| {
            entry.family.is_some_and(|family| {
                app.synthesis.library.settings.converts_phones(
                    &entry.database_id,
                    family,
                    entry.revision,
                )
            })
        })
}

#[derive(Clone, Default)]
struct Selection {
    query: String,
    start: usize,
    index: usize,
    preview: Option<String>,
    original_token: Option<super::phoneme_text::Pick>,
    dismissed: bool,
    open: bool,
}

#[derive(Default)]
pub(super) struct Outcome {
    pub handled: bool,
    pub changed: bool,
    pub picked: Option<super::phoneme_text::Pick>,
}

fn is_open(ctx: &egui::Context, id: Id) -> bool {
    ctx.data(|d| {
        d.get_temp::<Selection>(id.with("phone-candidates"))
            .is_some_and(|s| s.open)
    })
}

pub(super) fn input(ui: &Ui, id: Id, fresh: bool) -> Option<Key> {
    let state = id.with("phone-candidates");
    if fresh {
        ui.data_mut(|d| d.remove::<Selection>(state));
        return None;
    }
    if !ui.memory(|m| m.has_focus(id)) || !is_open(ui.ctx(), id) {
        return None;
    }
    ui.input_mut(|i| {
        [Key::Escape, Key::ArrowDown, Key::ArrowUp, Key::Enter]
            .into_iter()
            .find(|&k| i.consume_key(Modifiers::NONE, k))
    })
}

fn spelling(entry: &crate::model::PhonemeEntry, xsampa: bool) -> &str {
    super::phoneme_text::label(if xsampa { &entry.xsampa } else { &entry.symbol })
}

pub(super) fn show_with_key(
    app: &App,
    ui: &mut Ui,
    output: &egui::text_edit::TextEditOutput,
    text: &mut String,
    raw: &str,
    language: Option<Language>,
    xsampa: bool,
    donors: Option<&[Option<DonorPhone>]>,
    key: Option<Key>,
) -> Outcome {
    let mut result = Outcome::default();
    let id = output.response.id.with("phone-candidates");
    if standard_voice(app) || (!output.response.has_focus() && !output.response.lost_focus()) {
        return result;
    }
    if output.cursor_range.is_some_and(|range| !range.is_empty()) {
        ui.data_mut(|d| d.remove::<Selection>(id));
        return result;
    }
    let mixed = donors.is_some();
    let Some(language) = language.or_else(|| {
        if !mixed {
            return None;
        }
        Language::parse(
            &app.voice_inventory()?
                .configuration
                .as_ref()?
                .default_language,
        )
    }) else {
        return result;
    };
    let Ok(catalog) = catalog_for(app, ui.ctx(), xsampa && !mixed) else {
        return result;
    };
    let xsampa = xsampa && catalog.uses_system_symbols();
    let table = suggestions(app, ui, catalog, language, xsampa, mixed);
    if table.entries.is_empty() {
        return result;
    }
    let caret = output
        .cursor_range
        .map_or(text.chars().count(), |range| range.primary.index.into());
    let byte = text
        .char_indices()
        .nth(caret)
        .map_or(text.len(), |(i, _)| i);
    let start = text[..byte]
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map_or(0, |(i, c)| i + c.len_utf8());
    let end = text[byte..]
        .find(char::is_whitespace)
        .map_or(text.len(), |i| byte + i);
    let token = &text[start..end];
    let mut state = ui.data(|d| d.get_temp::<Selection>(id)).unwrap_or_default();
    let new_query =
        state.start != start || (state.preview.as_deref() != Some(token) && state.query != token);
    let reset_scroll = new_query || !state.open;
    if new_query {
        state = Selection {
            query: token.to_owned(),
            start,
            ..Default::default()
        };
    }
    if key == Some(Key::Escape) && state.open {
        if let Some(original) = state.original_token.take() {
            text.replace_range(start..end, &state.query);
            let caret = text[..start].chars().count() + state.query.chars().count();
            set_caret(ui, output.response.id, caret);
            result.picked = Some(original);
            result.changed = true;
            state.preview = None;
        }
        state.dismissed = true;
        result.handled = true;
        output.response.request_focus();
    }
    if state.dismissed {
        state.open = false;
        ui.data_mut(|d| d.insert_temp(id, state));
        return result;
    }

    let q = state.query.as_str();
    let mut rows = Vec::with_capacity(table.entries.len().min(128));
    for item in &table.entries {
        let entry = &table.catalog.entries[item.entry];
        let symbol = spelling(entry, xsampa);
        let rank = if symbol == q {
            0
        } else if entry.language.is_none() {
            3
        } else if q.is_empty() || similar_spelling(symbol, q) {
            1
        } else if short_overlap(symbol, q) {
            2
        } else {
            continue;
        };
        rows.push((rank, item));
    }
    rows.sort_by_key(|&(rank, _)| rank);
    if rows.is_empty() {
        state.open = false;
        ui.data_mut(|d| d.insert_temp(id, state));
        return result;
    }
    let n = rows.len();
    let ordinal = text[..start].split_whitespace().count();
    let current = donors.and_then(|d| d.get(ordinal)).and_then(Option::as_ref);
    if reset_scroll
        && let Some(chosen) = current
        && let Some(i) = rows.iter().position(|(_, item)| {
            let entry = &table.catalog.entries[item.entry];
            entry.language == Some(chosen.language)
                && entry.symbol == chosen.symbol
                && spelling(entry, xsampa) == q
        })
    {
        state.index = i;
    }
    state.index = state.index.min(n.saturating_sub(1));
    let navigation = matches!(key, Some(Key::ArrowDown | Key::ArrowUp)) && n > 0;
    if navigation {
        state.index = if key == Some(Key::ArrowDown) {
            (state.index + 1) % n
        } else {
            (state.index + n - 1) % n
        };
    }
    let accept = key == Some(Key::Enter) && n > 0;
    let mut chosen = (accept || navigation).then_some(state.index);
    let screen = ui.ctx().content_rect();
    let popup_width = 262.0_f32.min(screen.width());
    let max_list_height = (n.min(8) as f32 * 25.0).min((screen.height() - 16.0).max(1.0));
    let height = max_list_height + 16.0;
    let field = output.response.rect;
    let mut top = field
        .top()
        .clamp(screen.top(), (screen.bottom() - height).max(screen.top()));
    let x = if field.right() + 8.0 + popup_width <= screen.right() {
        field.right() + 8.0
    } else if field.left() - 8.0 - popup_width >= screen.left() {
        field.left() - 8.0 - popup_width
    } else {
        top = if field.bottom() + 8.0 + height <= screen.bottom() {
            field.bottom() + 8.0
        } else {
            (field.top() - 8.0 - height).max(screen.top())
        };
        field.left().clamp(
            screen.left(),
            (screen.right() - popup_width).max(screen.left()),
        )
    };
    let scroll_to_selected = navigation || reset_scroll;
    let area = Area::new(id)
        .order(Order::Foreground)
        // Screen-edge constraints must not slide the popup back over the editor.
        .constrain(false)
        .fixed_pos(pos2(x, top))
        .show(ui.ctx(), |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width((popup_width - 12.0).max(1.0));
                ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                ScrollArea::vertical()
                    .id_salt(id.with("scroll"))
                    .max_height(max_list_height)
                    .show(ui, |ui| {
                        for (index, (_, candidate)) in rows.iter().enumerate() {
                            let entry = &table.catalog.entries[candidate.entry];
                            let raw = if xsampa { &entry.xsampa } else { &entry.symbol };
                            let shown = spelling(entry, xsampa);
                            let suffix = if raw != shown
                                && rows.iter().any(|(_, other)| {
                                    let entry = &table.catalog.entries[other.entry];
                                    if xsampa {
                                        entry.xsampa == shown
                                    } else {
                                        entry.symbol == shown
                                    }
                                }) {
                                " (X-SAMPA)"
                            } else {
                                ""
                            };
                            let language = entry
                                .language
                                .filter(|_| table.mixed)
                                .map(|lang| format!("   {}", crate::i18n::t(lang.label())))
                                .unwrap_or_default();
                            let label = format!(
                                "{shown}{suffix}{language}   {}   {}",
                                category_label(entry),
                                entry.example
                            );
                            let item = ui.selectable_label(index == state.index, label);
                            if candidate.examples.len() > 1 {
                                item.clone().on_hover_ui(|ui| {
                                    for &example in &candidate.examples {
                                        let phone = &table.catalog.entries[example];
                                        if let Some(lang) = phone.language {
                                            ui.label(format!(
                                                "{}   {}",
                                                crate::i18n::t(lang.label()),
                                                phone.example
                                            ));
                                        }
                                    }
                                });
                            }
                            if scroll_to_selected && index == state.index {
                                item.scroll_to_me(Some(Align::Center));
                            }
                            if item.clicked() {
                                chosen = Some(index);
                            }
                        }
                    });
            });
        });
    let pointer_in_popup = ui.input(|i| {
        i.pointer
            .interact_pos()
            .or(i.pointer.hover_pos())
            .is_some_and(|p| area.response.rect.contains(p))
            && (i.pointer.any_down()
                || i.pointer.any_released()
                || i.smooth_scroll_delta != Vec2::ZERO)
    });
    if pointer_in_popup {
        result.handled = true;
        output.response.request_focus();
    }
    state.open = true;
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            output.response.id,
            EventFilter {
                escape: true,
                vertical_arrows: true,
                horizontal_arrows: true,
                ..Default::default()
            },
        )
    });
    if let Some(index) = chosen {
        let entry = &table.catalog.entries[rows[index].1.entry];
        let value = if xsampa { &entry.xsampa } else { &entry.symbol };
        let shown = spelling(entry, xsampa);
        if navigation && state.original_token.is_none() {
            let original = raw
                .split_whitespace()
                .nth(ordinal)
                .filter(|value| super::phoneme_text::label(value) == state.query)
                .unwrap_or(&state.query);
            state.original_token = Some(super::phoneme_text::Pick {
                start,
                token: original.to_owned(),
                donor: current.cloned(),
            });
        }
        text.replace_range(start..end, shown);
        let caret = text[..start].chars().count() + shown.chars().count();
        set_caret(ui, output.response.id, caret);
        let donor = entry.language.filter(|_| mixed).map(|language| DonorPhone {
            language,
            symbol: entry.symbol.clone(),
        });
        result.picked = Some(super::phoneme_text::Pick {
            start,
            token: value.clone(),
            donor,
        });
        state.preview = Some(shown.to_owned());
        state.dismissed = !navigation;
        state.open = navigation;
        result.handled = true;
        result.changed = true;
        output.response.request_focus();
    }
    ui.data_mut(|d| d.insert_temp(id, state));
    result
}

fn set_caret(ui: &Ui, id: Id, caret: usize) {
    if let Some(mut edit) = TextEdit::load_state(ui.ctx(), id) {
        edit.cursor
            .set_char_range(Some(egui::text::CCursorRange::one(
                egui::text::CCursor::new(caret),
            )));
        edit.store(ui.ctx(), id);
    }
}

pub(super) fn category_label(entry: &crate::model::PhonemeEntry) -> &str {
    let key = match entry.symbol.as_str() {
        "cl" => "Phoneme_Closure",
        "vf" => "Phoneme_Vocal Fry",
        "br" => "Phoneme_Breath",
        _ => match entry.category.as_str() {
            "vowel" => "Phoneme_Vowel",
            "semivowel" => "Phoneme_Semivowel",
            "diphthong" => "Phoneme_Diphthong",
            "stop" => "Phoneme_Stop",
            "fricative" => "Phoneme_Fricative",
            "affricate" => "Phoneme_Affricate",
            "nasal" => "Phoneme_Nasal",
            "liquid" => "Phoneme_Liquid",
            "coda" => "Phoneme_Coda",
            "silence" => "Phoneme_Silence",
            _ => return &entry.category,
        },
    };
    let translated = crate::i18n::t(key);
    translated.strip_prefix("Phoneme_").unwrap_or(translated)
}

fn short_overlap(left: &str, right: &str) -> bool {
    let mut a = left.chars();
    let mut b = right.chars();
    matches!((a.next(), a.next(), a.next(), b.next(), b.next(), b.next()),
        (Some(a0), Some(a1), None, Some(b0), Some(b1), None) if a0 == b1 || a1 == b0)
}

fn similar_spelling(left: &str, right: &str) -> bool {
    if left.is_empty() || right.is_empty() {
        return false;
    }
    if left.contains(right) || right.contains(left) {
        return true;
    }
    let mut a = left.chars().peekable();
    let mut b = right.chars().peekable();
    let (len_a, len_b) = (left.chars().count(), right.chars().count());
    if len_a.abs_diff(len_b) > 1 {
        return false;
    }
    let (mut matched, mut edits) = (false, 0);
    while let (Some(&x), Some(&y)) = (a.peek(), b.peek()) {
        if x == y {
            a.next();
            b.next();
            matched = true;
            continue;
        }
        edits += 1;
        if edits > 1 {
            return false;
        }
        if len_a >= len_b {
            a.next();
        }
        if len_b >= len_a {
            b.next();
        }
    }
    matched && edits + a.count() + b.count() <= 1
}
