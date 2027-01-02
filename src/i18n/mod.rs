mod templates;
mod languages;
pub use languages::Language;
pub(crate) use languages::pair;
use languages::catalogue;
use std::{collections::BTreeMap, sync::atomic::{AtomicUsize, Ordering}};
use serde::Deserialize;

#[derive(Deserialize)]
struct Catalogue {
    control_hints: BTreeMap<String, BTreeMap<String, String>>,
    keys: BTreeMap<String, String>,
    locales: BTreeMap<String, BTreeMap<String, String>>,
}

static LANGUAGE: AtomicUsize = AtomicUsize::new(0);

pub fn set_language(value: Language) {
    LANGUAGE.store(value.0, Ordering::Relaxed);
}

pub fn language() -> Language {
    Language(LANGUAGE.load(Ordering::Relaxed))
}

pub fn t(text:&str)->&str {
    let data=catalogue();let key=data.keys.get(text).map_or(text,String::as_str);
    [language(), Language(0)]
        .into_iter()
        .filter_map(|language| data.locales.get(language.key()))
        .find_map(|locale| locale.get(key).or_else(|| locale.get(text)).filter(|value| !value.is_empty()))
        .map_or(key, String::as_str)
}
pub fn control_hint(text:&str)->&str {
    let tables = &catalogue().control_hints;
    [language(), Language(0)]
        .into_iter()
        .filter_map(|language| tables.get(language.key()).and_then(|table| table.get(text)))
        .find(|value| !value.is_empty())
        .map_or(text, String::as_str)
}
pub fn format(source:&str,rendered:String)->String {
    let exact=t(&rendered);
    if exact!=rendered {return exact.into();}
    let translated=t(source);
    if translated==source {return rendered;}
    templates::translate(source,translated,&rendered).unwrap_or(rendered)
}

pub fn message(text:&str)->String {
    if text.is_empty() {return String::new();}
    let exact=t(text);if exact!=text {return exact.into();}
    for source in catalogue().keys.keys().filter(|s|s.contains('{')) {
        // Count templates must not consume unrelated diagnostics ending in the same word.
        if matches!(source.as_str(), "{} found" | "{} notes" | "{} tracks")
            && !text.split_whitespace().next().is_some_and(|value| value.parse::<usize>().is_ok())
        {
            continue;
        }
        let translated=t(source);
        if translated!=source && let Some(value)=templates::translate(source,translated,text) {return value;}
    }
    text.into()
}
#[macro_export]
macro_rules! lformat {
    ($template:literal $($arguments:tt)*)=>{
        $crate::i18n::format($template,format!($template $($arguments)*))
    };
}
