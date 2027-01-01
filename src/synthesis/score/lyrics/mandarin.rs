use std::{collections::HashMap, fs, path::Path};

use crate::synthesis::voice::{Result, VoiceError};

mod pinyin;

#[derive(Debug)]
pub struct MandarinLexicon {
    pinyin: pinyin::Pinyin,
    words: HashMap<String, Vec<Vec<String>>>,
    longest_word: usize,
    joint: Option<super::joint::Joint>,
}

impl MandarinLexicon {
    pub fn load(directory: impl AsRef<Path>, legacy:bool) -> Result<Self> {
        let directory = directory.as_ref();
        let pinyin = pinyin::Pinyin::load(&directory.join(if legacy {"mandarin-xsampa-dict.txt"}else{"mandarin-dict.txt"}))?;
        let word_path = directory.join("cedict.txt");
        let mut words: HashMap<String, Vec<Vec<String>>> = HashMap::new();
        let mut longest_word = 0;
        for (index, line) in fs::read_to_string(&word_path)?.lines().enumerate() {
            let line = line.trim().trim_start_matches('\u{feff}');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((spellings, pronunciation)) = line.split_once('[') else {
                return Err(malformed_word(&word_path, index));
            };
            let Some(pronunciation) = pronunciation.strip_suffix(']') else {
                return Err(malformed_word(&word_path, index));
            };
            let spellings: Vec<_> = spellings.split_whitespace().collect();
            let pronunciation: Vec<_> = pronunciation
                .split_whitespace()
                .map(|syllable| syllable.to_lowercase().replace("u:", "v").replace('ü', "v"))
                .collect();
            if spellings.len() != 2 || pronunciation.is_empty() {
                return Err(malformed_word(&word_path, index));
            }
            for spelling in spellings {
                longest_word = longest_word.max(spelling.chars().count());
                let alternatives = words.entry(spelling.to_owned()).or_default();
                if !alternatives.contains(&pronunciation) {
                    alternatives.push(pronunciation.clone());
                }
            }
        }
        if words.is_empty() {
            return Err(VoiceError::new("Mandarin word dictionary is empty"));
        }
        Ok(Self {
            pinyin,
            words,
            longest_word,
            joint: (!legacy).then(|| super::joint::Joint::load(&directory.join("mandarin-jsm.data"))).flatten(),
        })
    }

    pub(super) fn tone(&self, lyrics: &str) -> Option<u8> {
        let word = lyrics.trim();
        let syllable = match self.words.get(word) {
            Some(rows) => rows.first()?.first()?.as_str(),
            None => word,
        };
        if syllable == word { self.pinyin.syllable(syllable).ok()?; }
        for c in syllable.chars().flat_map(char::to_lowercase) {
            match c {
                '1' | 'ā' | 'ē' | 'ī' | 'ō' | 'ū' | 'ǖ' => return Some(1),
                '2' | 'á' | 'é' | 'í' | 'ó' | 'ú' | 'ǘ' => return Some(2),
                '3' | 'ǎ' | 'ě' | 'ǐ' | 'ǒ' | 'ǔ' | 'ǚ' => return Some(3),
                '4' | 'à' | 'è' | 'ì' | 'ò' | 'ù' | 'ǜ' => return Some(4),
                '0' | '5' => return Some(5),
                _ => {}
            }
        }
        Some(1)
    }

    pub fn resolve(&self, lyrics: &str) -> Result<Vec<Vec<String>>> {
        let lyrics = lyrics.trim();
        if lyrics.is_empty() {
            return Err(VoiceError::new(
                "Empty Mandarin lyrics require explicit phonemes",
            ));
        }
        if self.words.contains_key(lyrics) {
            return self.resolve_word(lyrics);
        }
        let mut result = Vec::new();
        for token in lyrics.split(|ch: char| ch.is_whitespace() || ch == '\'' || ch == '’') {
            if token.is_empty() {
                continue;
            }
            if self.words.contains_key(token) {
                result.extend(self.resolve_word(token)?);
            } else if token.chars().any(is_han) {
                match self.resolve_phrase(token) {
                    Ok(phones) => result.extend(phones),
                    Err(_) if self.joint.is_some() => result.push(vec!["sil".into()]),
                    Err(error) => return Err(error),
                }
            } else {
                use unicode_normalization::UnicodeNormalization;
                use unicode_script::{Script, UnicodeScript};
                if self.joint.is_some() && token.nfc().any(|c| !c.is_ascii() && c.script() == Script::Latin) {
                    result.push(vec!["w".into()]);
                    continue;
                }
                let syllables=self.pinyin.resolve(token).or_else(|missing| {
                    let token=token.trim_end_matches(['0','1','2','3','4','5']).to_lowercase();
                    self.joint.as_ref().map(|model| vec![model.approximate(&token)
                        .unwrap_or_else(|| vec!["sil".into()])]).ok_or(missing)
                })?;
                result.extend(syllables);
            }
        }
        if result.is_empty() {
            return Err(VoiceError::new("Mandarin lyrics contain no syllables"));
        }
        Ok(result)
    }

    fn resolve_word(&self, word: &str) -> Result<Vec<Vec<String>>> {
        let alternatives = self.words.get(word).ok_or_else(|| unknown(word))?;
        alternatives.first().ok_or_else(|| unknown(word))?.iter()
            .map(|syllable| self.pinyin.syllable(syllable).map(<[_]>::to_vec)).collect()
    }

    fn resolve_phrase(&self, phrase: &str) -> Result<Vec<Vec<String>>> {
        let mut boundaries: Vec<_> = phrase.char_indices().map(|(index, _)| index).collect();
        boundaries.push(phrase.len());
        let mut start = 0;
        let mut result = Vec::new();
        while start + 1 < boundaries.len() {
            let last = (start + self.longest_word).min(boundaries.len() - 1);
            let matched = ((start + 1)..=last).rev().find(|&end| {
                self.words
                    .contains_key(&phrase[boundaries[start]..boundaries[end]])
            });
            let Some(end) = matched else {
                return Err(unknown(&phrase[boundaries[start]..]));
            };
            result.extend(self.resolve_word(&phrase[boundaries[start]..boundaries[end]])?);
            start = end;
        }
        Ok(result)
    }
}

fn malformed_word(path: &Path, zero_based_line: usize) -> VoiceError {
    VoiceError::new(format!(
        "{}:{}: expected traditional simplified [pinyin syllables]",
        path.display(),
        zero_based_line + 1
    ))
}

fn unknown(text: &str) -> VoiceError {
    VoiceError::new(format!(
        "No installed Mandarin pronunciation for {text:?}; provide explicit phonemes or spaced pinyin"
    ))
}

fn is_han(ch: char) -> bool {
    matches!(ch, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
        | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{323af}')
}
