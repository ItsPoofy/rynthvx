mod instrumental;
mod clipboard;
mod recovery;
mod extract_notes;
mod export;
mod recording;
mod legacy_project;
mod midi;
mod project_import;
mod project_drop;
mod project_save;
mod transport_preferences;
mod voice;
mod workspace;
pub use midi::{MidiImport, MidiImportMode, MidiImportPhase};

fn blank_project(instrument: bool)->Project {
    let mut project=Project::default();
    let track = &mut project.tracks[0];
    track.name = format!("{} 1", crate::i18n::t(if instrument { "乐器音轨" } else { "未命名音轨" }));
    if instrument {
        track.instrument = Some(Default::default());
        track.disp_color = TrackColor::from_rgb(72, 156, 229);
    }
    project.render_config.insert("filename".into(),crate::i18n::t("未命名").into());
    project
}

use crate::{
    editor::Editor,
    model::*,
    storage, synthesis,
    ui::{self, state::ViewState},
};
use eframe::egui::*;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub enum FileAction {
    New,
    Open,
    Close,
    OpenPath(PathBuf),
}
pub struct App {
    pub editor: Editor,
    pub recording: recording::Recording,
    legacy_project: Option<legacy_project::Pending>,
    pub synthesis: synthesis::runtime::Runtime,
    pub view: ViewState,
    pub preferences: ui::settings::Preferences,
    pub preset_library: ui::voice_library::PresetLibrary,
    pub control_presets:ui::presets::State,
    pub scripts:ui::scripts::State,
    pub path: Option<PathBuf>,
    pub error: Option<String>,
    pub settings: bool,
    pub resources: ui::resource_manager::Manager,
    pub instrument_mixer:bool,
    pub resource_picker_requested: bool,
    pub unison_split: Option<ui::unison_split::Dialog>,
    pub smart_quantize: Option<ui::smart_quantize::Dialog>,
    pub note_tool: Option<ui::note_tools::Dialog>,
    pub trace_pitch: Option<ui::trace_pitch::Dialog>,
    pub ornament: Option<ui::ornament::Dialog>,
    recovery: recovery::Recovery,
    pub extract_notes: Option<extract_notes::Extraction>,
    pub tempo_analysis:Option<ui::instrumental::tempo::Job>,
    pub instrument_rewrite:Option<ui::instruments::rewrite::Job>,
    pub rocoflex: ui::rocoflex::Integration,
    pub voice_finetuning: ui::voice_finetuning::VoiceFinetuningState,
    pub about: bool,
    pub piano_tool: ui::piano::Tool,
    pub piano_anchor: ui::piano::AnchorSelection,
    pub parameter_lane: ui::lanes::ParameterSelection,
    pub phoneme_focus: Option<(EntityId, Option<EntityId>)>,
    pub show_pitch: bool,
    pub show_waveform: bool,
    pub show_retakes: bool,
    pub show_time_tracks: bool,
    pub piano_collapsed: bool,
    pub piano_audition: ui::piano::KeyboardAudition,
    pub view_pan: ui::view_pan::ViewPan,
    pub gesture: Option<ui::piano::Gesture>,
    pub group_gesture: Option<ui::group_edit::GroupGesture>,
    pub audio_drag: Option<ui::instrumental::AudioDrag>,
    pub audio_import: Option<instrumental::AudioImport>,
    pub midi_import: Option<MidiImport>,
    project_import: Option<project_import::Import>,
    project_import_choice: Option<PathBuf>,
    pub rename: Option<ui::rename::Rename>,
    pub time_edit: Option<ui::time_edit::TimeEdit>,
    pub bpm_edit: Option<ui::tempo_input::BpmEdit>,
    pub lyric: Option<ui::piano::LyricEdit>,
    pub fill_lyrics: Option<ui::fill_lyrics::FillLyrics>,
    pub paste: Option<ui::settings::PendingPaste>,
    pub pending: Option<FileAction>,
    pub allow_close: bool,
    pub status: String,
    context: Context,
    bridge: crate::agent_bridge::Bridge,
    settings_path: Option<PathBuf>,
    layouts: workspace::Layouts,
    last_preferences: String,
    last_persist: Instant,
    window_title: String,
}
impl App {
    pub fn text_dialog(&self) -> bool {
        self.fill_lyrics.is_some() || self.paste.is_some()
    }

    pub(crate) fn dialog_open(&self) -> bool {
        self.pending.is_some()
            || self.project_conversion_open()
            || self.project_import_choice.is_some()
            || self.midi_import.is_some()
            || self.synthesis.context_import.dialog.is_some()
            || self.recording.has_dialog()
            || self.scripts.has_dialog()
            || self.settings
            || self.resources.is_open()
            || self.error.is_some()
            || self.about
            || self.instrument_mixer
            || self.preset_library.is_naming()
            || self.control_presets.is_naming()
            || self.text_dialog()
            || self.rename.is_some()
            || self.bpm_edit.is_some()
            || self.time_edit.is_some()
            || self.unison_split.is_some()
            || self.smart_quantize.is_some()
            || self.note_tool.is_some()
            || self.ornament.is_some()
            || self.extract_notes.is_some()
            || self.trace_pitch.is_some()
    }

    fn poll_agent_bridge(&mut self, ctx: &Context) {
        if let Err(e) = self.bridge.configure(self.preferences.agent_bridge, ctx) {
            self.error = Some(e);
        }
        if let Some(call) = self.bridge.next() {
            let busy = self.dialog_open()
                || self.recording.active()
                || self.editor.is_editing()
                || self.gesture.is_some()
                || self.group_gesture.is_some()
                || self.lyric.is_some()
                || self.project_import.is_some()
                || self.audio_drag.is_some()
                || self.audio_import.is_some()
                || self.rocoflex.owns_keyboard(ctx)
                || Popup::is_any_open(ctx);
            call.answer(&mut self.editor, &self.synthesis, busy);
        }
    }
    pub fn new(cc: &eframe::CreationContext<'_>, path: Option<PathBuf>,
        preferences: Result<ui::settings::Preferences,String>) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        ui::theme::install(&cc.egui_ctx);
        let mut error = None;
        let settings_path = match rynthv::platform::config_directory() {
            Ok(directory) => Some(directory.join("workspace.json")),
            Err(message) => {
                error = Some(message);
                None
            }
        };
        let preferences = match preferences {
            Ok(preferences) => preferences,
            Err(message) => {
                error = Some(message);
                ui::settings::Preferences::default()
            }
        };
        cc.egui_ctx.options_mut(|options| {
            options.zoom_factor = preferences.zoom;
            options.zoom_with_keyboard = false;
            #[cfg(not(target_os = "macos"))]
            options.quit_shortcuts.clear();
        });
        preferences.apply(&cc.egui_ctx);
        let synthesis = synthesis::runtime::Runtime::new(cc.egui_ctx.clone());
        ui::theme::fonts(&cc.egui_ctx);
        let last_preferences =
            serde_json::to_string_pretty(&preferences).expect("valid interface preferences");
        let mut app = Self {
            recording: Default::default(),
            legacy_project: None,
            editor: Editor::new(blank_project(preferences.default_instrument_track)),
            synthesis,
            view: ViewState::default(),
            preferences,
            preset_library: Default::default(),
            control_presets:Default::default(),
            scripts:Default::default(),
            path: None,
            error,
            settings: false,
            resources: Default::default(),
            instrument_mixer:false,
            resource_picker_requested:false,
            unison_split: None,
            smart_quantize: None,
            note_tool: None,
            trace_pitch: None,
            ornament:None,
            recovery:Default::default(),
            extract_notes:None,
            tempo_analysis:None,
            instrument_rewrite:None,
            rocoflex: ui::rocoflex::Integration::new(cc.wgpu_render_state.clone()),
            voice_finetuning: Default::default(),
            about: false,
            piano_tool: ui::piano::Tool::NoteSelect,
            piano_anchor: ui::piano::AnchorSelection::default(),
            parameter_lane: Default::default(),
            phoneme_focus: None,
            show_pitch: true,
            show_waveform: true,
            show_retakes: true,
            show_time_tracks: true,
            piano_collapsed: false,
            piano_audition: ui::piano::KeyboardAudition::default(),
            view_pan: ui::view_pan::ViewPan::default(),
            gesture: None,
            group_gesture: None,
            audio_drag: None,
            audio_import: None,
            midi_import: None,
            project_import: None,
            project_import_choice:None,
            rename: None,
            time_edit: None,
            bpm_edit: None,
            lyric: None,
            fill_lyrics: None,
            paste: None,
            pending: None,
            allow_close: false,
            status: String::new(),
            context: cc.egui_ctx.clone(),
            bridge: Default::default(),
            settings_path,
            layouts: Default::default(),
            last_preferences,
            last_persist: Instant::now(),
            window_title: String::new(),
        };
        app.restore_transport_choices();
        if let Err(error) = app.synthesis.set_midi_input(&app.preferences.midi_input) {
            app.status = error;
        }
        app.synthesis.set_metronome(app.preferences.metronome);
        if let Some(path) = path {
            app.open_path(path);
        }
        app
    }
    pub fn open_path(&mut self, path: PathBuf) {
        self.stop_midi_recording(false);
        self.project_import=None;
        if storage::ProjectFormat::from_path(&path).is_none() {
            let ctx = self.context.clone();
            if rynthv::project_import::is_midi(&path) {
                self.begin_midi_path(path, MidiImportMode::NewProject, &ctx);
            } else if rynthv::project_import::supports(&path) {
                self.begin_project_import(path, MidiImportMode::NewProject, &ctx);
            } else {
                self.error = Some("PROJECT_UNSUPPORTED_FORMAT".into());
            }
            return;
        }
        ui::piano::cancel_audition(self);
        self.midi_import = None;
        self.open_native_project(path, MidiImportMode::NewProject);
    }

    fn install_open_project(&mut self, path: PathBuf, project: crate::model::Project) {
        self.preferences.remember_project(&path);
        self.scripts.stop();
        let previous=self.path.as_ref().map(|_| (self.editor.current_track().is_instrument(),self.editor.transport.position));
        self.editor = Editor::new(project);
        self.restore_transport_choices();
        self.synthesis.reset_project();
        self.rocoflex.clear();
        self.path = Some(path);
        self.gesture = None;
        self.piano_anchor = ui::piano::AnchorSelection::default();
        self.parameter_lane = Default::default();
        self.phoneme_focus = None;
        self.group_gesture = None;
        self.audio_drag = None;
        self.audio_import = None;
        self.view_pan = ui::view_pan::ViewPan::default();
        self.rename = None;
        self.time_edit = None;
        self.bpm_edit = None;
        self.lyric = None;
        self.fill_lyrics = None;
        self.paste = None;
        if let Some((instrument,position))=previous
            && self.editor.current_track().is_instrument()==instrument {
            self.view.sync_timeline_bounds(&self.editor);
            self.view.opening_note=None;
            self.editor.transport.position=position.clamp(0,self.editor.project.end().max(0));
        } else {
            self.focus_group_start();
        }
    }

    fn focus_group_start(&mut self) {
        self.view.sync_timeline_bounds(&self.editor);
        let reference = self.editor.active_ref();
        let first = reference.and_then(|r| {
            self.editor.notes().iter().filter_map(|n| {
                r.note_range(n)
                    .map(|(start, _)| (start, n.pitch + r.pitch_offset))
            }).min_by_key(|&(start, _)| start)
        });
        let start = first.map_or_else(
            || reference.map_or(0,|r|r.blick_absolute_begin),
            |(start,_)|start,
        );
        let time=&self.editor.project.time;
        let (bar,_) = time.bar_at(start.max(0));
        let begin = time.bar_position((bar-1).max(0));
        self.view.arrangement.start = beats(begin.min(start)).max(self.view.arrangement.min_start);
        self.view.piano.start = self.view.piano.min_start;
        self.view.opening_note=first.map(|(at,_)|beats(at));
        self.view.center_pitch=Some(first.map_or(60, |(_,pitch)|pitch));
    }
    pub fn request_file(&mut self, action: FileAction, ctx: &Context) {
        self.stop_midi_recording(false);
        ui::piano::cancel_audition(self);
        ui::tempo_input::finish(self);
        self.time_edit = None;
        self.commit_lyric();
        self.fill_lyrics = None;
        self.paste = None;
        self.editor.finish();
        if self.editor.dirty() {
            self.pending = Some(action);
        } else {
            self.perform_file(action, ctx);
        }
    }
    fn perform_file(&mut self, action: FileAction, ctx: &Context) {
        self.scripts.stop();
        self.instrument_rewrite=None;
        self.project_import=None;
        self.midi_import = None;
        self.gesture = None;
        self.piano_anchor = ui::piano::AnchorSelection::default();
                self.parameter_lane = Default::default();
                self.phoneme_focus = None;
        self.group_gesture = None;
        self.audio_drag = None;
        self.audio_import = None;
        self.synthesis.instrumentals.finish_import();
        self.view_pan.cancel(ctx);
        self.rename = None;
        self.time_edit = None;
        self.lyric = None;
        self.fill_lyrics = None;
        self.paste = None;
        self.bpm_edit = None;
        match action {
            FileAction::New => {
                self.editor = Editor::new(blank_project(self.preferences.default_instrument_track));
                self.restore_transport_choices();
                self.focus_group_start();
                self.synthesis.reset_project();
                self.rocoflex.clear();
                self.path = None;
            }
            FileAction::Open => {
                let mut extensions = vec![storage::ProjectFormat::Rvp.extension()];
                extensions.extend_from_slice(rynthv::project_import::EXTENSIONS);
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(crate::i18n::t("歌声工程"), &extensions)
                    .pick_file()
                {
                    self.open_path(path);
                }
            }
            FileAction::OpenPath(path)=>self.open_path(path),
            FileAction::Close => {
                self.allow_close = true;
                self.persist_layout();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
    pub fn edit_lyric(&mut self) {
        if self.editor.current_track().is_instrument(){return;}
        if let Some(note) = self
            .editor
            .notes()
            .iter()
            .find(|n| self.editor.selected.contains(&n.id))
        {
            self.lyric = Some(ui::piano::LyricEdit::new(note.id,note.lyrics.clone(),false,Vec::new()));
        }
    }
    pub fn commit_lyric(&mut self) {
        if let Some(lyric) = self.lyric.take() {
            lyric.commit(&mut self.editor);
        }
    }
    fn persist_layout(&mut self) {
        self.last_persist = Instant::now();
        self.preferences.remember_window(&self.context);
        let Some(settings_path) = self.settings_path.as_ref() else {
            return;
        };
        if let Ok(json) = serde_json::to_string_pretty(&self.preferences)
            && json != self.last_preferences
        {
            let path = settings_path.with_file_name("preferences.json");
            let result = std::fs::create_dir_all(path.parent().unwrap())
                .map_err(|e| e.to_string())
                .and_then(|_| storage::atomic_write(&path, json.as_bytes()));
            match result {
                Ok(()) => self.last_preferences = json,
                Err(error) => self.error = Some(error),
            }
        }
        if let Err(error)=self.save_layouts() {self.error=Some(error);}
    }
    fn dialogs(&mut self, ctx: &Context) {
        self.poll_recovery(ctx);
        self.poll_extraction();
        ui::extract_notes::dialog(self,ctx);
        self.project_import_choice_dialog(ctx);
        if let Some(action) = self.pending.clone() {
            let title=match &action {FileAction::New=>crate::i18n::t("新建..."),FileAction::Open|FileAction::OpenPath(_)=>crate::i18n::t("打开..."),FileAction::Close=>crate::i18n::t("Quit")};
            match ui::prompt::unsaved(ctx,title) {
                Some(ui::prompt::Choice::Save) if self.save_project(false)=>{
                    self.pending=None;self.perform_file(action,ctx);
                }
                Some(ui::prompt::Choice::Discard)=>{self.pending=None;self.perform_file(action,ctx);}
                Some(ui::prompt::Choice::Cancel)=>{self.pending=None;}
                _=>{}
            }
        }
        if let Some(error) = self.error.clone() {
            if ui::prompt::error(ctx,&error){self.error=None;}
        }
        if self.about {
            Modal::new(Id::new("about")).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect,_)=ui.allocate_exact_size(Vec2::splat(32.),Sense::hover());
                    ui::icons::Icon::Brand.paint(ui,rect,ui::theme::TEXT());
                    ui.vertical(|ui| {
                        ui.heading("RynthV");
                        ui.weak(env!("CARGO_PKG_VERSION"));
                    });
                });
                ui.add_space(8.);
                if ui.button(crate::i18n::t("关闭")).clicked() {
                    self.about = false;
                }
            });
        }
        if self.settings {
            ui::settings::show(self, ctx);
        }
        ui::resource_manager::show(self, ctx);
        ui::voice_library::preset_dialog(self, ctx);
        ui::instruments::mixer_dialog(self,ctx);
        ui::presets::dialog(self,ctx);
        ui::recording::dialog(self, ctx);
        self.legacy_project_dialog(ctx);
    }
    fn frame(&mut self, ui: &mut Ui) {
        self.view.sync_timeline_bounds(&self.editor);
        ui::theme::set_palette(ui.ctx(), self.preferences.palette, self.editor.current_track().is_instrument());
        ui::theme::set_accent(ui, if self.editor.current_track().is_instrument() {
            self.preferences.instrument_accent
        } else {
            self.preferences.voice_accent
        });
        let ctx = ui.ctx().clone();
        self.poll_agent_bridge(&ctx);
        ui::instruments::rewrite::poll(self,&ctx);
        if let Some(provider) = self.rocoflex.poll(&self.preferences.rocoflex, &ctx) {
            self.synthesis.set_rocoflex_provider(provider);
        }
        ui::piano::begin_keyboard_frame(self, &ctx);
        self.synthesis.poll();
        ui::resource_manager::check_startup(self, &ctx);
        self.poll_audio_import();
        self.poll_midi_import();
        self.poll_project_import(&ctx);
        let dropped=ctx.input(|i|i.raw.dropped_files.iter().map(|f|f.path().to_path_buf()).collect::<Vec<_>>());
        if !self.rocoflex.owns_drop(&ctx) && let Some(path)=dropped.first() {
            if dropped.len()!=1 {
                self.error=Some(crate::i18n::t("Please drop one file at a time.").into());
            } else if self.legacy_project.is_some() || self.project_import.is_some() || self.project_import_choice.is_some() || self.midi_import.is_some() || self.audio_import.is_some() || self.pending.is_some() {
                self.error=Some(crate::i18n::t("已有工程正在导入。").into());
            } else if storage::ProjectFormat::from_path(path) == Some(storage::ProjectFormat::Rvp) {
                self.request_file(FileAction::OpenPath(path.clone()), &ctx);
            } else if rynthv::project_import::supports(path) {
                self.project_import_choice = Some(path.clone());
            } else if instrumental::supports(path) {
                self.import_audio_path(None, path.clone(), &ctx);
            } else {
                self.error = Some("PROJECT_UNSUPPORTED_FORMAT".into());
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.request_file(FileAction::Close, &ctx);
        }
        let (play_until, clock) = match self.recording.active() {
            true => (i64::MAX, self.synthesis.recording_clock()),
            false => (self.editor.project.end().max(32 * QUARTER), self.synthesis.playback_clock(self.editor.transport.playing)),
        };
        let looped = self.editor.transport.update(&self.editor.project.time, play_until, clock);
        self.poll_midi_recording();
        let transport_position = self.editor.transport.position;
        ui::scripts::poll(self,&ctx);
        if self.editor.transport.playing {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        if !self.dialog_open() && !Popup::is_any_open(&ctx) && ctx.input(|input| input.focused) {
            ui::transport::shortcuts(self, &ctx);
            if !self.dialog_open() && !self.rocoflex.owns_keyboard(&ctx) {
                ui::chrome::shortcuts(self, &ctx);
            }
        }
        let title = format!(
            "RynthV — {}{}",
            self.path
                .as_ref()
                .and_then(|p| p.file_stem())
                .and_then(|p| p.to_str())
                .unwrap_or(crate::i18n::t("未命名")),
            if self.editor.dirty() { " *" } else { "" }
        );
        if self.window_title != title {
            self.window_title.clone_from(&title);
            ctx.send_viewport_cmd(ViewportCommand::Title(title));
        }
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0, ui::theme::BACKGROUND());
        let instrument = self.editor.current_track().is_instrument();
        let menu = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 25.0));
        ui::status_bar::begin(&ctx, self.preferences.control_hints && self.preferences.show_status_bar && !self.dialog_open());
        ui::chrome::menus(self, &mut ui::child(ui, menu, "menu"));
        let transport = Rect::from_min_max(
            pos2(rect.left(), menu.bottom()),
            pos2(rect.right(), menu.bottom() + if instrument { 55. } else { 45. }),
        );
        ui::transport::show(self, &mut ui::child(ui, transport, "transport"));
        let status_height = if self.preferences.show_status_bar {
            24.0
        } else {
            0.0
        };
        let status = Rect::from_min_max(pos2(rect.left(), rect.bottom() - status_height), rect.max);
        let work = Rect::from_min_max(
            pos2(rect.left() + if instrument {10.} else {4.}, transport.bottom()),
            pos2(rect.right() - if instrument {0.} else {4.}, status.top() - if instrument {1.5} else {3.5}),
        );
        let seeked=transport_position!=self.editor.transport.position;
        let editor = ui::workspace::show(self, &mut ui::child(ui, work, "workspace"),seeked);
        ui::instrumental::update_drag(self, &ctx);
        if self.group_gesture.is_some()
            && ctx.input(|i| i.pointer.button_released(PointerButton::Primary))
        {
            ui::group_edit::finish(self);
        }
        if self.preferences.show_status_bar {
            ui::status_bar::show(self, ui, editor, status);
        }
        self.dialogs(&ctx);
        ui::rename::show(self, &ctx);
        if self.pending.is_none() && self.error.is_none() {
            ui::scripts::dialog(self,&ctx);
            ui::time_edit::show(self, &ctx);
            ui::fill_lyrics::show(self, &ctx);
            ui::settings::PendingPaste::show(self, &ctx);
            ui::unison_split::show(self, &ctx);
            ui::smart_quantize::show(self, &ctx);
            ui::note_tools::show(self, &ctx);
            ui::trace_pitch::show(self, &ctx);
            ui::ornament::show(self,&ctx);
            ui::instrumental::tempo::poll(self,&ctx);
            ui::midi_import::show(self, &ctx);
        }
        self.view_pan.end_frame(&ctx);
        ui::piano::end_keyboard_frame(self, &ctx);
        ui::piano::end_pitch_frame(self, &ctx);
        ui::piano::end_anchor_frame(self, &ctx);
        ui::lanes::end_frame(self,&ctx);
        ui::phonemes::end_frame(self,&ctx);
        ui::panels::end_performance_frame(self, &ctx);
        ui::rocoflex::show(self, &ctx);
        if !self.editor.is_editing() {
            self.synthesis.set_auto_pronunciation_adjustments(self.preferences.auto_pronunciation_adjustments);
            self.synthesis
                .sync_project(&self.editor.project, self.editor.revision);
        }
        if self.editor.transport.playing {
            self.editor.transport.constrain_to_loop();
        }
        self.synthesis.set_loop_range(
            self.editor
                .transport
                .loop_seconds(&self.editor.project.time),
        );
        self.synthesis.sync_transport(
            self.editor.transport.playing,
            self.editor
                .project
                .time
                .seconds_at(self.editor.transport.position)
                .max(0.0),
            looped || self.editor.transport.position != transport_position,
        );
        if self.last_persist.elapsed() > Duration::from_secs(3) {
            self.persist_layout();
        }
    }
}
impl eframe::App for App {
    #[cfg(windows)]
    fn raw_input_hook(&mut self, _: &Context, input: &mut RawInput) {
        input.focused = input.viewport().focused.unwrap_or(input.focused);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        #[cfg(windows)]
        if self.preferences.maximized && ui.ctx().cumulative_frame_nr() == 0 {
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(true));
        }
        ui::icons::with_instrument_icons(self.editor.current_track().is_instrument(), || self.frame(ui));
    }
    fn on_exit(&mut self) {
        ui::piano::cancel_audition(self);
        self.persist_layout();
    }
}
