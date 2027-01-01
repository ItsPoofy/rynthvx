use crate::{
    app::App,
    model::{DonorPhone, Language, Note, PhonemeCatalog, database_language},
};
use eframe::egui::{self, *};
use std::sync::Arc;
mod inventory;
use inventory::{Candidate, Suggestions, suggestions};

pub(super) fn standard_voice(app: &App) -> bool {
    app.voice_selection()
        .and_then(|key| app.synthesis.library.entry(&key))
        .and_then(|entry| entry.family)
        .is_some_and(|family| family.is_standard())
}

pub(super) fn xsampa_enabled(app: &App, ctx: &Context) -> bool {
    use crate::synthesis::settings::PhonemeVersion;
    if let Some(entry) = app.voice_selection().and_then(|voice| app.synthesis.library.entry(&voice))
        && (entry.family.is_some_and(|family| family.is_standard())
            || PhonemeVersion::entry(entry) == Some(PhonemeVersion::R3Ai2Earlier))
    {
        return false;
    }
    resources(app)
        .ok()
        .and_then(|(path, format)| resource_table(app, ctx, path, format).ok())
        .is_some_and(|catalog| catalog.uses_system_symbols())
}

pub(super) fn resources(app: &App) -> Result<(&std::path::Path, crate::model::PhonemeFormat), String> {
    let track = app.editor.current_track();
    let reference = app.editor.active_ref().unwrap_or(&track.main_ref);
    let library = &app.synthesis.library;
    let missing = || crate::i18n::t("PHONEME_DATA_REQUIRED").to_owned();
    if let Some(voice) = app.synthesis.resolve_voice(track, reference)? {
        let entry = library.entry(&voice).ok_or("未加载歌声")?;
        let version = library.settings.phoneme_source(entry).ok_or_else(missing)?;
        return Ok((app.synthesis.dictionaries_for(&voice).ok_or_else(missing)?, version.format()));
    }
    unassigned_resources(app, reference).ok_or_else(missing)
}

pub(super) fn unassigned_resources<'a>(
    app: &'a App,
    reference: &crate::model::GroupRef,
) -> Option<(&'a std::path::Path, crate::model::PhonemeFormat)> {
    use crate::synthesis::settings::PhonemeVersion;
    let track = app.editor.current_track();
    let database = crate::model::singer_database(&track.main_ref.database, &reference.database);
    let assigned = ["name", "id"]
        .iter()
        .any(|key| database.get(*key).is_some_and(|v| v.as_str().is_none_or(|s| !s.is_empty())));
    if assigned || track.is_instrument() || track.is_instrumental() {
        return None;
    }
    let data = &app.synthesis.library.settings.phoneme_data;
    let current = PhonemeVersion::R3Ai2;
    if matches!(database.get("backendType").and_then(serde_json::Value::as_str), None | Some("" | "SVR3"))
        && let Some(path) = data.get(current)
    {
        return Some((path, current.format()));
    }
    let mut configured = data.sources().filter_map(|source| data.path(source));
    let path = configured.next()?;
    if configured.any(|other| other != path) {
        return None;
    }
    Some((path, crate::model::PhonemeFormat::Auto))
}

pub(super) fn resource_table(
    app: &App,
    ctx: &Context,
    path: &std::path::Path,
    format: crate::model::PhonemeFormat,
) -> Result<Arc<PhonemeCatalog>, String> {
    type Loaded = Result<Arc<PhonemeCatalog>, String>;
    type Slot = ((u64, u64), Arc<std::sync::OnceLock<Loaded>>);
    let loading = || Err(crate::lformat!("{} · 加载中…", crate::i18n::t("音素")));
    let id = Id::new(("user-phoneme-table", path, format));
    let library = &app.synthesis.library;
    let revision = (library.catalog_revision, library.dictionary_revision);
    if let Some((stored, slot)) = ctx.data(|data| data.get_temp::<Slot>(id))
        && revision == stored
    {
        return slot.get().cloned().unwrap_or_else(loading);
    }
    let slot: Arc<std::sync::OnceLock<Loaded>> = Arc::default();
    ctx.data_mut(|data| data.insert_temp(id, (revision, slot.clone())));
    {
        let target = slot.clone();
        let path = path.to_owned();
        let ctx = ctx.clone();
        let job = std::thread::Builder::new().name("phoneme-table".into()).spawn(move || {
            let _ = target.set(PhonemeCatalog::load_format(&path, format).map(Arc::new));
            ctx.request_repaint();
        });
        if let Err(error) = job {
            let _ = slot.set(Err(error.to_string()));
        }
    }
    slot.get().cloned().unwrap_or_else(loading)
}

pub(super) fn catalog(app: &App, ctx: &Context) -> Result<Arc<PhonemeCatalog>, String> {
    catalog_for(app, ctx, true)
}

fn catalog_for(app: &App, ctx: &Context, model_aliases: bool) -> Result<Arc<PhonemeCatalog>, String> {
    let (path, format) = resources(app)?;
    let source = resource_table(app, ctx, path, format)?;
    if !model_aliases || !source.uses_system_symbols() || converting(app) {
        return Ok(source);
    }
    let Some(inventory) = app.voice_inventory() else {
        return Ok(source);
    };
    type AliasTable = (u64, Arc<PhonemeCatalog>, Arc<PhonemeCatalog>);
    let id = Id::new(("voice-phoneme-aliases", &inventory.source_identity));
    let revision = app.synthesis.library.catalog_revision;
    if let Some((previous, plain, with_aliases)) = ctx.data(|d| d.get_temp::<AliasTable>(id))
        && previous == revision
        && Arc::ptr_eq(&source, &plain)
    {
        return Ok(with_aliases);
    }
    let mut value = source.clone();
    if let Ok(voice) = inventory.prepare()
        && let Ok(tree) = voice.model("duration")
    {
        for language in Language::ALL {
            let Ok(tokens) = tree.declared_phones(language.id()) else { continue };
            for raw in tokens {
                let Some(shown) = raw.strip_prefix("xsampa:") else { continue };
                let Ok(phone) = tree.resolve_phone(language.id(), raw) else { continue };
                if phone.used_silence_fallback || phone.unified_symbol != shown {
                    continue;
                }
                Arc::make_mut(&mut value).entries.push(crate::model::PhonemeEntry {
                    language: Some(language),
                    symbol: raw.clone(),
                    xsampa: shown.to_owned(),
                    category: phone.source_class.unwrap_or_default().to_owned(),
                    example: String::new(),
                });
            }
        }
    }
    ctx.data_mut(|data| data.insert_temp(id, (revision, source, value.clone())));
    Ok(value)
}

fn converting(app: &App) -> bool {
    app.voice_selection().and_then(|key| app.synthesis.library.entry(&key)).is_some_and(|entry| {
        entry.family.is_some_and(|family| {
            app.synthesis.library.settings.converts_phones(&entry.database_id, family, entry.revision)
        })
    })
}

pub(super) fn inherited_language(app: &App) -> Option<Language> {
    let track = app.editor.current_track();
    inherited_for(app, app.editor.active_ref().unwrap_or(&track.main_ref))
}

fn inherited_for(app: &App, reference: &crate::model::GroupRef) -> Option<Language> {
    let track = app.editor.current_track();
    let declared = |db: &serde_json::Value| {
        ["languageOverride", "language"]
            .into_iter()
            .find_map(|key| db.get(key).and_then(serde_json::Value::as_str).and_then(Language::parse))
    };
    let native =
        declared(&reference.database).or_else(|| declared(&track.main_ref.database)).or_else(|| {
            let voice = app.synthesis.resolve_voice(track, reference).ok().flatten()?;
            Language::parse(&app.synthesis.inventory(&voice)?.configuration.as_ref()?.default_language)
        })?;
    database_language(&reference.database, database_language(&track.main_ref.database, native).ok()?).ok()
}

pub(super) fn language_for(app: &App, reference: &crate::model::GroupRef, note: &Note) -> Option<Language> {
    match note.attributes.get("languageOverride").and_then(serde_json::Value::as_str).filter(|s| !s.is_empty())
    {
        Some(value) => Language::parse(value),
        None => inherited_for(app, reference),
    }
}

pub(super) fn language(app: &App, note: &Note) -> Option<Language> {
    language_for(app, app.editor.active_ref().unwrap_or(&app.editor.current_track().main_ref), note)
}

#[derive(Clone, Default)]
struct Selection {
    query: String,
    start: usize,
    index: usize,
    half_width: f32,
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
    ctx.data(|d| d.get_temp::<Selection>(id.with("phone-candidates")).is_some_and(|s| s.open))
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
    note: &Note,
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
    let Some(language) = language(app, note).or_else(|| {
        if !mixed {
            return None;
        }
        Language::parse(&app.voice_inventory()?.configuration.as_ref()?.default_language)
    }) else {
        return result;
    };
    let xsampa = note.attributes.get("phoneset").and_then(serde_json::Value::as_str) == Some("xsampa");
    let Ok(catalog) = catalog_for(app, ui.ctx(), xsampa && !mixed) else { return result };
    let xsampa = xsampa && catalog.uses_system_symbols();
    let table = suggestions(app, ui, catalog, language, xsampa, mixed);
    if table.entries.is_empty() {
        return result;
    }
    let caret = output.cursor_range.map_or(text.chars().count(), |range| range.primary.index.into());
    let byte = text.char_indices().nth(caret).map_or(text.len(), |(i, _)| i);
    let start =
        text[..byte].char_indices().rev().find(|(_, c)| c.is_whitespace()).map_or(0, |(i, c)| i + c.len_utf8());
    let end = text[byte..].find(char::is_whitespace).map_or(text.len(), |i| byte + i);
    let token = &text[start..end];
    let mut state = ui.data(|d| d.get_temp::<Selection>(id)).unwrap_or_default();
    let new_query = state.start != start || (state.preview.as_deref() != Some(token) && state.query != token);
    let reset_scroll = new_query || !state.open;
    if new_query {
        state = Selection { query: token.to_owned(), start, ..Default::default() };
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
    let invalid = !q.is_empty()
        && !table.entries.iter().any(|item| spelling(&table.catalog.entries[item.entry], xsampa) == q);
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
    if rows.is_empty() && !invalid {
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
        state.index =
            if key == Some(Key::ArrowDown) { (state.index + 1) % n } else { (state.index + n - 1) % n };
    }
    let accept = key == Some(Key::Enter) && n > 0;
    let mut chosen = (accept || navigation).then_some(state.index);
    let pos = |chars| {
        output.galley.pos_from_cursor(egui::text::CCursor::new(chars)).translate(output.galley_pos.to_vec2())
    };
    let field = output.response.rect;
    let first = pos(text[..start].chars().count()).center().x;
    if state.preview.is_none() {
        state.half_width = (pos(text[..end].chars().count()).center().x - first) * 0.5;
    }
    let caret_x = (first + state.half_width).clamp(field.left(), field.right());
    if end > start {
        let token_rect = pos(text[..start].chars().count())
            .union(pos(text[..end].chars().count()))
            .expand2(vec2(2.0, 1.0))
            .intersect(output.text_clip_rect);
        if token_rect.is_positive() {
            if invalid && state.preview.is_none() {
                let error = ui.visuals().error_fg_color;
                ui.painter().rect_filled(token_rect, 2, error.gamma_multiply(0.22));
                let painter = ui.painter().with_clip_rect(token_rect);
                painter.galley_with_override_text_color(output.galley_pos, output.galley.clone(), error);
            } else {
                ui.painter().rect_filled(token_rect, 2, Color32::from_white_alpha(28));
            }
        }
    }
    let screen = ui.ctx().content_rect();
    let width = (if mixed { 460.0_f32 } else { 396.0 }).min(screen.width());
    let leading = &rows[..n.min(if mixed { 8 } else { 5 })];
    let divider = leading.windows(2).any(|pair| pair[0].0 != 3 && pair[1].0 == 3);
    let warning_height = if invalid { 54.0 } else { 0.0 };
    let inset = 8.0;
    let gap = 11.5;
    let wanted = warning_height + leading.len() as f32 * 32.0 + if divider { 9.0 } else { 0.0 } + inset;
    let above = field.top() - screen.top() - gap;
    let below = screen.bottom() - field.bottom() - gap;
    let up = above >= wanted || above >= below;
    let height = wanted.min(if up { above } else { below }).max(1.0);
    let left = (caret_x - 20.0).clamp(screen.left(), screen.right() - width);
    let top = if up { field.top() - height - gap } else { field.bottom() + gap };
    let button = super::theme::BUTTON();
    let hover = super::theme::BUTTON_HOVER();
    let fill = button.lerp_to_gamma(hover, 0.2);
    let border = fill.lerp_to_gamma(super::theme::TEXT(), 0.16);
    let popup = Area::new(id).order(Order::Foreground).constrain(false).fixed_pos(pos2(left, top)).show(
        ui.ctx(),
        |ui| {
            let frame = Frame::popup(ui.style())
                .fill(fill)
                .stroke(Stroke::new(0.5, border))
                .inner_margin(Margin { left: 4, right: 4, top: 3, bottom: 4 });
            frame.show(ui, |ui| {
                ui.set_width((width - 9.0).max(1.0));
                ui.spacing_mut().item_spacing.y = 0.0;
                if invalid {
                    let msg = crate::lformat!("“{q}” is not a valid phoneme.");
                    ui.add_sized([ui.available_width(), 26.0], Label::new(msg).halign(Align::LEFT).truncate());
                    ui.add_sized(
                        [ui.available_width(), 24.0],
                        Label::new(RichText::new(crate::i18n::t("Did you mean?")).color(super::theme::MUTED()))
                            .halign(Align::LEFT),
                    );
                    ui.separator();
                }
                let list = ScrollArea::vertical()
                    .id_salt("phones")
                    .auto_shrink([false, false])
                    .max_height((height - warning_height - inset).max(1.0));
                let list = if mixed && (reset_scroll || navigation) {
                    let offset = (state.index as f32 + 0.5) * 32. - (height - warning_height - inset) * 0.5;
                    list.vertical_scroll_offset(offset.max(0.))
                } else if reset_scroll {
                    list.vertical_scroll_offset(0.0)
                } else {
                    list
                };
                let mut draw = |ui: &mut Ui, range: std::ops::Range<usize>| {
                    for index in range {
                        let (rank, item) = rows[index];
                        if rank == 3 && index > 0 && rows[index - 1].0 != 3 {
                            let (divider, _) =
                                ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
                            ui.painter().hline(divider.x_range(), divider.center().y, Stroke::new(0.5, border));
                        }
                        let (r, response) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
                        if !mixed && navigation && index == state.index {
                            response.scroll_to_me(Some(Align::Center));
                        }
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        if index == state.index || response.hovered() {
                            ui.painter().rect_filled(
                                r.shrink2(vec2(0.0, 1.0)),
                                4,
                                hover.lerp_to_gamma(button, 0.15),
                            );
                        }
                        draw_candidate(ui, r, &table, item, xsampa);
                        if response.clicked() {
                            chosen = Some(index);
                        }
                    }
                };
                if mixed {
                    list.show_rows(ui, 32., n, draw);
                } else {
                    list.show(ui, |ui| draw(ui, 0..n));
                }
            });
        },
    );
    let tip = pos2(caret_x, if up { field.top() - 3.0 } else { field.bottom() + 3.0 });
    let base_y = if up { popup.response.rect.bottom() - 0.5 } else { popup.response.rect.top() + 0.5 };
    let wing = (width * 0.4).min(7.0);
    let base_x = caret_x.clamp(left + wing, left + width - wing);
    let arrow = [pos2(base_x - wing, base_y), tip, pos2(base_x + wing, base_y)];
    let painter = ui.ctx().layer_painter(LayerId::new(Order::Foreground, id));
    painter.add(Shape::convex_polygon(arrow.to_vec(), fill, Stroke::NONE));
    painter.add(Shape::line(arrow.to_vec(), Stroke::new(0.5, border)));
    state.open = true;
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            output.response.id,
            EventFilter { escape: true, vertical_arrows: true, horizontal_arrows: true, ..Default::default() },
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
            state.original_token =
                Some(super::phoneme_text::Pick { start, token: original.to_owned(), donor: current.cloned() });
        }
        text.replace_range(start..end, shown);
        let caret = text[..start].chars().count() + shown.chars().count();
        set_caret(ui, output.response.id, caret);
        let donor = entry
            .language
            .filter(|_| mixed)
            .map(|language| DonorPhone { language, symbol: entry.symbol.clone() });
        result.picked = Some(super::phoneme_text::Pick { start, token: value.clone(), donor });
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

fn draw_candidate(ui: &Ui, rect: Rect, table: &Suggestions, item: &Candidate, xsampa: bool) {
    let entry = &table.catalog.entries[item.entry];
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let text = super::theme::TEXT();
    let muted = super::theme::MUTED();
    let bold = FontId::new(14.0, FontFamily::Name("SectionTitle".into()));
    let inset = pos2(rect.left() + 12.0, rect.center().y);
    let symbol = painter.text(inset, Align2::LEFT_CENTER, spelling(entry, xsampa), bold.clone(), text);
    let mut x = (inset.x + if table.mixed { 44. } else { 28. }).max(symbol.right() + 6.);
    if table.mixed
        && let Some(lang) = entry.language
    {
        let col = painter.text(
            pos2(x, inset.y),
            Align2::LEFT_CENTER,
            crate::i18n::t(lang.label()),
            FontId::proportional(12.),
            super::theme::accent(ui),
        );
        x = (x + 90.).max(col.right() + 12.);
    }
    let body = TextFormat::simple(FontId::proportional(13.0), text);
    let example = TextFormat { color: muted, italics: true, ..body.clone() };
    let emphasis = TextFormat {
        font_id: FontId::new(13.0, bold.family),
        color: muted.lerp_to_gamma(text, 0.45),
        ..example.clone()
    };
    let mut job = text::LayoutJob::default();
    job.wrap.max_rows = 1;
    job.wrap.max_width = (rect.right() - x - 10.).max(1.);
    job.append(category_label(entry), 0.0, body.clone());
    for (n, &i) in item.examples.iter().enumerate() {
        let sample = &table.catalog.entries[i];
        let normal = TextFormat { color: muted, ..body.clone() };
        job.append(if n == 0 { " — " } else { ", " }, 0.0, normal.clone());
        for (part, s) in sample.example.split('*').enumerate() {
            job.append(s, 0.0, if part % 2 == 0 { example.clone() } else { emphasis.clone() });
        }
        if xsampa
            && !table.mixed
            && let Some(lang) = sample.language
        {
            job.append(" - ", 0.0, normal.clone());
            job.append(crate::i18n::t(lang.label()), 0.0, normal);
        }
    }
    let line = painter.layout_job(job);
    painter.galley(pos2(x, inset.y - line.size().y * 0.5), line, text);
}

fn set_caret(ui: &Ui, id: Id, caret: usize) {
    if let Some(mut edit) = TextEdit::load_state(ui.ctx(), id) {
        edit.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(caret))));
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
