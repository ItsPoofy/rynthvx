mod onset;
mod french;
mod portuguese;
mod german;
mod italian;
pub(in crate::synthesis::score) use onset::split;

use super::dictionary::{PhoneTable};
use crate::{model::Language,synthesis::voice::{Result,VoiceError}};
use std::path::Path;

pub(super) struct European {
    language:Language,
    words:PhoneTable,
    classes:std::collections::HashMap<String,String>,
    joint:Option<super::joint::Joint>,
    legacy:bool,
}

impl European {
    pub(super) fn phone_class(&self, token: &str) -> Option<&str> {
        self.classes.get(token).map(String::as_str)
    }

    pub fn load(directory:&Path,language:Language,catalog:&crate::model::PhonemeCatalog,legacy:bool)->Result<Self> {
        let name=match language {
            Language::French=>"french-dict.txt",
            Language::German=>"german-dict.txt",
            Language::Portuguese=>"portuguese-brazil-dict.txt",
            Language::Italian=>"italian-dict.txt",
            _=>return Err(VoiceError::new("Invalid European-language pronunciation frontend")),
        };
        let name=if legacy {match language {
            Language::French=>"french-xsampa-dict.txt",Language::German=>"german-xsampa-dict.txt",
            Language::Portuguese=>"portuguese-brazil-xsampa-dict.txt",_=>name,
        }}else{name};
        let classes=catalog.classes(language);
        let joint = if legacy { None } else {
            name.strip_suffix("-dict.txt").and_then(|stem| super::joint::Joint::load(
                &directory.join(format!("{stem}-jsm.data"))
            ))
        };
        Ok(Self {language,words:PhoneTable::load(&directory.join(name),false)?,classes,joint,legacy})
    }

    pub fn resolve(&self,lyrics:&str)->Result<Vec<Vec<String>>> {
        let spellings = lyrics.split_whitespace().collect::<Vec<_>>();
        let mut words = spellings.iter().map(|word|self.word(word)).collect::<Result<Vec<_>>>()?;
        if self.language==Language::Italian && !self.legacy {
            italian::link(&spellings, &mut words, &self.classes);
        }
        let mut syllables = words.into_iter().flatten().collect::<Vec<_>>();
        if syllables.is_empty() && self.joint.is_some() { syllables.push(vec!["sil".into()]); }
        Ok(syllables)
    }

    fn word(&self,word:&str)->Result<Vec<Vec<String>>> {
        use unicode_normalization::UnicodeNormalization;
        let word: String = word.to_lowercase().nfc().collect();
        let mut phones = if self.legacy { self.words.last(&word) } else { self.words.first(&word) }
            .or_else(|missing| {
                self.joint.as_ref().map(|model| {
                    let predicted = match self.language {
                        Language::German =>
                            model.decode(&word, true).or_else(|| model.approximate(&word)),
                        Language::French | Language::Italian => model.predict(&word)
                            .or_else(|| model.decode_uniform(&word))
                            .or_else(|| model.approximate(&word)),
                        Language::Portuguese if word.len()==2 && word.ends_with('e') =>
                            model.predict(&word),
                        _ => model.approximate(&word),
                    };
                    predicted.filter(|phones| phones.iter().all(|phone| self.classes.contains_key(phone)))
                        .unwrap_or_default()
                }).ok_or(missing)
            })?;
        if !self.legacy && self.language==Language::Portuguese
            && let Some(last) = phones.last_mut().filter(|p| *p == "-a") {
            *last = "a".into();
        }
        if phones.is_empty() { return Ok(Vec::new()); }
        let nuclei=phones.iter().enumerate().filter_map(|(i,p)|
            self.classes.get(p).filter(|c|matches!(c.as_str(),"vowel"|"diphthong")).map(|_|i)).collect::<Vec<_>>();
        let mut syllables=split(phones,&nuclei,self.language);
        if self.language==Language::German {german::prepare(&mut syllables,&self.classes);}
        Ok(syllables)
    }

    pub(super) fn link_words(&self,lyrics:&[&str],notes:&mut [Vec<Vec<String>>])->Result<()> {
        if self.legacy {return Ok(())}
        if !matches!(self.language,Language::French|Language::Portuguese) {return Ok(())}
        let mut spellings=Vec::new();let mut words=Vec::new();let mut owners=Vec::new();
        for (index,(&lyrics,parts)) in lyrics.iter().zip(notes.iter()).enumerate() {
            if parts.len()==1 && parts[0].as_slice()==["sil"] {
                spellings.push(lyrics);words.push(parts.clone());owners.push(index);
                continue;
            }
            let mut first:usize=0;
            for word in lyrics.split_whitespace() {
                let count=self.word(word)?.len();
                let end=first.checked_add(count).filter(|&end|end<=parts.len())
                    .ok_or_else(||VoiceError::new("Automatic pronunciation word and syllable counts differ"))?;
                spellings.push(word);words.push(parts[first..end].to_vec());owners.push(index);first=end;
            }
            if first!=parts.len(){return Err(VoiceError::new("Automatic pronunciation word and syllable counts differ"))}
        }
        match self.language {
            Language::French=>french::link(&spellings,&mut words,&self.classes),
            Language::Portuguese=>portuguese::link(&spellings,&mut words,&self.classes),
            _=>unreachable!(),
        }
        for parts in notes.iter_mut(){parts.clear()}
        for (owner,parts) in owners.into_iter().zip(words) {notes[owner].extend(parts)}
        Ok(())
    }
}
