use crate::{
    app::App,
    model::{GroupRef, Language, Note, PhonemeFormat},
    synthesis::score::LyricFrontend,
    ui::phoneme_candidates,
};
use eframe::egui::{Context, Id, cache::FramePublisher};
use std::{
    path::Path,
    sync::{Arc, OnceLock, Weak, mpsc},
};

struct Request {
    word: String,
    language: Language,
    european: bool,
    result: Weak<OnceLock<String>>,
    context: Context,
}

pub(super) struct Labels {
    source: Id,
    requests: mpsc::Sender<Request>,
}

impl Labels {
    pub(super) fn for_group(app: &App, ctx: &Context, reference: &GroupRef) -> Option<Self> {
        let (path, format) = phoneme_candidates::unassigned_resources(app, reference)?;
        let library = &app.synthesis.library;
        let source = Id::new((
            "lyric-dictionary",
            path,
            format,
            library.dictionary_revision,
            library.catalog_revision,
        ));
        let requests = ctx.memory_mut(|m| {
            let workers = m.caches.cache::<FramePublisher<Id, Option<mpsc::Sender<Request>>>>();
            let requests = workers.get(&source).cloned().unwrap_or_else(|| worker(path, format));
            workers.set(source, requests.clone());
            requests
        })?;
        Some(Self { source, requests })
    }

    pub(super) fn text(
        &self,
        app: &App,
        ctx: &Context,
        reference: &GroupRef,
        note: &Note,
    ) -> Option<String> {
        let language = phoneme_candidates::language_for(app, reference, note)?;
        let track = app.editor.current_track();
        let project = &app.editor.project;
        if project.note_advanced_language(track, reference, note).is_some() {
            return None;
        }
        let raw = note.lyrics.trim();
        let dictionary = project
            .dictionary_for(track, reference)
            .filter(|d| d.language == language && d.target_model().is_none());
        if let Some(phones) = dictionary.and_then(|d| d.entries.get(raw)) {
            return Some(phones.clone());
        }
        if raw.is_empty() || !raw.chars().next()?.is_alphabetic() {
            return None;
        }
        let word = dictionary.and_then(|d| d.readings.get(raw)).map_or(raw, String::as_str);
        let european = reference
            .extra
            .get("voice")
            .and_then(|v| v.get("europeanPronunciation"))
            .and_then(serde_json::Value::as_str)
            == Some("true");
        let key = self.source.with((language, word, european));
        let (result, new) = ctx.memory_mut(|m| {
            let words = m.caches.cache::<FramePublisher<Id, Arc<OnceLock<String>>>>();
            let prev = words.get(&key);
            let new = prev.is_none();
            let result = prev.cloned().unwrap_or_default();
            words.set(key, result.clone());
            (result, new)
        });
        if new {
            let _ = self.requests.send(Request {
                word: word.to_owned(),
                language,
                european,
                result: Arc::downgrade(&result),
                context: ctx.clone(),
            });
        }
        let phones = result.get()?;
        if note.attributes.get("phoneset").and_then(serde_json::Value::as_str) == Some("xsampa") {
            let (path, format) = phoneme_candidates::unassigned_resources(app, reference)?;
            let table = phoneme_candidates::resource_table(app, ctx, path, format).ok()?;
            if table.uses_system_symbols() {
                return table.convert(language, phones, true).ok();
            }
        }
        Some(phones.clone())
    }
}

fn worker(path: &Path, format: PhonemeFormat) -> Option<mpsc::Sender<Request>> {
    let (send, receive) = mpsc::channel::<Request>();
    let path = path.to_owned();
    std::thread::Builder::new()
        .name("phoneme-labels".to_owned())
        .spawn(move || {
            let frontend = OnceLock::new();
            for request in receive {
                let Some(result) = request.result.upgrade() else {
                    continue;
                };
                let lexicon = frontend.get_or_init(|| {
                    let languages = Language::ALL.map(|language| language.id().to_owned());
                    LyricFrontend::with_format(&path, request.language.id(), &languages, format).ok()
                });
                let value = lexicon
                    .as_ref()
                    .and_then(|f| {
                        f.lexical_group(request.language, &[&request.word], request.european).ok()
                    })
                    .and_then(|words| match words.first()?.as_slice() {
                        [syllable] => Some(syllable.join(" ")),
                        _ => None,
                    })
                    .unwrap_or_default();
                let _ = result.set(value);
                request.context.request_repaint();
            }
        })
        .ok()?;
    Some(send)
}
