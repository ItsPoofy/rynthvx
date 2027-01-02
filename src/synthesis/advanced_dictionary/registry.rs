use super::{Compatibility, schema::Header, target};
use crate::{model::Language, synthesis::voice::VoiceFamily};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Seek},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct ResourceModel {
    pub id: String,
    pub variety: String,
    pub path: PathBuf,
    pub compatibility: Compatibility,
    name: Option<String>,
    aliases: Vec<String>,
    script_languages: Vec<String>,
    pub(super) file: super::ModelFile,
    pub(super) target: Option<target::Source>,
}

impl ResourceModel {
    pub fn matches_dictionary(&self, dictionary: &crate::model::PronunciationDictionary) -> bool {
        dictionary.target_model().is_some_and(|value| {
            value == self.id || value == self.variety
                || self.aliases.iter().chain(&self.script_languages).any(|v| v == value)
        })
    }

    pub fn label(&self) -> &str {
        crate::i18n::t(self.name.as_deref().unwrap_or(&self.variety))
    }

    pub fn supports(&self, family: VoiceFamily, languages: &[Language]) -> bool {
        self.target.is_some() && !family.is_standard() && self.compatibility.supports(languages)
    }

    pub fn has_target(&self) -> bool { self.target.is_some() }

    pub fn required_languages(&self) -> impl Iterator<Item=Language> + '_ {
        self.compatibility.minimum_languages.iter()
            .map(|language|super::compatibility::donor_language(language).expect("validated language"))
    }

    fn inspect(path: &Path, targets: Option<&target::Directory>) -> Result<Self, String> {
        let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
        let stamp = super::ModelFile::new(path, file.metadata().map_err(|e| e.to_string())?);
        let len = stamp.size;
        if len > 128 * 1024 * 1024 {
            return Err("Dictionary model too large".into());
        }
        let header: Header = librnni::read_header(&mut file, 0x41445031).map_err(|e| e.to_string())?;
        header.validate()?;
        let offset = file.stream_position().map_err(|e| e.to_string())?;
        if offset + header.lexicon.offset as u64 + header.lexicon.bytes as u64 != len {
            return Err("Invalid dictionary lexicon extent".into());
        }
        let target = targets.and_then(|directory| directory.source(&header));
        Ok(Self {
            id: header.id,
            variety: header.variety,
            path: path.into(),
            file: stamp,
            compatibility: header.compatibility,
            target,
            name: header.display_name.filter(|s| !s.trim().is_empty()),
            aliases: header.id_aliases,
            script_languages: header.productive_g2p.into_iter()
                .flat_map(|g| g.scripts.into_values().map(|provider| provider.language)).collect(),
        })
    }
}

#[derive(Default)]
pub(crate) struct Catalog {
    pub detected_target: Option<PathBuf>,
    pub models: BTreeMap<String, ResourceModel>,
    aliases: BTreeMap<String, String>,
    pub errors: Vec<String>,
}

impl Catalog {
    pub fn get(&self, id: &str) -> Option<&ResourceModel> {
        self.models.get(self.aliases.get(id).map_or(id, String::as_str))
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sources {
    #[serde(rename = "sources")]
    pub packs: Vec<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<PathBuf>,
}

fn read_sources(file: &Path) -> Result<Sources, String> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Sources {
            sources: Vec<PathBuf>,
            #[serde(default)]
            target: Option<PathBuf>,
        },
        Files(BTreeMap<String, PathBuf>),
    }
    let data = match fs::read(file) {
        Ok(data) => data,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Sources::default()),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    match serde_json::from_slice(&data).map_err(|e| format!("{}: {e}", file.display()))? {
        Saved::Sources { sources, target } => Ok(Sources { packs: sources, target }),
        Saved::Files(files) => Ok(Sources {
            packs: files.into_values().collect::<BTreeSet<_>>().into_iter().collect(), target: None,
        }),
    }
}

pub(crate) fn sources() -> Result<Sources, String> {
    read_sources(&crate::platform::config_directory()?.join("advanced-dictionaries.json"))
}

fn update(edit: impl FnOnce(&mut Sources)) -> Result<Sources, String> {
    let root = crate::platform::config_directory()?;
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let lock = fs::OpenOptions::new().write(true).create(true).truncate(false)
        .open(root.join("advanced-dictionaries.lock")).map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    let file = root.join("advanced-dictionaries.json");
    let mut config = read_sources(&file)?;
    edit(&mut config);
    let data = serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?;
    crate::storage::atomic_write(&file, &data)?;
    Ok(config)
}

pub(crate) fn edit(remove: Option<&Path>, add: Option<&Path>) -> Result<Sources, String> {
    update(|paths| {
        if let Some(remove) = remove { paths.packs.retain(|p| p != remove); }
        if let Some(add) = add && !paths.packs.iter().any(|p| p == add) { paths.packs.push(add.to_owned()); }
    })
}

pub(crate) fn set_target(path: Option<PathBuf>) -> Result<Sources, String> {
    update(|paths| paths.target = path)
}

pub(crate) fn scan(paths: &Sources) -> Catalog {
    let mut catalog = Catalog::default();
    let targets = if let Some(root) = &paths.target {
        match target::Directory::open(root) {
            Ok(directory) => Some(directory),
            Err(error) => {
                catalog.errors.push(error);
                None
            }
        }
    } else {
        crate::synthesis::install::apps::studio2_dictionaries().find_map(|root| {
            let directory = target::Directory::open(&root).ok()?;
            catalog.detected_target = Some(root);
            Some(directory)
        })
    };
    let mut pending: Vec<_> = paths.packs.iter().cloned().map(|p| (p, true)).collect();
    let mut seen = BTreeSet::new();
    let mut duplicate = BTreeSet::new();
    while let Some((path, explicit)) = pending.pop() {
        let result = (|| -> Result<(), String> {
            let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            if !explicit && meta.is_symlink() {
                return Ok(());
            }
            let key = fs::canonicalize(&path).map_err(|e| e.to_string())?;
            if !seen.insert(key.clone()) {
                return Ok(());
            }
            if key.is_dir() {
                for entry in fs::read_dir(&path).map_err(|e| e.to_string())? {
                    let entry = entry.map_err(|e| e.to_string())?;
                    let ty = entry.file_type().map_err(|e| e.to_string())?;
                    if ty.is_dir()
                        || (ty.is_file()
                            && entry
                                .path()
                                .extension()
                                .is_some_and(|s| s.eq_ignore_ascii_case("rnni")))
                    {
                        pending.push((entry.path(), false));
                    }
                }
                return Ok(());
            }
            let model = ResourceModel::inspect(&path, targets.as_ref())?;
            if duplicate.contains(&model.id) {
                return Err(format!("Duplicate dictionary model: {}", model.id));
            }
            if let Some(prior) = catalog.models.remove(&model.id) {
                duplicate.insert(model.id.clone());
                return Err(format!(
                    "Duplicate dictionary model: {} ({})",
                    model.id,
                    prior.path.display()
                ));
            }
            catalog.models.insert(model.id.clone(), model);
            Ok(())
        })();
        if let Err(error) = result {
            catalog.errors.push(format!("{}: {error}", path.display()));
        }
    }
    let mut conflicts = BTreeSet::new();
    for model in catalog.models.values() {
        for alias in &model.aliases {
            if catalog.models.contains_key(alias) || duplicate.contains(alias)
                || catalog.aliases.insert(alias.clone(), model.id.clone()).is_some()
            {
                conflicts.insert(alias.clone());
            }
        }
    }
    for id in conflicts {
        catalog.aliases.remove(&id);
        catalog.errors.push(format!("Duplicate pronunciation model alias: {id}"));
    }
    catalog.errors.sort();
    catalog
}
