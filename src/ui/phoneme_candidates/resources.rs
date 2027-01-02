use crate::{
    app::App,
    model::{PhonemeCatalog, PhonemeFormat},
    synthesis::settings::{SynthesisSettings, VoiceSelection},
};
use eframe::egui::{Context, Id};
use std::{path::PathBuf, sync::Arc, time::SystemTime};

type SourceStamp = Vec<(PathBuf, u64, Option<SystemTime>)>;

struct Resources {
    directory: PathBuf,
    format: PhonemeFormat,
    stamp: Result<Arc<SourceStamp>, String>,
    catalog: Result<Arc<PhonemeCatalog>, String>,
}

#[derive(Clone)]
struct FrameResources {
    frame: u64,
    voice: Option<VoiceSelection>,
    settings: Arc<SynthesisSettings>,
    value: Result<Arc<Resources>, String>,
}

fn snapshot(app: &App) -> Result<Arc<Resources>, String> {
    let ctx = app.egui_context();
    let frame = ctx.cumulative_frame_nr();
    let voice = app.voice_selection();
    let settings = &app.synthesis.library.settings;
    let id = Id::new("phoneme-frame-resources");
    if let Some(cached) = ctx.data(|data| data.get_temp::<FrameResources>(id))
        && cached.frame == frame
        && cached.voice == voice
        && *cached.settings == *settings
    {
        return cached.value;
    }

    // Revalidate once per frame so external catalogue edits remain visible,
    // without repeating filesystem probes for every phone and note label.
    let value = (|| {
        let voice = voice
            .as_ref()
            .ok_or(crate::i18n::t("PHONEME_DATA_REQUIRED"))?;
        let entry = app
            .synthesis
            .library
            .entry(voice)
            .ok_or("No voice loaded")?;
        let version = settings.phoneme_source(entry).ok_or("No voice loaded")?;
        let directory = app
            .synthesis
            .dictionaries_for(voice)
            .ok_or(crate::i18n::t("PHONEME_DATA_REQUIRED"))?;
        let format = version.format();
        let stamp = PhonemeCatalog::source_stamp(&directory, format).map(Arc::new);
        let catalog = PhonemeCatalog::cached(&directory, format);
        Ok(Arc::new(Resources {
            directory,
            format,
            stamp,
            catalog,
        }))
    })();
    ctx.data_mut(|data| {
        data.insert_temp(
            id,
            FrameResources {
                frame,
                voice,
                settings: Arc::new(settings.clone()),
                value: value.clone(),
            },
        )
    });
    value
}

pub(super) fn source_stamp(app: &App) -> Result<Arc<SourceStamp>, String> {
    snapshot(app)?.stamp.clone()
}

pub(in crate::ui) fn resources(app: &App) -> Result<(PathBuf, PhonemeFormat), String> {
    let resources = snapshot(app)?;
    Ok((resources.directory.clone(), resources.format))
}

pub(in crate::ui) fn catalog(app: &App, ctx: &Context) -> Result<Arc<PhonemeCatalog>, String> {
    catalog_for(app, ctx, true)
}

pub(super) fn catalog_for(app: &App, ctx: &Context, aliases: bool) -> Result<Arc<PhonemeCatalog>, String> {
    let resources = snapshot(app)?;
    let mut catalog = resources.catalog.clone()?;
    let Some(inventory) = app.voice_inventory() else {
        return Ok(catalog);
    };
    let Some(entry) = app
        .voice_selection()
        .and_then(|key| app.synthesis.library.entry(&key))
    else {
        return Ok(catalog);
    };
    if !aliases || !catalog.uses_system_symbols()
        || app
            .synthesis
            .library
            .settings
            .converter_for(entry)?
            .is_some()
    {
        return Ok(catalog);
    }
    let id = Id::new((
        "native-phone-aliases",
        &inventory.source_identity,
        &resources.directory,
        resources.format,
        resources.stamp.as_ref().map_err(Clone::clone)?,
    ));
    if let Some(cached) = ctx.data(|data| data.get_temp::<Arc<PhonemeCatalog>>(id)) {
        return Ok(cached);
    }
    if let Ok(voice) = inventory.prepare()
        && let Ok(tree) = voice.phoneme_model()
    {
        for language in crate::model::Language::ALL {
            let Ok(tokens) = tree.declared_phones(language.id()) else {
                continue;
            };
            for raw in tokens {
                let Some(shown) = raw.strip_prefix("xsampa:") else {
                    continue;
                };
                let Ok(phone) = tree.resolve_phone(language.id(), raw) else {
                    continue;
                };
                if phone.used_silence_fallback || phone.unified_symbol != shown {
                    continue;
                }
                Arc::make_mut(&mut catalog)
                    .entries
                    .push(crate::model::PhonemeEntry {
                        language: Some(language),
                        symbol: raw.clone(),
                        xsampa: shown.to_owned(),
                        category: phone.source_class.unwrap_or_default().to_owned(),
                        example: String::new(),
                    });
            }
        }
    }
    ctx.data_mut(|data| data.insert_temp(id, catalog.clone()));
    Ok(catalog)
}

pub(in crate::ui) fn xsampa_enabled(app: &App) -> bool {
    !super::standard_voice(app)
        && !app.voice_selection().and_then(|key| app.synthesis.library.entry(&key))
            .is_some_and(|entry| crate::synthesis::settings::PhonemeVersion::entry(entry) == Some(crate::synthesis::settings::PhonemeVersion::R3Ai2Earlier))
        && snapshot(app)
            .ok()
            .and_then(|resources| resources.catalog.clone().ok())
            .is_some_and(|catalog| catalog.uses_system_symbols())
}
