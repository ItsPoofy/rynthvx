use super::edit;
use crate::{
    app::{App, FileAction, MidiImportMode},
    model::{EntityId, RetakeComponent},
    ui::{self, instruments::inspector, lanes, note_tools, piano, shortcuts::Command, state::Column},
};
use Command::*;
use eframe::egui::Context;

fn notes(app: &App) -> bool {
    !app.editor.selected.is_empty()
        && !app.editor.track_focus
        && !app.editor.group_focus
        && !app.editor.is_editing()
        && !app.piano_tool.is_pitch()
        && !lanes::parameter_active(app)
        && !ui::phonemes::phoneme_active(app)
}

fn split_target(app: &App) -> Option<EntityId> {
    app.editor
        .selected
        .iter()
        .copied()
        .find(|&id| app.editor.can_split_note_at(id, app.editor.transport.position))
}

impl Command {
    fn panel(self) -> Option<Column> {
        Some(match self {
            VoicePanel => Column::Voice,
            NotePanel => Column::Note,
            Dictionary => Column::Dictionary,
            Effects => Column::Effects,
            Render => Column::Render,
            Scripts => Column::Script,
            _ => return None,
        })
    }

    fn neighbor(self, app: &App) -> Option<(Column, EntityId)> {
        let next = matches!(self, NextTrack | NextGroup | NextNote);
        let column = match self {
            PreviousTrack | NextTrack => Column::Voice,
            PreviousGroup | NextGroup => Column::Editor,
            PreviousNote | NextNote => Column::Note,
            _ => return None,
        };
        inspector::neighbor(app, column, next).map(|id| (column, id))
    }

    pub(super) fn enabled(self, app: &App) -> bool {
        let track = app.editor.current_track();
        if !self.visible(track.is_instrument()) {
            return false;
        }
        match self {
            SaveAs => app.can_save_project_as(),
            ExportUst => app.can_export_current_group_ust(),
            Undo => app.editor.can_undo(),
            Redo => app.editor.can_redo(),
            Delete | Copy | Cut => edit::selected(app),
            Duplicate => !app.editor.track_focus && edit::selected(app),
            Paste => edit::can_paste(app),
            ShiftRight | ShiftLeft => notes(app) && app.editor.can_shift_lyrics(self == ShiftRight),
            FillLyrics | ResetPhones | ResetTiming => notes(app) && app.editor.has_selected_vocal_notes(),
            ResetPitch | ResetTuning => notes(app) && app.editor.has_selected_notes(),
            MuteNotes => notes(app) || app.editor.group_focus && !app.editor.selected_groups.is_empty(),
            Align | Quantize | Transpose | RemoveGaps | SemitoneUp | SemitoneDown => notes(app),
            OctaveUp | OctaveDown => edit::can_transpose(app),
            SplitNote => notes(app) && split_target(app).is_some(),
            JoinNotes => notes(app) && app.editor.can_join_notes(),
            SelectParameters => lanes::selection_available(app),
            SelectNoteParameters | Anchors => lanes::selection_available(app) && lanes::has_notes(app),
            Simplify => lanes::can_simplify(app),
            TracePitch => ui::trace_pitch::available(app),
            MergeGroups => app.editor.can_merge_groups(),
            Unlink => app.editor.can_unlink_groups(),
            SplitUnison => {
                app.editor.unison_split_count().is_ok_and(|n| n > 1)
                    && app
                        .voice_inventory()
                        .and_then(|v| v.configuration.as_ref())
                        .is_some_and(|c| c.family == crate::synthesis::voice::VoiceFamily::Sv2)
            }
            NewTake => ui::retakes::unavailable(app, RetakeComponent::All).is_none(),
            Prune => app.editor.retake_selection().ok().flatten().is_some_and(|s| s.can_prune),
            Ornament => notes(app),
            Extract => track.audio_clip().is_some() && app.extract_notes.is_none(),
            AnalyzeTempo => ui::instrumental::tempo::enabled(app),
            AddGroup | SelectResource => !track.is_instrumental(),
            PreviousTrack | NextTrack | PreviousGroup | NextGroup | PreviousNote | NextNote => {
                !app.editor.is_editing() && self.neighbor(app).is_some()
            }
            Record => app.can_toggle_midi_recording(),
            LoopNotes => ui::transport::selection(app).is_some(),
            _ => true,
        }
    }

    pub(super) fn checked(self, app: &App) -> Option<bool> {
        if let Some(column) = self.panel() {
            if column == Column::Dictionary && app.editor.current_track().is_instrument() {
                return Some(app.instrument_mixer);
            }
            return Some(app.view.columns.contains(&column) && !app.view.auto_hidden.contains(&column));
        }
        use piano::Tool as T;
        Some(match self {
            SyncParameters => app.preferences.sync_note_parameters,
            Snap => app.view.snap,
            BackgroundNotes => app.preferences.show_other_tracks,
            TempoTracks => app.show_time_tracks,
            TracksFirst => app.view.arrangement_first,
            CollapseTracks => app.view.arrangement_collapsed,
            PitchCurve => app.show_pitch,
            Waveform => app.show_waveform,
            Takes => app.show_retakes,
            Scale => app.view.scale.enabled,
            NotePointer => app.piano_tool == T::NoteSelect,
            NotePencil => app.piano_tool == T::NoteDraw,
            PitchPointer => app.piano_tool == T::PitchAnchor,
            PitchPencil => app.piano_tool == T::PitchDraw,
            NotesMode => !app.piano_tool.is_pitch(),
            PitchMode => app.piano_tool.is_pitch(),
            Pointer => matches!(app.piano_tool, T::NoteSelect | T::PitchAnchor),
            Pencil => matches!(app.piano_tool, T::NoteDraw | T::PitchDraw),
            Eraser => matches!(app.piano_tool, T::NoteErase | T::PitchErase),
            Loop => app.editor.transport.looping,
            Metronome => app.synthesis.metronome_enabled(),
            _ => return None,
        })
    }

    pub(crate) fn perform(self, app: &mut App, ctx: &Context) {
        if !self.enabled(app) {
            return;
        }
        match self {
            New => app.request_file(FileAction::New, ctx),
            Open => app.request_file(FileAction::Open, ctx),
            Save | SaveAs => {
                app.save_project(self == SaveAs);
            }
            Import => app.choose_project_import(None, ctx),
            ImportTracks => app.choose_project_import(Some(MidiImportMode::Tracks), ctx),
            ImportAudio => app.import_audio(None, ctx),
            ExportMidi => app.export_midi(),
            ExportUst => app.export_current_group_ust(),
            ExportAudio => app.view.show(Column::Render),
            Recovery => app.show_recovery_folder(),
            Undo => app.editor.undo(),
            Redo => app.editor.redo(),
            SelectAll => edit::select_all(app),
            SelectParameters => lanes::select_all_parameters(app),
            SelectNoteParameters => lanes::select_note_parameters(app),
            SyncParameters => app.preferences.sync_note_parameters = !app.preferences.sync_note_parameters,
            Deselect if app.view.auto_hidden.contains(&Column::Editor) => {
                if let Some(panel) = app.view.focused_panel {
                    app.view.toggle(panel);
                }
            }
            Deselect => edit::clear(app),
            Delete => edit::delete(app),
            Duplicate => edit::duplicate(app),
            Copy => edit::copy(app, ctx),
            Cut => edit::cut(app, ctx),
            Paste => edit::paste(app, ctx),
            TempoTracks => app.show_time_tracks = !app.show_time_tracks,
            CollapseTracks => app.view.arrangement_collapsed = !app.view.arrangement_collapsed,
            TracksFirst => app.view.arrangement_first = !app.view.arrangement_first,
            Snap => app.view.snap = !app.view.snap,
            BackgroundNotes => app.preferences.show_other_tracks = !app.preferences.show_other_tracks,
            PitchCurve => app.show_pitch = !app.show_pitch,
            Takes => app.show_retakes = !app.show_retakes,
            Scale => app.view.scale.enabled = !app.view.scale.enabled,
            Waveform => app.show_waveform = !app.show_waveform,
            Dictionary if app.editor.current_track().is_instrument() => {
                app.instrument_mixer = !app.instrument_mixer
            }
            VoicePanel | NotePanel | Dictionary | Effects | Render | Scripts => {
                if let Some(column) = self.panel() {
                    app.view.toggle(column);
                }
            }
            Resources => app.resources.all(),
            Settings => app.settings = true,
            NotePointer | NotePencil | PitchPointer | PitchPencil => {
                let tool = match self {
                    NotePointer => piano::Tool::NoteSelect,
                    NotePencil => piano::Tool::NoteDraw,
                    PitchPointer => piano::Tool::PitchAnchor,
                    _ => piano::Tool::PitchDraw,
                };
                piano::set_tool(app, tool);
            }
            NotesMode | PitchMode => piano::instrument_mode(app, self == PitchMode),
            Pointer => piano::instrument_tool(app, piano::RollTool::Select),
            Pencil => piano::instrument_tool(app, piano::RollTool::Draw),
            Eraser => piano::instrument_tool(app, piano::RollTool::Erase),
            FillLyrics => ui::fill_lyrics::open(app),
            ShiftRight | ShiftLeft => app.editor.shift_lyrics(self == ShiftRight),
            ResetPitch => app.editor.reset_selected_pitch(),
            ResetPhones => app.editor.reset_selected_phonemes(),
            ResetTiming => app.editor.reset_selected_phoneme_timing(),
            ResetTuning => app.editor.reset_selected_fine_tuning(),
            MuteNotes if app.editor.group_focus => {
                let ids = app.editor.selected_groups.iter().map(|&(_, id)| id).collect::<Vec<_>>();
                app.editor.toggle_group_mute(&ids);
            }
            MuteNotes => app.editor.mute_selected(),
            SplitNote => {
                if let Some(id) = split_target(app) {
                    app.editor.split_note_at(id, app.editor.transport.position);
                }
            }
            JoinNotes => app.editor.join_notes(),
            Simplify => lanes::simplify_selected(app),
            Anchors => lanes::add_anchors(app),
            TracePitch => ui::trace_pitch::open(app),
            Align => note_tools::align(app),
            Quantize => ui::smart_quantize::open(app),
            RemoveGaps => note_tools::open(app, note_tools::Tool::CloseGaps),
            Transpose => note_tools::open(app, note_tools::Tool::Transpose),
            SemitoneUp | SemitoneDown => app.editor.transpose(if self == SemitoneUp { 1 } else { -1 }),
            OctaveUp | OctaveDown => edit::transpose(app, self == OctaveUp),
            MergeGroups => app.editor.merge_selected_groups(),
            Unlink => app.editor.unlink_groups(),
            SplitUnison => ui::unison_split::open(app),
            NewTake => ui::retakes::create(app, RetakeComponent::All),
            Prune => ui::retakes::prune(app),
            Ornament => ui::ornament::open(app),
            Extract => {
                let track = app.editor.current_track();
                if let Some(clip) = track.audio_clip().cloned() {
                    app.open_extraction(track.id, &clip);
                }
            }
            AnalyzeTempo => ui::instrumental::tempo::start(app, ctx),
            AddVoice => {
                app.editor.add_track();
            }
            AddInstrument => {
                app.editor.add_instrument_track();
            }
            AddAudio => {
                let id = app.editor.add_instrumental_track();
                app.import_audio(Some(id), ctx);
            }
            AddGroup => app.editor.add_group(),
            SelectResource => {
                app.view.show(Column::Voice);
                app.resource_picker_requested = true;
            }
            PreviousTrack | NextTrack | PreviousGroup | NextGroup | PreviousNote | NextNote => {
                if let Some((column, id)) = self.neighbor(app) {
                    inspector::move_to(app, ctx, column, id);
                }
            }
            Play => {
                app.stop_midi_recording(true);
                app.editor.transport.toggle();
            }
            Stop => {
                app.stop_midi_recording(true);
                app.editor.transport.stop();
            }
            Record => app.toggle_midi_recording(),
            Loop => {
                app.editor.transport.looping = !app.editor.transport.looping;
                app.preferences.looping = app.editor.transport.looping;
            }
            LoopNotes => ui::transport::loop_selection(app),
            Metronome => {
                let next = !app.synthesis.metronome_enabled();
                app.synthesis.set_metronome(next);
                app.preferences.metronome = next;
            }
            Start => app.editor.transport.position = 0,
            End => app.editor.transport.position = app.editor.project.end(),
            GoToBar => note_tools::open(app, note_tools::Tool::GoToBar),
            StepLeft | StepRight => ui::transport::step_bar(app, self == StepRight),
        }
    }
}
