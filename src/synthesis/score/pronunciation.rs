use super::LyricFrontend;
pub(in crate::synthesis) mod relaxed;
mod hyphens;
mod incremental;
mod codas;
pub(super) use incremental::Cache;
pub(super) mod special;
use crate::{
    model::{Language, PronunciationDictionary, VietnameseDialect},
    synthesis::{
        plan::NoteInput,
        voice::{PreparedTree, Result, VoiceError},
    },
};

fn dictionary_entry<'a>(note: &'a NoteInput, language: Language,
    dictionary: Option<&'a PronunciationDictionary>) -> Option<(&'a str,bool)> {
    dictionary.filter(|dict|dict.language==language)
        .and_then(|dict|dict.entries.get(note.lyrics.trim()).map(|phones|
            (phones.as_str(),dict.xsampa_entries.contains(note.lyrics.trim()))))
}

fn automatic(note: &NoteInput, language: Language, frontend: &LyricFrontend, european: bool,tree:&PreparedTree)
    -> Result<Vec<Vec<String>>> {
    if special::marker(&note.lyrics).is_some() {
        return Ok(vec![vec!["sil".into()]]);
    }
    let regional = match language {
        Language::Vietnamese => VietnameseDialect::of(&note.attributes) == VietnameseDialect::Southern,
        _ => european,
    };
    frontend.resolve_for_model(language, special::spelling(&note.lyrics), regional,tree).map_err(|error| {
            VoiceError::new(format!("Note {} · {}: {error}", note.id, language.label()))
        })
}

#[derive(Clone,Debug,PartialEq)]
pub(super) struct ResolvedNote {
    pub language: Language,
    pub placeholder_language: Option<Language>,
    pub syllables: Vec<Vec<String>>,
    pub vietnamese: Vec<Option<super::vietnamese::Syllable>>,
    pub kind: u32,
    pub xsampa: bool,
    pub dictionary_alphabet:Option<bool>,
    pub error: Option<String>,
}
impl ResolvedNote {
    fn new(language: Language, result: Result<Vec<Vec<String>>>) -> Self {
        match result {
            Ok(syllables) => Self {language, placeholder_language: None, syllables, vietnamese: Vec::new(), kind: 0, xsampa:false,dictionary_alphabet:None, error: None},
            Err(error) => Self {language, placeholder_language: None, syllables: vec![vec!["sil".into()]], vietnamese: Vec::new(), kind: 1, xsampa:false,dictionary_alphabet:None, error: Some(error.to_string())},
        }
    }
}

fn finish(note: &NoteInput, syllables: Vec<Vec<String>>) -> Vec<Vec<String>> {
    if note
        .attributes
        .get("evenSyllableDuration")
        .and_then(serde_json::Value::as_bool)
        == Some(false)
    {
        vec![syllables.into_iter().flatten().collect()]
    } else {
        syllables
    }
}

pub(super) fn resolve_owner(notes: &[&NoteInput], inherited: Language,
    input: &crate::synthesis::plan::OwnerInput, frontend: &LyricFrontend,
    tree: &PreparedTree, family: crate::synthesis::voice::VoiceFamily)
    -> Result<Vec<ResolvedNote>> {
    let mut migrated_input = std::borrow::Cow::Borrowed(input);
    if frontend.supports_xsampa() && input.voice.dictionary.as_ref().is_some_and(|dictionary| !dictionary.legacy_entries.is_empty()) {
        let updated = migrated_input.to_mut();
        let dictionary = updated.voice.dictionary.as_mut().expect("legacy dictionary exists");
        for word in &dictionary.legacy_entries {
            if let Some(phones) = dictionary.entries.get_mut(word) {
                *phones = frontend.upgrade_legacy_phonemes(dictionary.language, phones)?;
                dictionary.xsampa_entries.remove(word);
            }
        }
        dictionary.legacy_entries.clear();
    }
    let input = migrated_input.as_ref();
    let mut normalized = notes.iter().map(|note| (*note).clone()).collect::<Vec<_>>();
    for note in &mut normalized {
        if !note.phonemes.is_empty() && note.extensions.get("rynthvLegacyPhonemes")
            .and_then(serde_json::Value::as_str) == Some(note.phonemes.as_str())
            && frontend.supports_xsampa()
        {
            let language = frontend.note_language(note, inherited)?;
            note.phonemes = frontend.upgrade_legacy_phonemes(language, &note.phonemes)?;
            note.attributes.insert("phoneset".into(), "system".into());
        }
    }
    let notes = normalized.iter().collect::<Vec<_>>();
    if frontend.incremental {incremental::resolve(&notes,inherited,input,frontend,tree,family)}
    else {resolve_uncached(&notes,inherited,input,frontend,tree,family)}
}

fn resolve_uncached(notes: &[&NoteInput], inherited: Language,
    input: &crate::synthesis::plan::OwnerInput, frontend: &LyricFrontend,
    tree: &PreparedTree, family: crate::synthesis::voice::VoiceFamily)
    -> Result<Vec<ResolvedNote>> {
    let setting = |key, default| match input.voice.voice_property(key).and_then(serde_json::Value::as_str) {
        Some("true") => true, Some("false") => false, _ => default,
    };
    let enabled = setting("relaxedPronunciation", inherited == Language::English)
        && matches!(family, crate::synthesis::voice::VoiceFamily::Sv1 | crate::synthesis::voice::VoiceFamily::Sv2);
    let european = setting("europeanPronunciation", false);
    let dictionary = input.voice.dictionary.as_ref();
    let resolved_languages:Vec<_> = notes.iter().map(|note| frontend.note_language(note, inherited)).collect();
    let languages:Vec<_>=resolved_languages.iter().map(|language|language.as_ref().copied().unwrap_or(inherited)).collect();
    let joined=hyphens::join(notes,&languages);
    let notes=joined.iter().collect::<Vec<_>>();
    let mut output = Vec::with_capacity(notes.len());
    let mut start = 0;
    while start < notes.len() {
        let language = languages[start];
        let mut end = start + 1;
        while end < notes.len() && languages[end] == language
            && notes[end-1].onset.0.checked_add(notes[end-1].duration) == Some(notes[end].onset.0) {
            end += 1;
        }
        let block = &notes[start..end];
        if enabled && language == Language::English {
            let automatic = block.iter().map(|note| {
                if let Some(phones) = special::direct(&note.lyrics) {
                    split_syllables(phones, language, tree, frontend, note.attributes.get("phoneset").and_then(serde_json::Value::as_str)==Some("xsampa"))
                } else { automatic(note, language, frontend, european,tree) }
            }).collect::<Vec<_>>();
            let mut words = block.iter().zip(&automatic).map(|(note, syllables)| relaxed::Word {
                lyrics: note.lyrics.trim().to_lowercase(),
                beats: note.duration as f64 / crate::model::QUARTER as f64,
                syllables: syllables.as_ref().cloned().unwrap_or_else(|_| vec![vec!["sil".into()]]),
            }).collect::<Vec<_>>();
            relaxed::apply(&mut words, tree,frontend)?;
            for ((_note, word), original) in block.iter().zip(words).zip(automatic) {
                let syllables = original.map(|_| word.syllables);
                output.push(ResolvedNote::new(language, syllables));
            }
        } else {
            for note in block {

                let result = match special::direct(&note.lyrics) {
                    Some(phones) => split_syllables(phones, language, tree, frontend, note.attributes.get("phoneset").and_then(serde_json::Value::as_str)==Some("xsampa")),
                    None => automatic(note, language, frontend, european,tree),
                };
                output.push(ResolvedNote::new(language, result));
            }
            if matches!(language,Language::French|Language::Portuguese) {

                let indexes:Vec<_>=(start..end).filter(|&i|output[i].error.is_none()
                    && special::marker(&notes[i].lyrics).is_none()
                    && special::direct(&notes[i].lyrics).is_none()).collect();
                let lyrics:Vec<_>=indexes.iter().map(|&i|notes[i].lyrics.as_str()).collect();
                let mut words:Vec<_>=indexes.iter().map(|&i|output[i].syllables.clone()).collect();
                frontend.link_european_words(language,&lyrics,&mut words)?;
                for (index,syllables) in indexes.into_iter().zip(words) {output[index].syllables=syllables;}
            }
        }
        if language == Language::Mandarin {
            let eligible = |index: usize| {
                notes[index].phonemes.trim().is_empty()
                    && dictionary_entry(notes[index], language, dictionary).is_none()
                    && notes[index]
                        .attributes
                        .get("phoneset")
                        .and_then(serde_json::Value::as_str)
                        != Some("xsampa")
                    && LyricFrontend::contextual_mandarin(&notes[index].lyrics)
            };
            let longest = frontend.mandarin_longest_word()?.max(1);
            let mut first = start;
            while first < end {
                if !eligible(first) {
                    first += 1;
                    continue;
                }
                let mut stop = first + 1;
                while stop < end && eligible(stop) {
                    stop += 1;
                }
                let mut cursor = first;
                while cursor < stop {
                    let max_len = (stop - cursor).min(longest);
                    let mut matched = false;
                    for len in (2..=max_len).rev() {
                        let phrase: String = notes[cursor..cursor + len]
                            .iter()
                            .map(|note| note.lyrics.trim())
                            .collect();
                        if let Some(syllables) = frontend.mandarin_word_for_model(&phrase, tree)?
                            && syllables.len() == len
                        {
                            for (offset, syllable) in syllables.into_iter().enumerate() {
                                output[cursor + offset] =
                                    ResolvedNote::new(language, Ok(vec![syllable]));
                            }
                            cursor += len;
                            matched = true;
                            break;
                        }
                    }
                    if !matched {
                        cursor += 1;
                    }
                }
                first = stop;
            }
        }
        if language == Language::Korean {
            let eligible = |index: usize| notes[index].phonemes.trim().is_empty()
                && dictionary_entry(notes[index], language, dictionary).is_none()
                && LyricFrontend::contextual_korean(&notes[index].lyrics);
            let mut first = start;
            while first < end {
                if !eligible(first) { first += 1; continue }
                let mut stop = first + 1;
                while stop < end && eligible(stop) { stop += 1; }
                let lyrics = notes[first..stop].iter().map(|note| note.lyrics.as_str()).collect::<Vec<_>>();
                match frontend.korean_group(&lyrics) {
                    Ok(words) => for (index, syllables) in (first..stop).zip(words) {
                        output[index] = ResolvedNote::new(language, Ok(syllables));
                    },
                    Err(error) => for output_value in output.iter_mut().take(stop).skip(first) {
                        (*output_value) = ResolvedNote::new(language, Err(error.clone()));
                    },
                }
                first = stop;
            }
        }
        start = end;
    }
    for (row,note) in output.iter_mut().zip(&notes) {
        if row.error.is_none() && special::direct(&note.lyrics).is_none() {
            let normalized=row.syllables.iter().map(|syllable|syllable.iter().map(|token| {
                frontend.model_token(row.language,token,tree)
            }).collect::<Result<Vec<_>>>()).collect::<Result<Vec<_>>>();
            *row=ResolvedNote::new(row.language,normalized);
        }
        row.xsampa=frontend.xsampa(note.attributes.get("phoneset").and_then(serde_json::Value::as_str)==Some("xsampa"));
        // Dictionary entries replace the word reading, before '+' allocates
        // its syllables. A manually edited note remains a note-local override.
        if let Some((phones,xsampa))=dictionary_entry(note,row.language,dictionary) {
            let xsampa=frontend.xsampa(xsampa);
            *row=ResolvedNote::new(row.language,split_syllables(phones,row.language,tree,frontend,xsampa));
            row.xsampa=xsampa;
            row.dictionary_alphabet=Some(xsampa);
        }
        if row.error.is_none() {
            row.vietnamese = super::vietnamese::metadata(note, row.language, row.syllables.len());
        }
    }
    special::distribute(&notes, &mut output, tree, frontend, frontend.default_language())?;
    for ((note, row),language) in notes.iter().zip(&mut output).zip(resolved_languages) {

        if !note.phonemes.trim().is_empty() {
            let metadata = std::mem::take(&mut row.vietnamese);
            let xsampa=frontend.xsampa(note.attributes.get("phoneset").and_then(serde_json::Value::as_str)==Some("xsampa"));
            *row=ResolvedNote::new(row.language,split_syllables(&note.phonemes,row.language,tree,frontend,xsampa));
            row.xsampa=xsampa;
            row.vietnamese = if metadata.len() == row.syllables.len() {
                metadata
            } else {
                super::vietnamese::metadata(note, row.language, row.syllables.len())
            };
            special::validate(row,tree,frontend)?;
        }
        if let Err(error)=language {*row=ResolvedNote::new(inherited,Err(error));}
        row.syllables = finish(note, std::mem::take(&mut row.syllables));
        if row.vietnamese.len() != row.syllables.len() {
            row.vietnamese.clear();
        }
    }
    Ok(output)
}

fn split_syllables(
    phones: &str, language: Language, tree: &PreparedTree,
    frontend: &LyricFrontend, xsampa: bool,
) -> Result<Vec<Vec<String>>> {
    let xsampa=frontend.xsampa(xsampa);
    let tokens: Vec<String> = phones.split_whitespace().map(str::to_owned).collect();
    let normalize = |token: &str| frontend.input_token(language,token,xsampa,tree);
    let model_tokens=tokens.iter().map(|token|normalize(token)).collect::<Result<Vec<_>>>()?;
    let classes=model_tokens.iter().map(|token|frontend.phone_class(language,token,tree))
        .collect::<Result<Vec<_>>>()?;
    // Partition in the user's alphabet. Model aliases can spell a different sound.
    let nuclei=classes.iter().enumerate().filter_map(|(i,class)|
        matches!(class,Some("vowel"|"diphthong")).then_some(i)).collect::<Vec<_>>();
    let nuclei = if language == Language::Vietnamese {
        let written = model_tokens.iter().map(|token| frontend.display_token(language, token, false, tree))
            .collect::<Result<Vec<_>>>()?;
        super::lyrics::vietnamese::nuclei(&written, &nuclei)
    } else {
        nuclei
    };
    let parts=if language==Language::English {
        super::lyrics::english::split(tokens,&classes)
    } else if !xsampa && matches!(language,Language::French|Language::German|Language::Portuguese|Language::Italian) {
        super::lyrics::european::split(tokens,&nuclei,language)
    } else {
        let mut parts=Vec::new();let mut start=0;
        for &end in nuclei.iter().take(nuclei.len().saturating_sub(1)) {
            parts.push(tokens[start..=end].to_vec());start=end+1;
        }
        parts.push(tokens[start..].to_vec());parts
    };
    parts.into_iter().map(|part|part.iter().map(|token|normalize(token)).collect()).collect()
}
