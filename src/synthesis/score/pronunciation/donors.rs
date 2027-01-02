use super::{LyricFrontend, NoteInput, Phone};
use crate::{
    model::{DonorPhone, Language, PhonemeCatalog, PhonemeEntry},
    synthesis::{
        score::ScorePhone,
        voice::{PreparedTree, ResolvedPhone, Result, VoiceError},
    },
};
use std::collections::{HashMap, HashSet};

pub(super) struct Source<'a> {
    pub symbol: &'a str,
    pub token: String,
    pub entry: Option<&'a PhonemeEntry>,
    pub resolved: ResolvedPhone<'a>,
}

pub(super) fn sources<'a>(
    catalog: &'a PhonemeCatalog,
    tree: &'a PreparedTree,
    language: Language,
) -> Result<impl Iterator<Item = Source<'a>> + 'a> {
    let id = language.id();
    let table = tree.declared_phones(id)?;
    let mut seen = HashSet::new();
    let entries = catalog.for_language(language).map(|entry| (entry.symbol.as_str(), Some(entry)));
    let declared = table.iter().map(|symbol| (symbol.as_str(), None));
    Ok(entries.chain(declared).filter_map(move |(symbol, entry)| {
        if table.is_empty() || seen.contains(symbol) {
            return None;
        }
        let token = match entry {
            Some(e) => tree.model_phone_token(id, symbol, &e.xsampa).ok()?,
            None => symbol.to_owned(),
        };
        let resolved = tree.resolve_phone(id, &token).ok()?;
        if resolved.used_silence_fallback || matches!(resolved.source_class, None | Some("silence" | "breath"))
        {
            return None;
        }
        seen.insert(symbol);
        Some(Source { symbol, token, entry, resolved })
    }))
}

pub fn donor_phones(
    catalog: &PhonemeCatalog,
    tree: &PreparedTree,
    language: Language,
) -> Result<Vec<PhonemeEntry>> {
    Ok(sources(catalog, tree, language)?
        .map(|source| {
            let alias = source.entry.or_else(|| catalog.xsampa(language, source.resolved.unified_symbol));
            PhonemeEntry {
                language: Some(language),
                symbol: source.symbol.to_owned(),
                xsampa: alias.map_or(source.resolved.unified_symbol, |e| e.xsampa.as_str()).to_owned(),
                category: source.resolved.source_class.unwrap_or_default().to_owned(),
                example: alias.map(|e| e.example.clone()).unwrap_or_default(),
            }
        })
        .collect())
}

pub(super) fn manual<'a>(
    note: &NoteInput,
    donors: Vec<Option<DonorPhone>>,
    preferred: Language,
    xsampa: bool,
    frontend: &'a LyricFrontend,
    tree: &'a PreparedTree,
    cache: &mut HashMap<Language, Vec<Source<'a>>>,
) -> Result<Vec<Vec<Phone>>> {
    let mut phones = Vec::with_capacity(donors.len());
    let mut classes = Vec::with_capacity(donors.len());
    let mut tokens = Vec::with_capacity(donors.len());
    let mut languages = donors.iter().map(|d| d.as_ref().map_or(preferred, |d| d.language));
    let language = languages.next().filter(|&first| languages.all(|lang| lang == first));
    for (word, donor) in note.phonemes.split_whitespace().zip(donors) {
        let (phone, class) = if let Some(donor) = donor {
            let lang = donor.language;
            if !frontend.supports_language(lang) {
                return Err(VoiceError::new(format!("The current voice does not support {}", lang.label())));
            }
            if let std::collections::hash_map::Entry::Vacant(entry) = cache.entry(lang) {
                entry.insert(sources(&frontend.catalog, tree, lang)?.collect());
            }
            let source = cache[&lang]
                .iter()
                .find(|s| s.symbol == donor.symbol)
                .ok_or_else(|| VoiceError::new(format!("{} does not support the phoneme {}.", lang.label(), donor.symbol)))?;
            let phone = Phone::Selected(Box::new(ScorePhone {
                model_bound: true,
                dictionary: None,
                separator: false,
                xsampa: false,
                language: lang.id().to_owned(),
                token: source.token.clone(),
                display_token: Some(word.to_owned()),
                vocoder_token: Some(donor.symbol),
                onset_offset_seconds: None,
            }));
            (phone, source.resolved.source_class)
        } else {
            let token = frontend.input_token(preferred, word, xsampa, tree)?;
            let class = frontend.phone_class(preferred, &token, tree)?;
            (Phone::Stock(token), class)
        };
        phones.push(phone);
        classes.push(class);
        tokens.push(word.to_owned());
    }
    let mut phones = phones.into_iter();
    Ok(super::partition(tokens, &classes, language, xsampa)
        .into_iter()
        .map(|part| phones.by_ref().take(part.len()).collect())
        .collect())
}
