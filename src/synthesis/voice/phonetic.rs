mod basis;
mod spelling;

use super::{Result, VoiceError, array, range, sum, u32_at};
use std::collections::BTreeMap;

pub const PHONETIC_MAP_TYPE_ID: [u8; 16] = [
    0x1a, 0xd8, 0xac, 0x33, 0x42, 0xf3, 0x0a, 0xed, 0x5b, 0x30, 0xff, 0x9b, 0xa9, 0xf0, 0x78, 0x21,
];
const FIELDS: [&str; 16] = [
    "system_category",
    "voicing",
    "obstruent",
    "rhoticity",
    "nasality",
    "v_height",
    "v_front",
    "rounding",
    "c_stricture",
    "c_place",
    "c2_place",
    "aspiration",
    "tenseness",
    "v2_height",
    "v2_front",
    "v2_rounding",
];

pub struct PhoneticMap {
    pub languages: Vec<String>,
    entries: BTreeMap<String, usize>,
    rows: Vec<Descriptor>,
    symbols: BTreeMap<String, Vec<String>>,
}

struct Descriptor {
    token: String,
    category: String,
    fields: [f32; 16],
}

impl PhoneticMap {

    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if array::<16>(bytes, 0)? != PHONETIC_MAP_TYPE_ID {
            return Err(VoiceError::new("Resource is not a phonetic descriptor map"));
        }
        let mut reader = Reader { bytes, offset: 16 };
        let languages = reader.strings()?;
        let fields = reader.strings()?;
        if languages.is_empty() || fields.len() != FIELDS.len() {
            return Err(VoiceError::new(
                "Phonetic descriptor schema has invalid dimensions",
            ));
        }
        let indices = FIELDS
            .iter()
            .map(|name| {
                fields
                    .iter()
                    .position(|f| f == name)
                    .ok_or_else(|| VoiceError::new(format!("Missing phonetic descriptor {name}")))
            })
            .collect::<Result<Vec<_>>>()?;
        let enum_count = reader.count(8)?;
        let mut enums = BTreeMap::new();
        for _ in 0..enum_count {
            let name = reader.string()?;
            let count = reader.count(8)?;
            let mut values = BTreeMap::new();
            for _ in 0..count {
                let label = reader.string()?;
                let value = reader.scalar()?;
                if !value.is_finite() || values.insert(label, value).is_some() {
                    return Err(VoiceError::new("Invalid phonetic descriptor enumeration"));
                }
            }
            if enums.insert(name, values).is_some() {
                return Err(VoiceError::new("Duplicate phonetic descriptor enumeration"));
            }
        }

        if reader.word()? != 1000 {
            return Err(VoiceError::new("Unknown phonetic descriptor quantization"));
        }
        let count = reader.count(4 + 16 * 4)?;
        let mut entries = BTreeMap::new();
        let categories = enums.get(FIELDS[0]).ok_or_else(|| VoiceError::new("Missing phonetic categories"))?;
        let mut rows = Vec::with_capacity(count);
        let mut symbols = BTreeMap::<String,Vec<String>>::new();
        for _ in 0..count {
            let key = reader.string()?;
            let mut stored = [0.0; 16];
            for value in &mut stored {
                *value = reader.scalar()?;
            }
            let row = std::array::from_fn(|i| stored[indices[i]]);
            let (token, language) = key.rsplit_once('*')
                .ok_or_else(|| VoiceError::new("Invalid phonetic descriptor key"))?;
            let category = categories.iter().find(|(_,v)| **v == row[0])
                .ok_or_else(||VoiceError::new("Unknown phonetic category"))?.0;
            if token.is_empty() || (!language.is_empty() && !languages.iter().any(|s| s == language)) {
                return Err(VoiceError::new("Invalid phonetic descriptor language or symbol"));
            }
            symbols.entry(language.into()).or_default().push(token.into());
            rows.push(Descriptor { token:token.into(), category:category.clone(), fields:row });
            if entries.insert(key, rows.len()-1).is_some() {
                return Err(VoiceError::new("Duplicate phonetic descriptor key"));
            }
        }
        if reader.offset != bytes.len() || entries.is_empty() {
            return Err(VoiceError::new(
                "Phonetic descriptor map has trailing or missing entries",
            ));
        }
        Ok(Self { languages, entries, rows, symbols })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn index(&self, language:&str, symbol:&str) -> Option<usize> {
        self.entries.get(&format!("{symbol}*{language}"))
            .or_else(||self.entries.get(&format!("{symbol}*"))).copied()
    }

    pub(crate) fn symbols(&self, language:&str) -> &[String] {
        self.symbols.get(language).map_or(&[],Vec::as_slice)
    }

    pub(crate) fn resolve(&self, language:&str, token:&str) -> Result<super::ResolvedPhone<'_>> {
        let language=crate::model::Language::parse(language).map_or(language,|l|l.id());
        let language_index=self.languages.iter().position(|s|s==language)
            .ok_or_else(|| VoiceError::new(format!("Missing phonetic language {language}")))?;
        let native=super::phones::resource::native(token).unwrap_or(token);
        let index=self.index(language,native)
            .ok_or_else(||VoiceError::new(format!("Unknown {language} phoneme {native}")))?;
        let phone=&self.rows[index];
        Ok(super::ResolvedPhone {
            language_index, selected_phone_set:&self.languages[language_index],
            local_stored_index:Some(index), source_class:Some(&phone.category),
            unified_phone_index:index, unified_symbol:&phone.token, used_silence_fallback:false
        })
    }

    pub(crate) fn row(&self, index:usize)->Result<[f32;73]> {
        let entry=self.rows.get(index).ok_or_else(||VoiceError::new("Phonetic descriptor outside map"))?;
        basis::encode(&entry.fields)
    }

    pub fn encode(&self, language: &str, token: &str) -> Result<[f32; 73]> {
        self.row(self.resolve(language,token)?.unified_phone_index)
    }

}

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}
impl Reader<'_> {
    fn word(&mut self) -> Result<u32> {
        let v = u32_at(self.bytes, self.offset)?;
        self.offset = sum(self.offset, 4)?;
        Ok(v)
    }
    fn count(&mut self, minimum_bytes: usize) -> Result<usize> {
        let count = self.word()? as usize;
        if count > (self.bytes.len() - self.offset) / minimum_bytes {
            return Err(VoiceError::new(
                "Phonetic metadata count exceeds remaining bytes",
            ));
        }
        Ok(count)
    }
    fn string(&mut self) -> Result<String> {
        let n = self.word()? as usize;
        let bounds = range(self.offset, n, self.bytes.len())?;
        let s = std::str::from_utf8(&self.bytes[bounds.clone()])
            .map_err(|_| VoiceError::new("Phonetic metadata contains invalid UTF-8"))?;
        self.offset = bounds.end;
        Ok(s.to_owned())
    }
    fn strings(&mut self) -> Result<Vec<String>> {
        let n = self.count(4)?;
        (0..n).map(|_| self.string()).collect()
    }
    fn scalar(&mut self) -> Result<f32> {
        Ok(f32::from_bits(self.word()?))
    }
}
