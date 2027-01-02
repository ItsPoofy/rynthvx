use super::{App, Language, PhonemeCatalog, converting, spelling};
use eframe::egui::{Id, Ui};
use std::sync::Arc;

pub(super) struct Candidate {
    pub(super) entry: usize,
    pub(super) examples: Vec<usize>,
}

pub(super) struct Suggestions {
    source: Arc<PhonemeCatalog>,
    pub(super) mixed: bool,
    pub(super) catalog: Arc<PhonemeCatalog>,
    pub(super) entries: Vec<Candidate>,
}

pub(super) fn suggestions(
    app: &App,
    ui: &Ui,
    catalog: Arc<PhonemeCatalog>,
    language: Language,
    xsampa: bool,
    mixed: bool,
) -> Arc<Suggestions> {
    let inventory = app.voice_inventory();
    let converting = converting(app);
    let id = Id::new((
        "phone-candidate-inventory",
        mixed,
        language,
        xsampa,
        converting,
        inventory.map(|v| &v.source_identity),
    ));
    if let Some(existing) = ui.data(|d| d.get_temp::<Arc<Suggestions>>(id))
        && Arc::ptr_eq(&catalog, &existing.source)
    {
        return existing;
    }
    let voice = inventory.and_then(|v| v.prepare().ok());
    let tree = voice.as_ref().and_then(|v| v.phoneme_model().ok());
    if mixed {
        let mut table = (*catalog).clone();
        table.entries.clear();
        let mut entries = Vec::new();
        if let Some(config) = inventory.and_then(|v| v.configuration.as_ref())
            && let Some(tree) = tree
        {
            let languages = std::iter::once(language)
                .chain(Language::ALL.into_iter().filter(|l| *l != language));
            for lang in languages {
                if !config
                    .supported_languages
                    .iter()
                    .any(|id| Language::parse(id) == Some(lang))
                {
                    continue;
                }
                let Ok(phones) = crate::synthesis::score::donor_phones(&catalog, tree, lang) else {
                    continue;
                };
                let mut seen = std::collections::HashSet::new();
                for phone in phones {
                    if !seen.insert(spelling(&phone, xsampa).to_owned()) {
                        continue;
                    }
                    let entry = table.entries.len();
                    let examples = if phone.example.is_empty() {
                        Vec::new()
                    } else {
                        vec![entry]
                    };
                    entries.push(Candidate { entry, examples });
                    table.entries.push(phone);
                }
            }
        }
        entries.sort_by(|a, b| {
            let text = |row: &Candidate| spelling(&table.entries[row.entry], xsampa);
            text(a).cmp(text(b))
        });
        let result = Arc::new(Suggestions {
            source: catalog,
            mixed,
            catalog: Arc::new(table),
            entries,
        });
        if !result.entries.is_empty() {
            ui.data_mut(|d| d.insert_temp(id, result.clone()));
        }
        return result;
    }
    let mut seen = std::collections::HashMap::<&str, usize>::new();
    let mut entries: Vec<Candidate> = Vec::new();
    let primary = catalog
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.language == Some(language));
    let remaining = catalog
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.language.is_none() || (xsampa && e.language != Some(language)));
    for (i, entry) in primary.chain(remaining) {
        let raw = if xsampa { &entry.xsampa } else { &entry.symbol };
        if let Some(&index) = seen.get(raw.as_str()) {
            let examples = &mut entries[index].examples;
            if xsampa
                && !entry.example.is_empty()
                && !examples
                    .iter()
                    .any(|&n| catalog.entries[n].language == entry.language)
            {
                examples.push(i);
            }
            continue;
        }
        if !converting
            && tree.is_some_and(|tree| {
                if xsampa {
                    tree.resolve_phone_alphabet(language.id(), raw, true)
                        .is_err()
                } else if !catalog.uses_system_symbols() || raw.starts_with("xsampa:") {
                    tree.native_phone_token(language.id(), raw).is_err()
                } else {
                    tree.model_phone_token(language.id(), raw, &entry.xsampa)
                        .is_err()
                }
            })
        {
            continue;
        }
        seen.insert(raw, entries.len());
        entries.push(Candidate {
            entry: i,
            examples: if entry.example.is_empty() {
                Vec::new()
            } else {
                vec![i]
            },
        });
    }
    let entries = Arc::new(Suggestions {
        source: catalog.clone(),
        mixed,
        catalog,
        entries,
    });
    ui.data_mut(|d| d.insert_temp(id, entries.clone()));
    entries
}
