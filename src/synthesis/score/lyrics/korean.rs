mod phonology;

use super::dictionary::{PhoneTable, Phones, unknown};
use crate::synthesis::voice::Result;
use std::path::Path;

pub(super) struct Korean {
    phones: PhoneTable,
    legacy: bool,
    joint: Option<super::joint::Joint>,
}

impl Korean {
    pub(super) fn contextual_word(text: &str) -> bool {
        phonology::syllables(text).is_some()
    }

    pub(super) fn resolve_group(&self, lyrics: &[&str]) -> Result<Vec<Vec<Phones>>> {
        let mut counts = Vec::with_capacity(lyrics.len());
        let mut joined = Vec::new();
        for text in lyrics {
            let syllables = phonology::syllables(text).ok_or_else(|| unknown(text))?;
            counts.push(syllables.len());
            joined.extend(syllables);
        }
        let romanized = phonology::rewrite(joined);
        let mut phones = romanized
            .iter()
            .map(|syllable| self.phones.get(syllable))
            .collect::<Result<Vec<_>>>()?;
        if !self.legacy
            && let Some(initial) = phones.first_mut().and_then(|phones| phones.first_mut())
            && let Some(replacement) = match initial.as_str() {
                "g" => Some("K"),
                "d" => Some("T"),
                "b" => Some("P"),
                "j" => Some("J"),
                _ => None,
            } {
                *initial = replacement.into();
            }
        let mut offset = 0;
        Ok(counts
            .into_iter()
            .map(|count| {
                let word = phones[offset..offset + count].to_vec();
                offset += count;
                word
            })
            .collect())
    }

    pub fn load(directory: &Path, legacy: bool) -> Result<Self> {
        Ok(Self {
            phones: PhoneTable::load(
                &directory.join(if legacy {
                    "korean-xsampa-dict.txt"
                } else {
                    "korean-dict.txt"
                }),
                false,
            )?,
            legacy,
            joint: (!legacy).then(|| super::joint::Joint::load(&directory.join("korean-jsm.data"))).flatten(),
        })
    }

    pub fn resolve(&self, lyrics: &str) -> Result<Vec<Phones>> {
        let mut output = Vec::new();
        for word in lyrics.split_whitespace() {
            let mut syllables = if word.is_ascii() {
                let word = word.to_lowercase();
                match self.phones.segment(&word) {
                    Ok(syllables) => syllables,
                    Err(error) => {
                        let Some(model) = &self.joint else { return Err(error); };
                        model.approximate(&word).map_or_else(Vec::new, |phones|
                            super::dictionary::split_nuclei(phones,
                                &["a","eo","o","u","eu","e","ae","i"].map(str::to_owned)))
                    }
                }
            } else {
                let parts = phonology::syllables(word).ok_or_else(|| unknown(word))?;
                let parts = phonology::rewrite(parts);
                parts
                    .into_iter()
                    .map(|part| self.phones.get(&part))
                    .collect::<Result<Vec<_>>>()?
            };
            // The dictionary distinguishes voiced onsets from unreleased codas;
            // a word-initial lax stop is the corresponding unvoiced onset.
            if !self.legacy
                && let Some(first) = syllables.first_mut().and_then(|s| s.first_mut())
            {
                let initial = match first.as_str() {
                    "g" => Some("K"),
                    "d" => Some("T"),
                    "b" => Some("P"),
                    "j" => Some("J"),
                    _ => None,
                };
                if let Some(value) = initial {
                    *first = value.into();
                }
            }
            output.extend(syllables);
        }
        if output.is_empty() {
            return if self.joint.is_some() { Ok(vec![vec!["sil".into()]]) } else { Err(unknown(lyrics)) };
        }
        Ok(output)
    }
}
