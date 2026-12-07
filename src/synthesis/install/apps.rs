//! Finds installed external vocal and instrument host apps, the voices and instruments in
//! their libraries, and the phoneme data and room models that come with them. RynthVX either
//! reads these from where they are or copies them into its own library.

use super::{copy_dir, folders, is_installed, place, staged};
use std::path::{Path, PathBuf};

const PUBLISHER_FOLDER: &str = "Dreamtonics";
const STUDIO: &str = "Synthesizer V Studio";
const STUDIO_2: &str = "Synthesizer V Studio 2";
const INSTRUMENT_X: &str = "Instrument X";
const LIBRARY_FOLDER: &str = "databases";
const STUDIO_2_PHONEMES: &str = "clf-data2";
const STUDIO_PHONEMES: &str = "clf-data";
const ROOM_PACK: &str = "rooms.drirpack";

/// Installation folder names of the official editions RynthVX reads from.
const OFFICIAL_INSTALLS: &[(&str, Family)] = &[
    ("Synthesizer V Studio 2 Pro", Family::Studio2),
    ("Synthesizer V Studio Pro", Family::Studio1),
    ("Synthesizer V Studio Basic", Family::Studio1),
    ("Synthesizer V Studio Flat", Family::Studio1),
    (INSTRUMENT_X, Family::InstrumentX),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Studio2,
    /// Legacy vocal editions that share one folder layout.
    Studio1,
    InstrumentX,
}

impl Family {
    pub fn has_voices(self) -> bool {
        self != Self::InstrumentX
    }
}

#[derive(Clone, Debug)]
pub struct FoundApp {
    /// The installation folder name.
    pub name: String,
    pub family: Family,
    pub install: PathBuf,
    /// The folder the app installs voices or instruments into, when it exists.
    pub library: Option<PathBuf>,
    /// Voice or instrument folders inside `library`.
    pub items: Vec<PathBuf>,
    /// The app's `clf-data2` or `clf-data` folder.
    pub phoneme_data: Option<PathBuf>,
    pub room_pack: Option<PathBuf>,
    /// Bytes that copying this app's files into the library would write.
    pub bytes: u64,
}

/// Every official edition installed under Program Files or the user's Programs folder.
#[cfg(windows)]
pub fn detect() -> Vec<FoundApp> {
    let Some(roaming) = crate::platform::roaming_directory() else {
        return Vec::new();
    };
    let publisher = roaming.join(PUBLISHER_FOLDER);
    let documents = crate::platform::documents_directory().map(|folder| folder.join(PUBLISHER_FOLDER));
    program_folders()
        .into_iter()
        .filter_map(|install| {
            let family = family(&install)?;
            let name = install.file_name()?.to_string_lossy().into_owned();
            let library = library_folder(family, &install, &publisher, documents.as_deref());
            Some(found_app(name, family, install, library))
        })
        .collect()
}

#[cfg(not(windows))]
pub fn detect() -> Vec<FoundApp> {
    Vec::new()
}

#[cfg(windows)]
fn program_folders() -> Vec<PathBuf> {
    let parents = [
        std::env::var_os("ProgramFiles").map(PathBuf::from),
        std::env::var_os("LOCALAPPDATA").map(|root| PathBuf::from(root).join("Programs")),
    ];
    let mut folders: Vec<PathBuf> = parents
        .into_iter()
        .flatten()
        .filter_map(|parent| std::fs::read_dir(parent).ok())
        .flat_map(|entries| entries.filter_map(|entry| entry.ok().map(|entry| entry.path())))
        .filter(|path| path.is_dir())
        .collect();
    folders.sort();
    folders
}

fn family(install: &Path) -> Option<Family> {
    let name = install.file_name()?.to_str()?;
    let (_, family) = OFFICIAL_INSTALLS.iter().find(|(official, _)| *official == name)?;
    let complete = match family {
        Family::Studio2 => install.join(STUDIO_2_PHONEMES).is_dir(),
        Family::Studio1 => install.join(STUDIO_PHONEMES).is_dir(),
        Family::InstrumentX => true,
    };
    complete.then_some(*family)
}

/// Second-generation editions store voices in `%APPDATA%` under the publisher folder,
/// while first-generation editions keep them in the install's `data` folder or user Documents.
fn library_folder(family: Family, install: &Path, publisher: &Path, documents: Option<&Path>) -> Option<PathBuf> {
    let candidates = match family {
        Family::Studio2 => vec![publisher.join(STUDIO_2).join(LIBRARY_FOLDER)],
        Family::Studio1 => {
            let mut candidates =
                vec![install.join("data").join(PUBLISHER_FOLDER).join(STUDIO).join(LIBRARY_FOLDER)];
            candidates.extend(documents.map(|folder| folder.join(STUDIO).join(LIBRARY_FOLDER)));
            candidates
        }
        Family::InstrumentX => vec![publisher.join(INSTRUMENT_X).join(LIBRARY_FOLDER)],
    };
    candidates.into_iter().find(|folder| folder.is_dir())
}

fn found_app(name: String, family: Family, install: PathBuf, library: Option<PathBuf>) -> FoundApp {
    let items = library.as_deref().map(|folder| library_items(family, folder)).unwrap_or_default();
    let phoneme_data = match family {
        Family::Studio2 => Some(install.join(STUDIO_2_PHONEMES)),
        Family::Studio1 => Some(install.join(STUDIO_PHONEMES)),
        Family::InstrumentX => None,
    };
    let room_pack = (family == Family::InstrumentX)
        .then(|| install.join(ROOM_PACK))
        .filter(|path| path.is_file());
    let bytes = items
        .iter()
        .chain(phoneme_data.iter())
        .chain(room_pack.iter())
        .map(|path| size(path))
        .sum();
    FoundApp { name, family, install, library, items, phoneme_data, room_pack, bytes }
}

/// Modern vocal and instrument editions store each entry as `<id>/<revision>`.
/// Legacy vocal editions store each voice as a folder holding its `.nofs` file.
fn library_items(family: Family, library: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(library) else {
        return Vec::new();
    };
    let mut items: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir() && is_library_item(family, path))
        .collect();
    items.sort();
    items
}

fn is_library_item(family: Family, folder: &Path) -> bool {
    match family {
        Family::Studio2 | Family::InstrumentX => folder
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| uuid::Uuid::parse_str(name).is_ok()),
        Family::Studio1 => folder.join("voice.nofs").is_file() || folder.join("info.nofs").is_file(),
    }
}

fn size(path: &Path) -> u64 {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if !metadata.is_dir() {
        return metadata.len();
    }
    std::fs::read_dir(path)
        .map(|entries| entries.filter_map(Result::ok).map(|entry| size(&entry.path())).sum())
        .unwrap_or(0)
}

#[derive(Default)]
pub struct Copied {
    pub voices: bool,
    pub instruments: bool,
    /// The library folder holding copied phoneme data, to add as a phoneme data source.
    pub phoneme_folder: Option<PathBuf>,
    pub room_pack: Option<PathBuf>,
    pub errors: Vec<String>,
}

/// Copies the voices, instruments, phoneme data and room models of `apps` into the library.
/// Anything already in the library is left as it is.
pub fn copy(apps: &[FoundApp]) -> Copied {
    let mut copied = Copied::default();
    // Collect official bank-local duration files before installing banks that
    // may need one of those models as their shared fallback.
    for app in apps.iter().filter(|app| app.family == Family::Studio2) {
        if let Some(library) = &app.library
            && let Err(error) = crate::synthesis::duration_models::import_from(library)
        { copied.errors.push(error); }
    }
    for app in apps {
        if app.family == Family::Studio2
            && let Err(error) = crate::synthesis::phone_conversion::PhoneConversion::discover(&app.install, None)
        {
            copied.errors.push(error.to_string());
        }
        copy_items(app, &mut copied);
        if let Some(source) = &app.phoneme_data {
            match copy_phoneme_data(source) {
                Ok(folder) => copied.phoneme_folder = Some(folder),
                Err(error) => copied.errors.push(error),
            }
        }
        if let Some(source) = &app.room_pack {
            match copy_room_pack(source) {
                Ok(path) => copied.room_pack = Some(path),
                Err(error) => copied.errors.push(error),
            }
        }
    }
    copied
}

fn copy_items(app: &FoundApp, copied: &mut Copied) {
    for item in app.items.iter().filter(|item| !is_installed(item)) {
        match super::install(item) {
            Ok(installed) if installed.kind.is_voice() => copied.voices = true,
            Ok(_) => copied.instruments = true,
            Err(error) => copied.errors.push(error),
        }
    }
}

fn copy_phoneme_data(source: &Path) -> Result<PathBuf, String> {
    let root = folders::phonemes_root()?;
    let name = source.file_name().ok_or("The phoneme data folder has no name.")?;
    let target = root.join(name);
    if !target.exists() {
        let label = name.to_string_lossy().into_owned();
        staged(|staging| {
            let assembled = staging.join(name);
            copy_dir(source, &assembled)?;
            place(&assembled, &target, &label)
        })?;
    }
    Ok(root)
}

fn copy_room_pack(source: &Path) -> Result<PathBuf, String> {
    let target = folders::root()?.join(ROOM_PACK);
    if !target.exists() {
        staged(|staging| {
            let assembled = staging.join(ROOM_PACK);
            std::fs::copy(source, &assembled)
                .map_err(|error| format!("Cannot copy {}: {error}", source.display()))?;
            place(&assembled, &target, ROOM_PACK)
        })?;
    }
    Ok(target)
}
