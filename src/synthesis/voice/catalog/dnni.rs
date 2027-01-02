use super::{
    VoiceAvailability, VoiceCatalog, VoiceCatalogEntry, metadata::MetadataIndex, resource,
};
use crate::synthesis::voice::{Result, VoiceFamily, VoiceRevision, format::FormatContext};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) fn scan(
    database: &Path,
    database_id: uuid::Uuid,
    catalog: &mut VoiceCatalog,
    metadata: &MetadataIndex,
) -> Result<()> {
    let revisions = match fs::read_dir(database) {
        Ok(revisions) => revisions,
        Err(error) => {
            catalog
                .warnings
                .push(format!("Could not read voice {database_id}: {error}"));
            return Ok(());
        }
    };
    for revision in revisions {
        let revision = revision?;
        if !revision.file_type()?.is_dir() {
            continue;
        }
        let Ok(version) = revision
            .file_name()
            .to_string_lossy()
            .parse::<VoiceRevision>()
        else {
            continue;
        };
        catalog.entries.extend(self::revision(
            revision.path(),
            database_id,
            version,
            metadata,
        ));
    }
    Ok(())
}

pub(super) fn revision(
    directory: PathBuf,
    database_id: uuid::Uuid,
    version: VoiceRevision,
    metadata: &MetadataIndex,
) -> Option<VoiceCatalogEntry> {
    if crate::synthesis::dnni_kind::instrument_directory(&directory) {
        return None;
    }
    let mut entry = VoiceCatalogEntry {
        configuration: None,
        database_id: database_id.to_string(),
        revision: version,
        model_version: None,
        family: None,
        directory,
        display_name: database_id.to_string(),
        vendor: String::new(),
        localized_names: Default::default(),
        localized_vendors: Default::default(),
        genres: Vec::new(),
        gender: None,
        pitch_range: None,
        languages: Vec::new(),
        icon: None,
        portrait: None,
        availability: VoiceAvailability::Loadable,
    };
    match resource::configuration(&entry.directory, &FormatContext::dnni_v3()) {
        Ok(configuration) => {
            match configuration.metadata {
                Ok(metadata) => {
                    let generation = metadata.model_version;
                    let family = metadata.family;
                    entry.configuration = Some(metadata);
                    entry.model_version = Some(generation);
                    entry.family = Some(family);
                    let missing = configuration.models.missing(generation);
                    if configuration.models.has_conflicting_generation(generation) {
                        entry.availability = VoiceAvailability::IncompatibleModel(format!(
                            "Voice model generation {generation} disagrees with the installed pitch or timbre model"
                        ));
                    } else if configuration.version.parse::<VoiceRevision>().ok() != Some(version) {
                        entry.availability =
                            VoiceAvailability::Unsupported("Voice configuration revision does not match its directory revision".to_owned());
                    } else if missing == ["Duration"] {
                        use crate::synthesis::duration_models;
                        let provider_installed = duration_models::module_path().is_ok();
                        let validation = if duration_models::has_shared_files()
                            || (family == VoiceFamily::Sv2Compatible && provider_installed)
                        {
                            super::super::VoiceInventory::duration_availability(&entry.directory)
                        } else {
                            Err(super::super::VoiceError::new(duration_models::MISSING))
                        };
                        entry.availability = match validation {
                            Ok(availability) => availability,
                            Err(_) if generation == 2 && provider_installed => {
                                VoiceAvailability::IndependentTiming
                            }
                            Err(error) => VoiceAvailability::Unsupported(error.to_string()),
                        };
                    } else if !missing.is_empty() {
                        entry.availability = VoiceAvailability::Unsupported(format!(
                            "Local {} model is missing; the installed files cannot synthesize on this device",
                            missing.join("、")
                        ));
                    }
                }
                Err(error) => entry.availability = error.into(),
            }
            entry.display_name = configuration.name;
            entry.vendor = configuration.vendor;
            entry.languages = configuration.languages;
            entry.icon = configuration.icon;
            entry.portrait = configuration.portrait;
            if let Some(display) = metadata.lookup(&entry.display_name, &entry.vendor) {
                entry.genres.clone_from(&display.genres);
                entry.gender.clone_from(&display.gender);
                entry.pitch_range.clone_from(&display.pitch_range);

                if !display.languages.is_empty() {
                    entry.languages.clone_from(&display.languages);
                }
                if entry.icon.is_none() {
                    entry.icon = display
                        .icon_path
                        .clone()
                        .and_then(|path| super::VoiceArtwork::from_file(path).ok());
                }
            }
        }
        Err(error) => {
            entry.availability = error.into();
        }
    }
    Some(entry)
}
