use super::{Extra, Language};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DonorPhone {
    pub language: Language,
    pub symbol: String,
}

pub fn phone_donors(attributes: &Extra, text: &str) -> Option<Vec<Option<DonorPhone>>> {
    let data = attributes.get("advancedDictionaryPhones")?;
    if data.get("text")?.as_str()? != text {
        return None;
    }
    let rows = data.get("donors")?.as_array()?;
    if rows.len() != text.split_whitespace().count() {
        return None;
    }
    rows.iter()
        .map(|row| {
            if row.is_null() {
                return Some(None);
            }
            let language = Language::parse(row.get("language")?.as_str()?)?;
            let symbol = row.get("symbol")?.as_str()?;
            if symbol.is_empty() || symbol.chars().any(char::is_whitespace) {
                return None;
            }
            Some(Some(DonorPhone { language, symbol: symbol.to_owned() }))
        })
        .collect()
}

pub fn automatic_pronunciation(attributes: &Extra, model: &str, word: &str) -> bool {
    attributes
        .get("advancedDictionaryAuto")
        .and_then(|v| v.as_bool())
        .unwrap_or_else(|| saved_options(attributes, model, word) == (None, None))
}

pub fn advanced_note_options<'a>(
    attributes: &'a Extra,
    model: &str,
    word: &str,
) -> (Option<&'a str>, Option<bool>) {
    if attributes.get("advancedDictionaryAuto").and_then(|v| v.as_bool()) == Some(true) {
        return (None, None);
    }
    saved_options(attributes, model, word)
}

fn saved_options<'a>(attributes: &'a Extra, model: &str, word: &str) -> (Option<&'a str>, Option<bool>) {
    let detail = attributes
        .get("advancedDictionaryPronunciation")
        .filter(|v| v["model"].as_str() == Some(model) && v["word"].as_str() == Some(word));
    let reading = detail.and_then(|v| v["reading"].as_str());
    let singing = attributes
        .get("advancedDictionarySinging")
        .and_then(|v| v.as_bool())
        .or_else(|| detail.and_then(|v| v["singing"].as_bool()));
    (reading, singing)
}
