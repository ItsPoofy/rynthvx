use super::{SynthesisSettings, VoiceSelection};
use crate::{model::{Language, PhonemeFormat}, synthesis::voice::{VoiceCatalogEntry, VoiceConfiguration, VoiceFamily, VoiceRevision}};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhonemeVersion { R1Std, R2Std, R2Ai, R2AiFlat, R3Ai, R3Ai2Earlier, R3Ai2, R3Ai2Beta2041, R3Ai2Beta2051, R3Ai2Beta2052 }
impl PhonemeVersion {
    pub const ALL:[Self;10]=[Self::R1Std,Self::R2Std,Self::R2Ai,Self::R2AiFlat,Self::R3Ai,Self::R3Ai2Earlier,Self::R3Ai2,Self::R3Ai2Beta2041,Self::R3Ai2Beta2051,Self::R3Ai2Beta2052];
    pub const BETA:[Self;3]=[Self::R3Ai2Beta2051,Self::R3Ai2Beta2052,Self::R3Ai2Beta2041];
    pub fn label(self)->&'static str {match self {
        Self::R1Std=>"R1 STD",Self::R2Std=>"R2 STD",Self::R2Ai=>"R2 AI",
        Self::R2AiFlat=>"R2 AI Flat",Self::R3Ai=>"R3 AI",
        Self::R3Ai2Earlier=>"R3 AI 2 (<204b1)",Self::R3Ai2=>"R3 AI 2 (≥205)",
        Self::R3Ai2Beta2041=>"R3 AI 2 (204b1)",Self::R3Ai2Beta2051=>"R3 AI 2 (205b1)",Self::R3Ai2Beta2052=>"R3 AI 2 (205b2)"}}
    pub fn entry(entry:&VoiceCatalogEntry)->Option<Self> {
        Self::family(entry.family?,entry.database_id.starts_with("flat:"),entry.revision)
    }
    pub fn configuration(config:&VoiceConfiguration,flat:bool)->Result<Self,String> {
        Self::family(config.family,flat,config.version.parse()?)
            .ok_or_else(||format!("{}: {}",config.version,crate::i18n::t("PHONEME_DATA_REQUIRED")))
    }
    pub fn format(self)->PhonemeFormat {match self {
        Self::R3Ai2Earlier=>PhonemeFormat::Original,
        Self::R3Ai2|Self::R3Ai2Beta2051|Self::R3Ai2Beta2052=>PhonemeFormat::System,
        _=>PhonemeFormat::Auto,
    }}
    pub fn family(family:VoiceFamily,flat:bool,revision:VoiceRevision)->Option<Self> {match family {
        VoiceFamily::R1Std=>Some(Self::R1Std),VoiceFamily::R2Std=>Some(Self::R2Std),
        VoiceFamily::Sv1 if flat=>Some(Self::R2AiFlat),
        VoiceFamily::Sv1=>Some(Self::R2Ai),VoiceFamily::Sv2Compatible=>Some(Self::R3Ai),
        VoiceFamily::Sv2 if revision==VoiceRevision::beta(204,1)=>Some(Self::R3Ai2Beta2041),
        VoiceFamily::Sv2 if revision==VoiceRevision::beta(205,1)=>Some(Self::R3Ai2Beta2051),
        VoiceFamily::Sv2 if revision==VoiceRevision::beta(205,2)=>Some(Self::R3Ai2Beta2052),
        VoiceFamily::Sv2 if revision<VoiceRevision::beta(204,1)=>Some(Self::R3Ai2Earlier),
        VoiceFamily::Sv2 if revision>=VoiceRevision::release(205)=>Some(Self::R3Ai2),
        VoiceFamily::Sv2=>None}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum PhonemeSource {
    Preset(PhonemeVersion),
    Custom(u64),
}

impl PhonemeSource {
    pub fn format(self)->PhonemeFormat {
        match self {
            Self::Preset(v) => v.format(),
            Self::Custom(_) => PhonemeFormat::Auto,
        }
    }
}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct CustomDictionary {
    pub id: u64,
    pub title: String,
    pub path: PathBuf,
}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
struct Binding {
    voice: VoiceSelection,
    source: PhonemeSource,
}

#[derive(Clone,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default,deny_unknown_fields)]
pub struct PhonemeData {
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub custom: Vec<CustomDictionary>,
    #[serde(skip_serializing_if="Vec::is_empty")]
    overrides: Vec<Binding>,
    pub r1_std:Option<PathBuf>,pub r2_std:Option<PathBuf>,pub r2_ai:Option<PathBuf>,
    pub r2_ai_flat:Option<PathBuf>,pub r3_ai:Option<PathBuf>,
    pub r3_ai_2_earlier:Option<PathBuf>,pub r3_ai_2:Option<PathBuf>,
    pub r3_ai_2_204b1:Option<PathBuf>,pub r3_ai_2_205b1:Option<PathBuf>,pub r3_ai_2_205b2:Option<PathBuf>,
}
impl PhonemeData {
    pub fn selected(&self, database:&str, revision:VoiceRevision)->Option<PhonemeSource> {
        self.overrides.iter().find(|b| b.voice.database_id==database && b.voice.revision==revision).map(|b|b.source)
    }

    pub fn select(&mut self, voice:VoiceSelection, source:Option<PhonemeSource>) {
        if self.selected(&voice.database_id,voice.revision)==source { return; }
        self.overrides.retain(|b| b.voice!=voice);
        if let Some(source)=source {self.overrides.push(Binding{voice,source});}
    }

    pub fn add(&mut self, title:String, path:PathBuf) {
        let mut id=1;
        while self.custom.iter().any(|d|d.id==id) {id+=1;}
        self.custom.push(CustomDictionary{id,title,path});
    }

    pub fn remove(&mut self, id:u64) {
        self.custom.retain(|entry|entry.id!=id);
        self.overrides.retain(|binding| binding.source!=PhonemeSource::Custom(id));
    }

    pub fn sources(&self)->impl Iterator<Item=PhonemeSource> + '_ {
        PhonemeVersion::ALL.into_iter().map(PhonemeSource::Preset)
            .chain(self.custom.iter().map(|v|PhonemeSource::Custom(v.id)))
    }

    pub fn name(&self, source: PhonemeSource) -> Option<&str> {
        match source {
            PhonemeSource::Preset(version)=> Some(version.label()),
            PhonemeSource::Custom(id)=>self.custom.iter().find(|item|item.id==id).map(|item|item.title.as_str()),
        }
    }

    pub fn path(&self, source:PhonemeSource)->Option<&Path> {
        match source {
            PhonemeSource::Preset(version) => self.get(version),
            PhonemeSource::Custom(id)=>self.custom.iter().find(|item|item.id==id)
                .map(|item|item.path.as_path()).filter(|p|!p.as_os_str().is_empty()),
        }
    }

    pub fn get(&self,version:PhonemeVersion)->Option<&Path> {match version {
        PhonemeVersion::R1Std=>&self.r1_std,PhonemeVersion::R2Std=>&self.r2_std,
        PhonemeVersion::R2Ai=>&self.r2_ai,PhonemeVersion::R2AiFlat=>&self.r2_ai_flat,
        PhonemeVersion::R3Ai=>&self.r3_ai,PhonemeVersion::R3Ai2Earlier=>&self.r3_ai_2_earlier,
        PhonemeVersion::R3Ai2=>&self.r3_ai_2,
        PhonemeVersion::R3Ai2Beta2041=>&self.r3_ai_2_204b1,PhonemeVersion::R3Ai2Beta2051=>&self.r3_ai_2_205b1,
        PhonemeVersion::R3Ai2Beta2052=>&self.r3_ai_2_205b2}.as_deref().filter(|p|!p.as_os_str().is_empty())}
    pub fn resolve(&self, version: PhonemeVersion) -> Option<PathBuf> {
        let configured = self.get(version)?;
        let resolved = resolve_phoneme_directory(version, configured);
        // Keep explicitly configured old text catalogues, but never fall back to an AI2-only folder.
        if version == PhonemeVersion::R2Ai
            && !has_phoneme_files(version, &resolved)
            && !Language::ALL.into_iter().any(|language| {
                resolved.join(format!("{}.txt", language.phone_set())).is_file()
            })
        {
            return None;
        }
        Some(resolved)
    }

    pub fn set(&mut self,version:PhonemeVersion,path:Option<PathBuf>) {let field=match version {
        PhonemeVersion::R1Std=>&mut self.r1_std,PhonemeVersion::R2Std=>&mut self.r2_std,
        PhonemeVersion::R2Ai=>&mut self.r2_ai,PhonemeVersion::R2AiFlat=>&mut self.r2_ai_flat,
        PhonemeVersion::R3Ai=>&mut self.r3_ai,PhonemeVersion::R3Ai2Earlier=>&mut self.r3_ai_2_earlier,
        PhonemeVersion::R3Ai2=>&mut self.r3_ai_2,
        PhonemeVersion::R3Ai2Beta2041=>&mut self.r3_ai_2_204b1,PhonemeVersion::R3Ai2Beta2051=>&mut self.r3_ai_2_205b1,
        PhonemeVersion::R3Ai2Beta2052=>&mut self.r3_ai_2_205b2};*field=path;}
}
fn prefers_v2_data(version: PhonemeVersion) -> bool {
    matches!(
        version,
        PhonemeVersion::R3Ai2 | PhonemeVersion::R3Ai2Beta2051 | PhonemeVersion::R3Ai2Beta2052
    )
}

pub(super) fn has_std_table(directory: &Path, legacy: bool) -> bool {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let filename = entry.file_name();
        let name = filename.to_string_lossy();
        let modern = name.strip_suffix("-phones.txt").is_some_and(|stem| stem.contains('-'));
        let old = legacy && name.ends_with(".txt") && name.contains('-')
            && !name.ends_with("-dict.txt") && !name.starts_with("cedict-");
        (modern || old) && entry.path().is_file()
    })
}

fn has_phoneme_files(version: PhonemeVersion, directory: &Path) -> bool {
    if !directory.is_dir() {
        return false;
    }
    if prefers_v2_data(version) {
        return directory.join("phoneme-table.tsv").is_file();
    }
    if version == PhonemeVersion::R2Ai {
        return Language::ALL.into_iter().any(|language| {
            directory.join(format!("{}-phones.txt", language.phone_set())).is_file()
        });
    }
    if version == PhonemeVersion::R2AiFlat {
        return Language::ALL.into_iter().any(|language| {
            let phones = language.phone_set();
            directory.join(format!("{phones}-phones.txt")).is_file()
                || directory.join(format!("{phones}-phones.data")).is_file()
        });
    }
    if matches!(version, PhonemeVersion::R1Std | PhonemeVersion::R2Std) {
        return has_std_table(directory, version == PhonemeVersion::R1Std);
    }
    [
        "japanese-romaji-phones.txt",
        "english-arpabet-phones.txt",
        "mandarin-xsampa-phones.txt",
        "phoneme-table.tsv",
    ]
    .iter()
    .any(|name| directory.join(name).is_file())
}

fn resolve_phoneme_directory(version: PhonemeVersion, configured: &Path) -> PathBuf {
    if has_phoneme_files(version, configured) {
        return configured.to_path_buf();
    }
    if matches!(version, PhonemeVersion::R1Std | PhonemeVersion::R2Std)
        && has_phoneme_files(version, &configured.join("custom-clf-data"))
    {
        return configured.join("custom-clf-data");
    }
    let subdirs = if prefers_v2_data(version) {
        ["clf-data2", "clf-data"]
    } else {
        ["clf-data", "clf-data2"]
    };
    for sub in subdirs {
        let candidate = configured.join(sub);
        if has_phoneme_files(version, &candidate) {
            return candidate;
        }
    }
    configured.to_path_buf()
}
impl SynthesisSettings {
    pub fn converts_phones(&self, database:&str, family:VoiceFamily, revision:VoiceRevision) -> bool {
        let Some(version) = PhonemeVersion::family(family, false, revision) else {return false};
        if !matches!(version, PhonemeVersion::R3Ai | PhonemeVersion::R3Ai2Earlier | PhonemeVersion::R3Ai2Beta2041) {
            return false;
        }
        let Some(source) = self.source_for(database,family,revision) else {return false};
        match source.format() {
            PhonemeFormat::System=>true,
            PhonemeFormat::Original=>false,
            PhonemeFormat::Auto=>matches!(source,PhonemeSource::Custom(_))
                && self.phoneme_data.path(source).is_some_and(|dir|dir.join("phoneme-table.tsv").is_file()),
        }
    }

    pub fn converter_for(&self,entry:&VoiceCatalogEntry)->Result<Option<&Path>,String> {
        let Some(family)=entry.family else {return Ok(None)};
        self.conversion_for_voice(&entry.database_id,family,entry.revision)
    }

    pub fn conversion_for_voice(&self,database:&str,family:VoiceFamily,revision:VoiceRevision)->Result<Option<&Path>,String> {
        if !self.converts_phones(database,family,revision) {return Ok(None)}
        Ok(self.phone_conversion.as_deref().filter(|path| path.is_file()))
    }

    pub fn default_phonemes(&self, database:&str, family:VoiceFamily,revision:VoiceRevision)->Option<PhonemeVersion> {
        let version=PhonemeVersion::family(family,database.starts_with("flat:"),revision)?;
        let preferred = self.phoneme_version_for(family, version);
        if PhonemeVersion::BETA.contains(&preferred)
            && self.resolve_or_discover_phoneme_directory(preferred).is_none()
        {
            Some(PhonemeVersion::R3Ai2)
        } else {
            Some(preferred)
        }
    }

    pub fn source_for(&self,database:&str,family:VoiceFamily,revision:VoiceRevision)->Option<PhonemeSource> {
        self.phoneme_data.selected(database,revision)
            .or_else(||self.default_phonemes(database,family,revision).map(PhonemeSource::Preset))
    }

    pub fn phoneme_source(&self, entry:&VoiceCatalogEntry)->Option<PhonemeSource> {
        self.source_for(&entry.database_id, entry.family?, entry.revision)
    }

    pub fn phoneme_directory(&self, entry: &VoiceCatalogEntry) -> Option<PathBuf> {
        self.require_voice_phonemes(&entry.database_id, entry.family?, entry.revision).ok().map(|(path, _)| path)
    }

    pub fn require_voice_phonemes(&self, database: &str, family: VoiceFamily, revision: VoiceRevision)
        -> Result<(PathBuf, PhonemeFormat), String>
    {
        let source = self.source_for(database, family, revision)
            .ok_or_else(|| crate::i18n::t("PHONEME_DATA_REQUIRED").to_owned())?;
        let path = match source {
            PhonemeSource::Preset(version) => self.require_phoneme_directory(version)?,
            PhonemeSource::Custom(_) => self.phoneme_data.path(source).filter(|p| p.is_dir())
                .ok_or_else(|| crate::i18n::t("PHONEME_DATA_REQUIRED").to_owned())?.to_owned(),
        };
        Ok((path, source.format()))
    }



    pub(crate) fn phoneme_version_for(&self, family: VoiceFamily, version: PhonemeVersion) -> PhonemeVersion {
        if family == VoiceFamily::Sv2
            && matches!(version, PhonemeVersion::R3Ai2Earlier | PhonemeVersion::R3Ai2Beta2041 | PhonemeVersion::R3Ai2)
            && self.resolve_or_discover_phoneme_directory(PhonemeVersion::R3Ai2)
                .is_some_and(|path| path.join("phoneme-table.tsv").is_file())
        {
            return PhonemeVersion::R3Ai2;
        }
        let force_unified = self.experiments.phone_conversion || self.phone_conversion.is_some();
        if force_unified
            && matches!(version,PhonemeVersion::R3Ai|PhonemeVersion::R3Ai2Earlier|PhonemeVersion::R3Ai2
                |PhonemeVersion::R3Ai2Beta2041|PhonemeVersion::R3Ai2Beta2051|PhonemeVersion::R3Ai2Beta2052) {
            PhonemeVersion::R3Ai2
        } else {version}
    }
    pub fn resolve_or_discover_phoneme_directory(&self, version: PhonemeVersion) -> Option<PathBuf> {
        if let Some(configured) = self.phoneme_data.resolve(version)
            && has_phoneme_files(version, &configured)
        {
            return Some(configured);
        }
        let roots = self.phoneme_sources.iter().cloned()
            .chain(crate::synthesis::install::phonemes_folder().ok())
            .chain(self.scan_roots().into_iter().map(|(_, root)| root));
        for root in roots {
            let candidate = resolve_phoneme_directory(version, &root);
            if has_phoneme_files(version, &candidate) {
                return Some(candidate);
            }
        }
        if let Some(legacy_models) = self.r2_ai_flat_models.as_deref() {
            let candidate = resolve_phoneme_directory(version, legacy_models);
            if has_phoneme_files(version, &candidate) {
                return Some(candidate);
            }
        }
        self.phoneme_data.resolve(version)
    }

    pub fn require_phoneme_directory(&self, version: PhonemeVersion) -> Result<PathBuf, String> {
        self.resolve_or_discover_phoneme_directory(version)
            .filter(|p| p.is_dir())
            .ok_or_else(|| format!("{}: {}", version.label(), crate::i18n::t("PHONEME_DATA_REQUIRED")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn flat_uses_native_tables_even_if_an_ai2_directory_comes_first() {
        let unique = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("rynthvx-flat-native-{}-{unique}", std::process::id()));
        let native = root.join("clf-data");
        let system = root.join("clf-data2");
        fs::create_dir_all(&native).unwrap();
        fs::create_dir_all(&system).unwrap();
        fs::write(system.join("phoneme-table.tsv"), b"table").unwrap();
        fs::write(native.join("english-arpabet-phones.txt"), b"native").unwrap();
        let settings = SynthesisSettings {
            phoneme_sources: vec![system, native.clone()],
            ..Default::default()
        };
        assert_eq!(settings.resolve_or_discover_phoneme_directory(PhonemeVersion::R2AiFlat), Some(native));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn resolve_steps_into_clf_data_when_pointed_at_install_root() {
        let unique = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("rynthvx-phoneme-resolve-{unique}"));
        let clf = root.join("clf-data");
        let clf2 = root.join("clf-data2");
        fs::create_dir_all(&clf).unwrap();
        fs::create_dir_all(&clf2).unwrap();
        fs::write(clf.join("japanese-romaji-phones.data"), b"data").unwrap();
        fs::write(clf2.join("phoneme-table.tsv"), b"Language\tPhoneme (System)\n").unwrap();

        let data = PhonemeData {
            r2_ai_flat: Some(root.clone()),
            r3_ai_2: Some(root.clone()),
            ..Default::default()
        };
        assert_eq!(data.resolve(PhonemeVersion::R2AiFlat).as_deref(), Some(clf.as_path()));
        assert_eq!(data.resolve(PhonemeVersion::R3Ai2).as_deref(), Some(clf2.as_path()));

        let settings = SynthesisSettings {
            voice_sources: vec![root.clone()],
            ..Default::default()
        };
        assert_eq!(
            settings.resolve_or_discover_phoneme_directory(PhonemeVersion::R2AiFlat).as_deref(),
            Some(clf.as_path())
        );

        let _ = fs::remove_dir_all(&root);
    }
}
