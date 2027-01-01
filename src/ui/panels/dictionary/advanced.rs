use crate::{
    app::App,
    i18n::{message, t},
    synthesis::advanced_dictionary,
};
use eframe::egui::{Color32, Context, Ui};
use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, TryRecvError},
};

type Job<T> = Arc<Mutex<Receiver<Result<T, String>>>>;
#[path = "preview.rs"]
mod preview;

fn start<T: Send + 'static>(
    ctx: &Context,
    read: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<Job<T>, String> {
    let repaint = ctx.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("dictionary-model".into())
        .spawn(move || {
            let _ = tx.send(read());
            repaint.request_repaint();
        })
        .map_err(|err| err.to_string())?;
    Ok(Arc::new(Mutex::new(rx)))
}

fn poll<T>(job: &Job<T>) -> Option<Result<T, String>> {
    match job.lock().unwrap_or_else(|e| e.into_inner()).try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(t("Could not apply the dictionary model.").into())),
    }
}

#[derive(Clone, Default)]
struct State {
    error: Option<String>,
    preview: preview::State,
}

pub(in crate::ui::panels) fn show(app: &mut App, ui: &mut Ui, model: &str, editable: bool) {
    let scope = (app.editor.instance, app.editor.track, app.editor.reference, model);
    ui.push_id(scope, |ui| show_controls(app, ui, model, editable));
}

fn show_controls(app: &mut App, ui: &mut Ui, model: &str, editable: bool) {
    let state_key = ui.make_persistent_id("pronunciation");
    let mut state = ui.data_mut(|d| d.get_temp::<State>(state_key).unwrap_or_default());
    if let Some((note, word, reading, singing)) = state.preview.show(app, ui, model, editable) {
        app.commit_lyric();
        state.error = app.editor.set_advanced_note_pronunciation(note, model, &word, reading, singing).err();
    }
    if let Some(reason) = &state.error {
        ui.colored_label(Color32::LIGHT_RED, message(reason));
    }
    ui.data_mut(|d| d.insert_temp(state_key, state));
}

pub(in crate::ui::panels) fn singing_default(
    app: &App,
    track: &crate::model::Track,
    reference: &crate::model::GroupRef,
    model: &str,
) -> bool {
    app.preferences.auto_pronunciation_adjustments
        || dictionary(app, track, reference, model).is_some_and(|d| d.apply_suggested_singing)
}

fn dictionary<'a>(
    app: &'a App,
    track: &crate::model::Track,
    reference: &crate::model::GroupRef,
    model: &str,
) -> Option<&'a crate::model::PronunciationDictionary> {
    let library = &app.synthesis.library;
    let dictionary = app.editor.project.dictionary_for(track, reference)?;
    let group = crate::model::reference_advanced_language(track, reference)?;
    (library.dictionary_model(model)?.matches_dictionary(dictionary)
        && library.dictionary_model(group)?.matches_dictionary(dictionary))
    .then_some(dictionary)
}
