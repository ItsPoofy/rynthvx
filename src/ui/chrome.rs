mod actions;
pub(crate) mod edit;
mod keyboard;
mod menu;
use crate::{
    app::{App, FileAction},
    i18n::t,
    ui::shortcuts::Command,
};
use Command::*;
use eframe::egui::*;
pub(crate) use keyboard::dispatch;
pub use keyboard::shortcuts;

pub(crate) fn shortcut_text(shortcut: &str) -> String {
    if cfg!(target_os = "macos") {
        shortcut.replace("Ctrl+", "⌘").replace("Shift+", "⇧").replace("Alt+", "⌥")
    } else {
        shortcut.to_owned()
    }
}

fn recent_menu(app: &mut App, ui: &mut Ui, ctx: &Context) {
    let mut next = None;
    ui.add_enabled_ui(!app.preferences.recent_projects.is_empty(), |ui| {
        ui.menu_button(crate::i18n::t("Open Recent"), |ui| {
            for file in &app.preferences.recent_projects {
                let title = file.file_name().unwrap_or(file.as_os_str()).to_string_lossy();
                if ui
                    .selectable_label(false, title.as_ref())
                    .on_hover_text(file.display().to_string())
                    .clicked()
                {
                    next = Some(file.clone());
                }
            }
            ui.separator();
            let clear = ui.button(crate::i18n::t("Clear Recent Projects")).clicked();
            if clear {
                app.preferences.recent_projects.clear();
            }
            if clear || next.is_some() {
                ui.close();
            }
        });
    });
    if let Some(file) = next {
        app.request_file(FileAction::OpenPath(file), ctx);
    }
}

pub(crate) use menu::{commands, fit_action, item, separator, style as menu_style};

pub(super) fn context_menu(response: &Response, show: impl FnOnce(&mut Ui)) {
    Popup::context_menu(response).style(menu::style).show(show);
}

pub(super) fn reset_menu(app: &mut App, ui: &mut Ui) {
    let enabled = app.editor.has_selected_notes();
    ui.add_enabled_ui(enabled, |ui| {
        ui.menu_button(t("重置"), |ui| {
            ui.set_min_width(148.);
            commands(app, ui, &[ResetPitch, ResetTuning, ResetPhones, ResetTiming]);
        });
    });
}

const MENUS: [&str; 9] = ["文件", "编辑", "查看", "修改", "自动处理", "项目", "走带控制", "脚本", "其他"];

pub fn menus(app: &mut App, ui: &mut Ui) {
    let ix = app.editor.current_track().is_instrument();
    let config = eframe::egui::containers::menu::MenuConfig::default().style(menu::style);
    MenuBar::new().config(config).ui(ui, |ui| {
        ui.spacing_mut().button_padding = vec2(12.5, 3.);
        ui.spacing_mut().item_spacing.x = 0.;
        ui.visuals_mut().override_text_color = Some(super::theme::MUTED());
        let widths = if ix {
            [252., 357., 208., 312., 300., 280., 346., 242., 182.]
        } else {
            [252., 276., 246., 310., 300., 288., 316., 242., 182.]
        };
        let face = TextStyle::Button.resolve(ui.style());
        let available = ui.available_width();
        let full = MENUS.map(|title| {
            ui.painter().layout_no_wrap(t(title).into(), face.clone(), Color32::WHITE).size().x + 25.
        });
        let mut remaining = available;
        let overflow = full.iter().sum::<f32>() > available;
        for (i, &title) in MENUS.iter().enumerate() {
            if overflow && full[i] + 48. > remaining {
                ui.menu_button("…", |ui| {
                    for j in i..MENUS.len() {
                        menu::root(ui, t(MENUS[j]), widths[j], |ui| contents(app, ui, MENUS[j], ix));
                    }
                });
                break;
            }
            menu::root(ui, t(title), widths[i], |ui| contents(app, ui, title, ix));
            remaining -= full[i];
        }
    });
}

fn contents(app: &mut App, ui: &mut Ui, title: &str, ix: bool) {
    use menu::{heading, separator};
    match title {
        "文件" => {
            commands(app, ui, &[New, Open]);
            recent_menu(app, ui, &ui.ctx().clone());
            commands(app, ui, &[Save, SaveAs]);
            separator(ui);
            commands(app, ui, &[Import, ImportAudio]);
            ui.menu_button(t("Export"), |ui| commands(app, ui, &[ExportAudio, ExportMidi, ExportUst]));
            separator(ui);
            commands(app, ui, &[Recovery]);
        }
        "编辑" => {
            heading(ui, "History", true);
            commands(app, ui, &[Undo, Redo]);
            heading(ui, "Selection", false);
            commands(
                app,
                ui,
                &[
                    SelectAll,
                    SelectParameters,
                    SelectNoteParameters,
                    SyncParameters,
                    Deselect,
                    Delete,
                    Duplicate,
                ],
            );
            heading(ui, "Clipboard", false);
            commands(app, ui, &[Copy, Cut, Paste]);
        }
        "查看" => {
            heading(ui, "音轨", true);
            ui.menu_button(t("Grid and Snap"), |ui| super::grid::choices(ui, &mut app.view, true));
            commands(app, ui, &[TempoTracks]);
            heading(ui, "钢琴卷帘", false);
            ui.menu_button(t("网格"), |ui| super::grid::choices(ui, &mut app.view, false));
            commands(app, ui, &[Snap]);
            separator(ui);
            if ix {
                commands(app, ui, &[NotesMode, PitchMode]);
                separator(ui);
                commands(app, ui, &[Pointer, Pencil, Eraser]);
            } else {
                commands(app, ui, &[NotePointer, NotePencil, PitchPointer, PitchPencil]);
            }
            commands(app, ui, &[BackgroundNotes]);
            ui.menu_button(t("显示"), |ui| {
                commands(app, ui, &[PitchCurve, Takes, Scale, Waveform, CollapseTracks, TracksFirst])
            });
            heading(ui, "Side Panels", false);
            commands(
                app,
                ui,
                &[VoicePanel, NotePanel, Dictionary, Effects, Render, Scripts, Resources, Settings],
            );
        }
        "修改" => {
            heading(ui, "音符", true);
            commands(app, ui, &[FillLyrics, ShiftRight, ShiftLeft]);
            reset_menu(app, ui);
            commands(app, ui, &[MuteNotes, SplitNote, JoinNotes]);
            heading(ui, "参数", false);
            commands(app, ui, &[Simplify, Anchors, TracePitch]);
            heading(ui, "Score Editing", false);
            commands(app, ui, &[Align, Quantize, RemoveGaps]);
            separator(ui);
            commands(app, ui, &[Transpose, SemitoneUp, SemitoneDown, OctaveUp, OctaveDown]);
            separator(ui);
            commands(app, ui, &[MergeGroups, Unlink, SplitUnison]);
        }
        "自动处理" => {
            commands(app, ui, &[NewTake, Prune, Ornament]);
            separator(ui);
            commands(app, ui, &[Extract, AnalyzeTempo]);
        }
        "项目" => {
            commands(app, ui, &[AddVoice, AddInstrument, AddAudio, AddGroup, SelectResource]);
            separator(ui);
            commands(
                app,
                ui,
                &[PreviousTrack, NextTrack, PreviousGroup, NextGroup, PreviousNote, NextNote],
            );
        }
        "走带控制" => {
            heading(ui, "Playback", true);
            commands(app, ui, &[Play, Record, Stop, Loop, LoopNotes, Metronome]);
            heading(ui, "Playhead", false);
            commands(app, ui, &[Start, End, GoToBar, StepRight, StepLeft]);
        }
        "脚本" => super::scripts::menu(app, ui),
        _ => {
            if ui.button(t("关于 RynthV")).clicked() {
                ui.close();
                app.about = true;
            }
        }
    }
}
