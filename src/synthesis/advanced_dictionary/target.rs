use super::{DictionaryModel, ModelFile, Syllable, schema::{Entry, Header}};
use crate::synthesis::score::{ClfJoint, dictionary_transcription};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use unicode_normalization::UnicodeNormalization;

type Alphabet = BTreeMap<String, (Vec<String>, bool)>;

pub(super) struct Directory {
    root: PathBuf,
    tables: Vec<ModelFile>,
    alphabets: BTreeMap<String, Arc<Alphabet>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Source {
    tables: Vec<ModelFile>,
    files: Vec<ModelFile>,
    graphs: Vec<Option<ModelFile>>,
    alphabets: Vec<Arc<Alphabet>>,
}

impl Directory {
    pub fn open(root: &Path) -> Result<Self, String> {
        let mut alphabets = BTreeMap::<String, Alphabet>::new();
        let mut tables = Vec::new();
        for name in ["phoneme-table.tsv", "phoneme-table-ext.tsv"] {
            let path = root.join(name);
            if !path.is_file() { continue; }
            tables.push(ModelFile::new(&path, path.metadata().map_err(|e| e.to_string())?));
            for line in fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?.lines().skip(1) {
                let mut columns = line.split('\t');
                let (Some(language), Some(symbol), Some(code), Some(class)) =
                    (columns.next(), columns.next(), columns.next(), columns.next())
                else { continue; };
                if let Some(atoms) = decode(code, class) {
                    alphabets.entry(language.to_lowercase()).or_default()
                        .insert(symbol.into(), (atoms, matches!(class, "vowel" | "diphthong")));
                }
            }
        }
        if alphabets.is_empty() { return Err("Missing target phoneme table".into()); }
        Ok(Self { root: root.to_owned(), tables, alphabets: alphabets.into_iter().map(|(k, v)| (k, Arc::new(v))).collect() })
    }

    pub fn source(&self, header: &Header) -> Option<Source> {
        let mut names: Vec<_> = header.resource_files.keys()
            .filter_map(|file| file.strip_suffix("-dict.txt"))
            .collect();
        let variety = header.variety.to_ascii_lowercase();
        if names.is_empty() { names.push(&variety); }
        let mut files = Vec::new();
        let mut graphs = Vec::new();
        let mut alphabets = Vec::new();
        for name in names {
            if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')) {
                return None;
            }
            let alphabet = self.alphabets.get(&name.to_ascii_lowercase())?;
            let path = self.root.join(format!("{name}-dict.txt"));
            let meta = path.metadata().ok()?;
            if !meta.is_file() || meta.len() == 0 { return None; }
            files.push(ModelFile::new(&path, meta));
            let graph = format!("{name}-jsm.data");
            let model = if header.resource_files.contains_key(&graph) {
                let path = self.root.join(graph);
                path.metadata().ok().filter(|meta| meta.is_file())
                    .map(|meta| ModelFile::new(&path, meta))
            } else { None };
            graphs.push(model);
            alphabets.push(alphabet.clone());
        }
        Some(Source { tables: self.tables.clone(), files, graphs, alphabets })
    }
}

fn canonical(ipa: &str) -> String {
    match ipa {
        "ə˞" => "ɚ".into(),
        "ɜ˞" => "ɝ".into(),
        _ => ipa.chars().map(|c| match c {
            'g' => 'ɡ',
            '\u{030d}' => '\u{0329}',
            other => other,
        }).nfc().collect(),
    }
}

fn decode(code: &str, class: &str) -> Option<Vec<String>> {
    if let Some(ipa) = dictionary_transcription(code, class) {
        return Some(ipa.iter().map(|s| canonical(s)).collect());
    }
    let mut stem = code.to_owned();
    let mut marks = Vec::new();
    loop {
        let Some((key, value)) = [
            ("_d", "̪"), ("_}", "̚"), ("_X", "̆"), ("_k", "̰"), ("_\"", "̈"),
            ("_A", "̘"), ("_q", "̙"), (":\\", "ˑ"),
            ("_t", if matches!(class, "vowel" | "diphthong") { "̤" } else { "ʱ" }),
        ].into_iter().find(|(key, _)| stem.ends_with(key)) else { break; };
        stem.truncate(stem.len() - key.len());
        marks.push(value);
    }
    let mut ipa = if let Some((left, right)) = stem.split_once('_')
        && !matches!(right, "h" | "j" | "w" | "G" | "?" | "0" | "v" | "n" | "l" | "=" | "~" | ">" | "^" | ":"
            | "o" | "r" | "-" | "+")
    {
        let l = dictionary_transcription(left, "")?;
        let r = dictionary_transcription(right, "")?;
        vec![format!("{}͡{}", l.join(""), r.join(""))]
    } else {
        dictionary_transcription(&stem, class)?
    };
    for mark in marks.into_iter().rev() { ipa.last_mut()?.push_str(mark); }
    Some(ipa.iter().map(|s| canonical(s)).collect())
}

impl Source {
    pub fn current(&self) -> bool {
        self.files.iter().chain(&self.tables).chain(self.graphs.iter().flatten()).all(|file| {
            file.path.metadata().is_ok_and(|meta| ModelFile::new(&file.path, meta) == *file)
        })
    }

    pub fn apply(&self, model: &mut DictionaryModel) -> Result<(), String> {
        let mut entries = Vec::new();
        let mut index = BTreeMap::<String, Vec<usize>>::new();
        let mut seen = BTreeSet::new();
        for (file, alphabet) in self.files.iter().zip(&self.alphabets) {
            let path = &file.path;
            let data = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut usable = false;
            for line in data.trim_start_matches('\u{feff}').lines() {
                let mut row = line.split_whitespace();
                let Some(word) = row.next() else { continue; };
                let word: String = word.nfc().collect();
                let Some(phones) = row.map(|t| alphabet.get(t)).collect::<Option<Vec<_>>>() else { continue; };
                if phones.is_empty() || phones.len() > 128 { continue; }
                let ipa: Vec<_> = phones.iter().flat_map(|(atoms, _)| atoms.iter()).collect();
                let identity = (word.clone(), ipa.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(" "));
                if seen.contains(&identity) {
                    usable = true;
                    continue;
                }
                let prior = model.index.get(&word).into_iter().flatten().map(|&i| &model.entries[i]).find(|e| {
                    e.syllables.iter().flat_map(|s| &s.ipa)
                        .map(|phone| canonical(phone)).eq(ipa.iter().map(|p| p.as_str()))
                });
                let entry = if let Some(old) = prior {
                    Entry { text: word.clone(), reading_id: old.reading_id.clone(), romanization: old.romanization.clone(),
                        accent: None, syllables: old.syllables.clone() }
                } else {
                    let Some(syllables) = segment(&phones) else { continue; };
                    let reading_id = format!("clf-data2:{}", identity.1);
                    Entry { text: word.clone(), reading_id, romanization: None, accent: None, syllables }
                };
                usable = true;
                seen.insert(identity);
                index.entry(word).or_default().push(entries.len());
                entries.push(entry);
            }
            if !usable { return Err("No usable target pronunciations".into()); }
        }
        let expansions = &mut model.graph.expansions;
        for (symbol, paths) in expansions.clone() {
            expansions.entry(canonical(&symbol)).or_insert(paths);
        }
        model.info.words = index.len();
        model.index = index;
        model.entries = entries;
        model.target_readers = self.graphs.iter().zip(&self.alphabets).filter_map(|(file, alphabet)| {
            Some(Reader { graph: ClfJoint::load(&file.as_ref()?.path)?, alphabet: alphabet.clone() })
        }).collect();
        model.target_bound = true;
        Ok(())
    }
}

pub(super) struct Reader {
    graph: ClfJoint,
    alphabet: Arc<Alphabet>,
}

impl Reader {
    pub(super) fn read(&self, word: &str) -> Option<Vec<Syllable>> {
        let spelling: String = word.to_lowercase().nfc().collect();
        let phones = self.graph.predict(&spelling)?;
        let phones = phones.iter().map(|phone| self.alphabet.get(phone)).collect::<Option<Vec<_>>>()?;
        segment(&phones)
    }
}

fn segment(phones: &[&(Vec<String>, bool)]) -> Option<Vec<Syllable>> {
    let mut ranges = Vec::new();
    let mut open = 0;
    let mut last_vowel = None;
    for (i, (_, vowel)) in phones.iter().enumerate() {
        if !vowel { continue; }
        if let Some(previous) = last_vowel && i > previous + 1 {
            let split = i - 1;
            ranges.push(open..split);
            open = split;
        }
        last_vowel = Some(i);
    }
    last_vowel?;
    ranges.push(open..phones.len());
    ranges.into_iter().map(|range| {
        let mut ipa = Vec::new();
        let mut nucleus = None;
        for (atoms, vowel) in &phones[range] {
            if *vowel && nucleus.is_none() { nucleus = Some(ipa.len()); }
            ipa.extend(atoms.iter().cloned());
        }
        Some(Syllable { generated: true, ipa, nucleus: nucleus?, tone: None, tone_kind: None,
            contour: None, dur_target_ms: None, f0_target_projection_cents: None })
    }).collect()
}

