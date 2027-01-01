use crate::{
    app::App,
    model::{GroupRef, Language, Note, PhonemeCatalog, PhonemeEntry},
    synthesis::rendered::RenderedPhone,
    ui::{phoneme_candidates, phoneme_text, theme::*},
};
use eframe::egui::*;

pub(super) fn show(
    app: &App,
    response: &Response,
    phone: &RenderedPhone,
    reference: &GroupRef,
    note: &Note,
    catalog: Option<&PhonemeCatalog>,
) {
    let lang =
        Language::parse(&phone.language).or_else(|| phoneme_candidates::language_for(app, reference, note));
    let current = app.synthesis.resolve_voice(app.editor.current_track(), reference).ok().flatten();
    let voice = current.as_ref().and_then(|key| app.synthesis.inventory(key));
    let extra = if catalog.is_none() {
        current.as_ref().and_then(|key| {
            let library = &app.synthesis.library;
            let source = library.settings.phoneme_source(library.entry(key)?)?;
            let path = library.settings.phoneme_data.path(source)?;
            phoneme_candidates::resource_table(app, &response.ctx, path, source.format()).ok()
        })
    } else {
        None
    };
    let catalog = catalog.or(extra.as_deref());
    let symbol = phoneme_text::label(&phone.token);
    let alphabet = note.attributes.get("phoneset").and_then(|v| v.as_str()) == Some("xsampa")
        || phone.token.starts_with("xsampa:");
    let donor = phone.source.and_then(|src| {
        crate::model::phone_donors(&note.attributes, &note.phonemes)?.into_iter().nth(src.phone_index)?
    });
    let system = phone.donor_symbol.as_deref().or_else(|| donor.as_ref().map(|d| d.symbol.as_str()));
    let row = lang.zip(catalog).and_then(|(l, c)| {
        system
            .and_then(|s| c.system(l, s))
            .or_else(|| alphabet.then(|| c.xsampa(l, symbol)).flatten())
            .or_else(|| c.system(l, symbol))
            .or_else(|| c.xsampa(l, symbol))
    });
    let native = if row.is_none() {
        lang.and_then(|l| {
            let tree = voice?.preparation()?.model("duration").ok()?;
            let resolved = tree.resolve_phone(l.id(), system.unwrap_or(&phone.token)).ok()?;
            if resolved.used_silence_fallback {
                return None;
            }
            Some(PhonemeEntry {
                language: Some(l),
                symbol: symbol.into(),
                xsampa: resolved.unified_symbol.into(),
                category: resolved.source_class?.into(),
                example: String::new(),
            })
        })
    } else {
        None
    };
    let id = response.id.with((reference.id, note.id, phone.source.map(|s| s.phone_index)));
    Tooltip::always_open(response.ctx.clone(), response.layer_id, id, PopupAnchor::Pointer).gap(14.).show(
        |ui| {
            ui.set_max_width(258.);
            ui.horizontal_wrapped(|ui| {
                ui.strong(symbol);
                if let Some(language) = lang {
                    ui.label(crate::i18n::t(language.label()));
                } else if let Some(config) = voice.and_then(|v| v.configuration.as_ref()) {
                    ui.label(&config.default_language);
                }
                ui.weak(format!("{:.0} ms", 1000. * (phone.end_seconds - phone.start_seconds).max(0.)));
            });
            let metadata = row.or(native.as_ref());
            if let Some(entry) = metadata {
                ui.horizontal_wrapped(|ui| {
                    ui.label(phoneme_candidates::category_label(entry));
                    if !entry.xsampa.is_empty() && entry.xsampa != symbol {
                        ui.weak(format!("X-SAMPA  {}", entry.xsampa));
                    } else if phoneme_text::label(&entry.symbol) != symbol {
                        ui.weak(phoneme_text::label(&entry.symbol));
                    }
                });
                if !entry.example.is_empty() {
                    let mut example = text::LayoutJob::default();
                    for (i, s) in entry.example.split('*').enumerate() {
                        let ink = if i % 2 == 0 { MUTED() } else { accent(ui) };
                        example.append(s, 0., TextFormat::simple(FontId::proportional(13.), ink));
                    }
                    ui.label(example);
                }
            }
            if metadata.is_none_or(|e| e.example.is_empty()) && !note.lyrics.trim().is_empty() {
                ui.weak(format!("{}  {}", crate::i18n::t("Current lyric"), note.lyrics.trim()));
            }
            if let Some(error) = &phone.error {
                ui.colored_label(ui.visuals().error_fg_color, crate::i18n::message(error));
            }
        },
    );
}
