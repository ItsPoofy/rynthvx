use super::{
    Result,
    archive::{ModelError, ModelResult},
    fail, id,
    metadata::{self, Value},
    render::PROGRAMS,
};
use crate::{
    model::InstrumentSelection,
    synthesis::{
        instruments::{Catalog, Entry, InstrumentSettings, UnavailableRevision},
        voice::VoiceRevision,
    },
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

fn identity(p: &Path) -> Result<String> {
    let s = std::fs::metadata(p).map_err(|e| e.to_string())?;
    Ok(format!(
        "{}:{}:{}",
        p.display(),
        s.len(),
        s.modified()
            .ok()
            .and_then(|v| v.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos())
    ))
}
enum Role { Unknown, Main, Auxiliary }

pub fn scan(settings: &InstrumentSettings, cancel: Arc<AtomicBool>) -> Result<Catalog> {
    let mut out = Catalog::default();
    let mut visited = HashSet::new();
    for mut root in settings.scan_roots() {
        if root.join("databases").is_dir() {
            root = root.join("databases");
        }
        if !root.is_dir() {
            out.warnings
                .push(format!("{}: directory not found", root.display()));
            continue;
        }
        let is_bank = |path: &Path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| uuid::Uuid::parse_str(name).is_ok())
        };
        let selected_revision = root.parent().is_some_and(is_bank);
        let selected_bank = is_bank(&root);
        let source_root = if selected_revision {
            root.parent().and_then(Path::parent).unwrap_or(&root)
        } else if selected_bank {
            root.parent().unwrap_or(&root)
        } else {
            &root
        };
        let display = crate::synthesis::voice::MetadataIndex::load(source_root);
        let first_entry=out.entries.len();
        let banks = if selected_revision {
            vec![root.parent().unwrap().to_owned()]
        } else if selected_bank {
            vec![root.clone()]
        } else {
            directories(&root)?
        };
        for bank in banks {
            if bank
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .ends_with(".disabled")
            {
                continue;
            }
            let revisions = if selected_revision {
                vec![root.clone()]
            } else {
                directories(&bank)?
            };
            for rev in revisions {
                let canonical = rev.canonicalize().unwrap_or_else(|_| rev.clone());
                if !visited.insert(canonical) {
                    continue;
                }
                let revision_name = rev.file_name().unwrap_or_default().to_string_lossy();
                let revision = match revision_name.parse::<VoiceRevision>() {
                    Ok(revision) => revision,
                    Err(error) => {
                        out.warnings.push(format!("{}: {error}", rev.display()));
                        continue;
                    }
                };
                let selection = InstrumentSelection {
                    database_id: bank
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    revision,
                };
                let mut mains = Vec::new();
                let mut aux = Vec::new();
                let mut errors = Vec::new();
                let mut main_error = None;
                let mut aux_error = None;
                let mut archive_error = None;
                let mut display_name = None;
                let mut models = std::fs::read_dir(&rev)
                    .map_err(|e| e.to_string())?
                    .filter_map(|e| e.ok().map(|v| v.path()))
                    .filter(|p| {
                        p.extension()
                            .is_some_and(|s| s.eq_ignore_ascii_case("dnni"))
                    })
                    .collect::<Vec<_>>();
                models.sort();
                for path in models {
                    if matches!(crate::synthesis::dnni_kind::read(&path),
                        Ok(crate::synthesis::dnni_kind::DnniKind::Voice)) {
                        continue;
                    }
                    if cancel.load(Ordering::Relaxed) {
                        return fail("Instrument scan cancelled");
                    }
                    let mut role = Role::Unknown;
                    let result = (|| -> ModelResult<()> {
                        let a = super::archive_cache::open(&path, settings.accept_any_v4_signature)?;
                        if a.contains(&id(PROGRAMS[7])) || a.contains(&id(PROGRAMS[4])) {
                            let (root, nonce) = metadata::description(&a)?;
                            let name = metadata::name(&root, nonce)?;
                            display_name = Some(name.clone());
                            role = Role::Main;
                            for (stage, program) in PROGRAMS.iter().enumerate().skip(2) {
                                if !a.contains(&id(program)) {
                                    return Err(ModelError::Incompatible(format!("Missing instrument model programme {stage}")));
                                }
                            }
                            let extra = metadata::extra(&a)?;
                            let gain_db = match extra.get("gain_db") {
                                Some(Value::Float(v)) => *v as f32,
                                Some(Value::Int(v)) => *v as f32,
                                None => 0.,
                                _ => return Err(ModelError::Other("Invalid instrument model gain".into())),
                            };
                            if !gain_db.is_finite() || (gain_db > -100. && !10f32.powf(gain_db * 0.05).is_finite()) {
                                return Err(ModelError::Other("Invalid instrument model gain".into()));
                            }
                            let pitch_range =
                                if let Some(Value::Array(v)) = extra.get("pitch_range") {
                                    if v.len() == 2 {
                                        if let (Value::Int(a), Value::Int(b)) = (&v[0], &v[1]) {
                                            Some([*a as i32, *b as i32])
                                        } else {
                                            None
                                        }
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                };
                            let room = if let Some(Value::String(s)) = extra.get("room") {
                                Some(s.clone())
                            } else {
                                None
                            };
                            let vendor = super::manifest::vendor(&rev, &name, &selection.revision.to_string())
                                .unwrap_or_default();
                            let info = if vendor.is_empty() {
                                display.lookup_unique_name(&name)
                            } else {
                                display.lookup(&name, &vendor)
                            };
                            let artwork=info
                                .and_then(|m| m.icon_path.as_ref())
                                .filter(|p| {
                                    std::fs::metadata(p).is_ok_and(|m| m.len() <= 8 * 1024 * 1024)
                                })
                                .and_then(|path| std::path::absolute(path).ok())
                                .and_then(|path| crate::synthesis::voice::VoiceArtwork::from_file(path).ok());
                            mains.push(Entry {
                                selection: selection.clone(),
                                name,
                                vendor,
                                category: info.and_then(|m|m.instrument_category.clone()),
                                recommended_range: info.and_then(|m|m.pitch_range.clone()),
                                localized_names: Default::default(),
                                localized_vendors: Default::default(),
                                main: path.clone(),
                                auxiliary: None,
                                pitch_range,
                                gain_db,
                                microphones: metadata::microphone_order(&root)?
                                    .into_iter().map(|(name,_)|name).collect(),
                                close_microphones: metadata::placements(&extra)?,
                                identity: identity(&path)?,
                                room,
                                artwork,
                                explicit_vibrato: super::protocol::Protocol::from_main(&a)?.explicit_vibrato(),
                                articulations: super::vocabulary::read(&root, nonce)?,
                            });
                        } else {
                            match (a.contains(&id(PROGRAMS[0])), a.contains(&id(PROGRAMS[1]))) {
                                (true, true) => aux.push(path.clone()),
                                (false, false) => {}
                                _ => {
                                    role = Role::Auxiliary;
                                    return Err(ModelError::Incompatible("Incomplete instrument auxiliary model programmes".into()));
                                }
                            }
                        }
                        Ok(())
                    })();
                    if let Err(e) = result {
                        if matches!(e, ModelError::Incompatible(_)) {
                            let model_error = match role {
                                Role::Main => &mut main_error,
                                Role::Auxiliary => &mut aux_error,
                                Role::Unknown => &mut archive_error,
                            };
                            model_error.get_or_insert(errors.len());
                        }
                        let e = String::from(e);
                        out.warnings.push(format!("{}: {e}", path.display()));
                        errors.push(format!(
                            "{}: {e}",
                            path.file_name().unwrap_or_default().to_string_lossy()
                        ));
                    }
                }
                let failed = out.unavailable.len();
                let model_error = if mains.is_empty() { main_error.or(archive_error) } else { aux_error };
                finish_revision(
                    &mut out, selection, mains, aux, errors,
                    settings.local_performance.then(super::super::controller::installed),
                )?;
                if let Some(failure) = out.unavailable.get_mut(failed) {
                    failure.directory = rev;
                    failure.display_name = display_name;
                    failure.model_error = model_error;
                }
            }
        }
        let entries=&mut out.entries[first_entry..];
        let translations=crate::synthesis::voice::installed_names(source_root,
            entries.iter().flat_map(|e|[e.name.as_str(),e.vendor.as_str()]),&mut out.warnings);
        for entry in entries {
            for (locale,names) in &translations {
                if let Some(label)=names.get(&entry.name){
                    entry.localized_names.insert(locale.clone(),label.clone());
                }
                if let Some(label)=names.get(&entry.vendor){
                    entry.localized_vendors.insert(locale.clone(),label.clone());
                }
            }
        }
    }
    out.unavailable.retain_mut(|failure| {
        if failure.display_name.is_none() {
            failure.display_name=out.entries.iter()
                .find(|entry|entry.selection.database_id==failure.selection.database_id)
                .map(|entry|entry.name.clone());
        }
        let mut alternatives = out.entries.iter().filter(|entry| entry.selection == failure.selection);
        if alternatives.clone().any(|entry| settings.can_render(entry)) { return false; }
        if alternatives.next().is_some() { failure.model_error = None; }
        true
    });
    use_latest_artwork(&mut out);
    out.entries.sort_by(|a, b| {
        a.name.to_lowercase().cmp(&b.name.to_lowercase())
            .then(a.selection.database_id.cmp(&b.selection.database_id))
            .then(b.selection.revision.cmp(&a.selection.revision))
    });
    Ok(out)
}


/// Preserve discoverable main models while explaining why the selected performance
/// path cannot render them. An installed local controller does not need an auxiliary.
fn finish_revision(
    catalog: &mut Catalog,
    selection: InstrumentSelection,
    mains: Vec<Entry>,
    auxiliary: Vec<std::path::PathBuf>,
    mut errors: Vec<String>,
    local_performance: Option<bool>,
) -> Result<()> {
    let can_render = local_performance.unwrap_or(auxiliary.len() == 1);
    if !mains.is_empty() && !can_render {
        let problem = if local_performance == Some(false) {
            "The local instrument performance controller is not installed. Install the instrument performance component, or disable local performance to use the instrument's auxiliary model."
        } else if auxiliary.is_empty() {
            "Instrument auxiliary model is missing. Add the complete instrument revision folder, including its auxiliary DNNI model."
        } else {
            "Multiple instrument auxiliary models were found. Use a complete revision folder containing exactly one matching auxiliary DNNI model."
        };
        catalog.warnings.push(format!(
            "{} revision {}: {problem}", selection.database_id, selection.revision,
        ));
        errors.push(problem.to_owned());
    }
    if !errors.is_empty() && (mains.is_empty() || !can_render) {
        catalog.unavailable.push(UnavailableRevision { selection, errors, directory: Default::default(), display_name: None, model_error: None });
    }
    for mut entry in mains {
        if auxiliary.len() == 1 {
            entry.auxiliary = Some(auxiliary[0].clone());
            entry.identity.push_str(&identity(&auxiliary[0])?);
        }
        catalog.entries.push(entry);
    }
    Ok(())
}

fn use_latest_artwork(catalog: &mut Catalog) {
    let mut latest = HashMap::new();
    let revisions = catalog
        .entries
        .iter()
        .filter_map(|entry| entry.artwork.as_ref().map(|art| (&entry.selection,art)));
    for (selection, artwork) in revisions {
        let revision = selection.revision;
        let newest = latest.entry(selection.database_id.clone()).or_insert_with(|| {
            (revision, artwork.clone())
        });
        if revision > newest.0 {
            *newest = (revision, artwork.clone());
        }
    }
    for entry in &mut catalog.entries {
        if let Some((_, artwork))=latest.get(&entry.selection.database_id) {
            entry.artwork=Some(artwork.clone());
        }
    }
}
fn directories(p: &Path) -> Result<Vec<std::path::PathBuf>> {
    let mut a = std::fs::read_dir(p)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|v| v.path()))
        .filter(|p| p.is_dir())
        .collect::<Vec<_>>();
    a.sort();
    Ok(a)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::synthesis::voice::VoiceRevision;

    fn entry() -> Entry {
        Entry {
            selection: InstrumentSelection {
                database_id: "test-instrument".into(),
                revision: VoiceRevision::release(100),
            },
            name: "Test instrument".into(), vendor: String::new(),
            category: None,
            recommended_range: None,
            localized_names: Default::default(),
            localized_vendors: Default::default(),
            main: "main.dnni".into(), auxiliary: None, pitch_range: None,
            gain_db: 0.0, microphones: Vec::new(), close_microphones: Default::default(),
            identity: "main-identity".into(), room: None, artwork: None,
            explicit_vibrato: false, articulations: Default::default(),
        }
    }

    #[test]
    fn missing_auxiliary_keeps_instrument_visible_and_explains_unavailability() {
        let main = entry();
        let selection = main.selection.clone();
        let mut catalog = Catalog::default();
        finish_revision(&mut catalog, selection.clone(), vec![main], vec![], vec![], None).unwrap();
        assert_eq!(catalog.entries.len(), 1);
        assert!(!InstrumentSettings::default().can_render(&catalog.entries[0]));
        assert_eq!(catalog.unavailable.len(), 1);
        assert_eq!(catalog.unavailable[0].selection, selection);
        assert!(catalog.unavailable[0].errors[0].contains("auxiliary model is missing"));
        assert!(catalog.warnings[0].contains("revision 100"));
    }

    #[test]
    fn ambiguous_auxiliaries_are_not_selected_arbitrarily() {
        let main = entry();
        let mut catalog = Catalog::default();
        finish_revision(&mut catalog, main.selection.clone(), vec![main],
            vec!["first.dnni".into(), "second.dnni".into()], vec![], None).unwrap();
        assert!(catalog.entries[0].auxiliary.is_none());
        assert_eq!(catalog.unavailable.len(), 1);
        assert!(catalog.unavailable[0].errors[0].contains("Multiple instrument auxiliary models"));
    }

    #[test]
    fn installed_local_performance_does_not_require_auxiliary() {
        for auxiliary in [vec![], vec!["first.dnni".into(), "second.dnni".into()]] {
            let main = entry();
            let mut catalog = Catalog::default();
            finish_revision(&mut catalog, main.selection.clone(), vec![main], auxiliary, vec![], Some(true)).unwrap();
            assert_eq!(catalog.entries.len(), 1);
            assert!(catalog.unavailable.is_empty());
            assert!(catalog.warnings.is_empty());
        }
    }

    #[test]
    fn enabled_local_performance_reports_missing_controller() {
        let main = entry();
        let mut catalog = Catalog::default();
        // No file access is needed: a missing controller is reported before any
        // auxiliary association, tested below with no auxiliary models present.
        finish_revision(&mut catalog, main.selection.clone(), vec![main], vec![], vec![], Some(false)).unwrap();
        assert_eq!(catalog.unavailable.len(), 1);
        assert!(catalog.unavailable[0].errors[0].contains("controller is not installed"));
        assert!(catalog.warnings[0].contains("disable local performance"));
    }

    #[test]
    fn unrelated_empty_folder_does_not_become_an_unavailable_instrument() {
        let mut catalog = Catalog::default();
        finish_revision(&mut catalog, entry().selection, vec![], vec![], vec![], None).unwrap();
        assert!(catalog.entries.is_empty());
        assert!(catalog.unavailable.is_empty());
        assert!(catalog.warnings.is_empty());
    }
}
