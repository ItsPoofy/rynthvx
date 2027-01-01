use super::widgets::*;
use crate::{app::App, ui::state::Column};
use eframe::egui::*;

pub(super) fn general(app: &mut App, ui: &mut Ui) {
    row(ui, crate::i18n::t("界面语言"), |ui| {
        ComboBox::from_id_salt("interface-language")
            .icon(crate::ui::panels::controls::chevron)
            .width(ui.available_width())
            .selected_text(app.preferences.language.name())
            .show_ui(ui, |ui| {
                for language in crate::i18n::Language::ALL {
                    if ui
                        .selectable_value(&mut app.preferences.language, language, language.name())
                        .changed()
                    {
                        crate::i18n::set_language(language);
                    }
                }
            });
    });
    row(ui, crate::i18n::t("界面缩放"), |ui| {
        let scale = crate::ui::slider::Slider::new(
            ui.make_persistent_id("zoom"),
            "",
            f64::from(app.preferences.zoom * 100.0),
            25.0,
            200.0,
            100.0,
        )
        .step(5.0)
        .suffix("%")
        .show(ui);
        if let Some(change) = scale.change {
            app.preferences.zoom = (change.value / 100.0) as f32;
        }
    });
    row(ui, crate::i18n::t("Default initial track"), |ui| {
        ComboBox::from_id_salt("default-initial-track")
            .icon(crate::ui::panels::controls::chevron)
            .width(ui.available_width())
            .selected_text(crate::i18n::t(if app.preferences.default_instrument_track {
                "乐器音轨"
            } else {
                "歌声音轨"
            }))
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut app.preferences.default_instrument_track,
                    false,
                    crate::i18n::t("歌声音轨"),
                );
                ui.selectable_value(
                    &mut app.preferences.default_instrument_track,
                    true,
                    crate::i18n::t("乐器音轨"),
                );
            });
    });
    section(ui, crate::i18n::t("帮助和指导"));
    toggle(ui, crate::i18n::t("显示状态栏"), &mut app.preferences.show_status_bar);
    toggle(ui, crate::i18n::t("显示控件操作提示"), &mut app.preferences.control_hints);
    toggle(ui, crate::i18n::t("Mouse wheel: track volume and pan"), &mut app.preferences.hover_track_mixer);
    toggle(ui, crate::i18n::t("Mouse wheel: vocal modes"), &mut app.preferences.scroll_vocal_modes);
    section(ui, crate::i18n::t("工作区"));
    row(ui, crate::i18n::t("工具列宽度"), |ui| {
        crate::ui::slider::value(
            ui,
            "panel-width",
            &mut app.view.panel_width,
            140.,
            420.,
            crate::ui::state::ViewState::initial(app.editor.current_track().is_instrument()).panel_width,
            1.,
            " px",
        );
    });
    row(ui, crate::i18n::t("布局"), |ui| {
        if ui.button(crate::i18n::t("重置工作区布局")).clicked() {
            app.view = crate::ui::state::ViewState::initial(app.editor.current_track().is_instrument());
        }
    });
    section(ui, crate::i18n::t("Integrations"));
    toggle(ui, crate::i18n::t("Enable local agent bridge"), &mut app.preferences.agent_bridge);
    row(ui, crate::i18n::t("ROCOFLEX_EXECUTABLE"), |ui| {
        let status = crate::ui::rocoflex::status(app).to_owned();
        if ui.button(crate::i18n::t("ROCOFLEX_BROWSE")).clicked() {
            crate::ui::rocoflex::choose_executable(app, ui.ctx());
        }
        if ui
            .add_enabled(
                crate::ui::rocoflex::can_unload(app),
                Button::new(crate::i18n::t("ROCOFLEX_UNLOAD")),
            )
            .clicked()
        {
            crate::ui::rocoflex::unload(app, ui.ctx());
        }
        ui.add(Label::new(status).truncate());
    });
    if let Some(error) = crate::ui::rocoflex::diagnostic(app) {
        ui.label(RichText::new(crate::i18n::message(error)).color(crate::ui::theme::MUTED()));
    }
}

pub(super) fn audio(app: &mut App, ui: &mut Ui) {
    section(ui, crate::i18n::t("音频输出"));
    row(ui, crate::i18n::t("输出设备"), |ui| {
        ui.label(crate::i18n::t("系统默认输出设备"));
    });
    row(ui, crate::i18n::t("播放格式"), |ui| {
        ui.label(crate::i18n::t("设备默认格式"));
    });
    if let Some(error) = app.synthesis.playback_error() {
        ui.colored_label(Color32::from_rgb(218, 142, 126), crate::i18n::message(&error));
    }
    section(ui, crate::i18n::t("MIDI 输入"));
    super::recording::midi_input(app, ui);
}

pub(super) fn editing(app: &mut App, ui: &mut Ui) {
    app.preferences.navigation.settings(ui);
    section(ui, crate::i18n::t("钢琴卷帘"));
    row(ui, crate::i18n::t("半音行高"), |ui| {
        crate::ui::slider::value(
            ui,
            "row-height",
            &mut app.view.row_height,
            12.,
            36.,
            crate::ui::state::ViewState::initial(app.editor.current_track().is_instrument()).row_height,
            1.,
            " px",
        );
    });
    toggle(ui, crate::i18n::t("音符对齐网格"), &mut app.view.snap);
    toggle(
        ui,
        crate::i18n::t("Prevent Note Overlap During Resizing"),
        &mut app.preferences.prevent_note_overlap_resize,
    );
    toggle(
        ui,
        crate::i18n::t("Prevent Note Overlap During Dragging/Note Creation"),
        &mut app.preferences.prevent_note_overlap_drag,
    );
    row(ui, crate::i18n::t("网格精度"), |ui| {
        crate::ui::grid::picker(ui, &mut app.view, ui.available_width());
    });
    toggle(ui, crate::i18n::t("Snap new graph points to the grid"), &mut app.preferences.snap_graph_points);
    toggle(
        ui,
        crate::i18n::t("Edit point coordinates on hover"),
        &mut app.preferences.graph_coordinate_entry,
    );
    toggle(
        ui,
        crate::i18n::t("Automatically apply suggested timing and pitch"),
        &mut app.preferences.auto_pronunciation_adjustments,
    );
    toggle(
        ui,
        crate::i18n::t("Play a tone when moving notes"),
        &mut app.preferences.audition_dragged_notes,
    );
    let instrument = app.editor.current_track().is_instrument();
    if !instrument {
        use crate::{i18n::t, model::NoteMode};
        row(ui, t("Default lyrics"), |ui| {
            ui.add_sized(
                vec2(ui.available_width(), 28.),
                crate::ui::text_field(&mut app.preferences.new_lyric).char_limit(255),
            );
        });
        row(ui, t("Default pitch mode"), |ui| {
            let mode = &mut app.preferences.new_pitch_mode;
            ComboBox::from_id_salt("default-pitch-mode")
                .icon(crate::ui::panels::controls::chevron)
                .width(ui.available_width())
                .selected_text(t(if *mode == NoteMode::Rap { "说唱" } else { "歌唱" }))
                .show_ui(ui, |ui| {
                    ui.selectable_value(mode, NoteMode::Singing, t("歌唱"));
                    ui.selectable_value(mode, NoteMode::Rap, t("说唱"));
                });
        });
        toggle(ui, t("Advance to the next note with Space"), &mut app.preferences.space_advances_lyric);
    }
    app.preferences.paste_options(instrument).settings(ui);
    section(ui, crate::i18n::t("显示"));
    toggle(ui, crate::i18n::t("显示音高线"), &mut app.show_pitch);
    toggle(ui, crate::i18n::t("显示波形"), &mut app.show_waveform);
    toggle(ui, crate::i18n::t("编排位于上方"), &mut app.view.arrangement_first);
    toggle(ui, crate::i18n::t("显示曲速和拍号轨"), &mut app.show_time_tracks);
    section(ui, crate::i18n::t("装饰"));
    toggle(ui, crate::i18n::t("显示角色图像"), &mut app.preferences.display_background_image);
    row(ui, crate::i18n::t("图像透明度"), |ui| {
        let mut percent = app.preferences.background_transparency * 100.;
        if crate::ui::slider::value(
            ui,
            "artwork-opacity",
            &mut percent,
            0.,
            100.,
            super::Preferences::default().background_transparency * 100.,
            10.,
            "%",
        )
        .changed()
        {
            app.preferences.background_transparency = percent / 100.;
        }
    });
}

pub(super) fn rendering(app: &mut App, ui: &mut Ui) {
    section(ui, crate::i18n::t("音频导出"));
    field_row(ui, crate::i18n::t("音频转换器（FFmpeg）"), 48., |ui| {
        converter(app, ui);
    });
    row(ui, crate::i18n::t("导出设置"), |ui| {
        if ui.button(crate::i18n::t("打开渲染面板")).clicked() {
            if !app.view.columns.contains(&Column::Render) {
                app.view.toggle(Column::Render);
            }
            app.settings = false;
        }
    });
}

fn converter(app: &mut App, ui: &mut Ui) {
    use crate::{i18n::t, synthesis::audio::AudioFileFormat, ui::theme::TEXT};
    use std::path::PathBuf;

    let state = ui.make_persistent_id("automatic-converter");
    let settings = &app.synthesis.library.settings;
    let mut automatic = settings.audio_converter_auto;
    let mut manual = settings.audio_converter.clone();
    let mut found = ui.data(|data| data.get_temp::<Option<PathBuf>>(state));
    if automatic && found.as_ref().and_then(Option::as_ref).is_none_or(|path| !path.is_file()) {
        found = Some(AudioFileFormat::detect_converter());
        if found == Some(None) {
            automatic = false;
            manual = None;
            app.synthesis.set_audio_converter(None, false);
        }
    }

    let bounds = ui.max_rect();
    let choose = t("选择文件…");
    let detect = t("自动查找");
    let button_width = (ui.painter().layout_no_wrap(choose.into(), FontId::proportional(12.), TEXT()).size().x
        + 2. * ui.spacing().button_padding.x).min(bounds.width() * 0.52);
    let width = (bounds.width() - button_width - 8.).max(1.);
    let control = Rect::from_min_size(bounds.min, vec2(width, 28.));
    let mut first = crate::ui::child(ui, control, "auto-find");
    let caption = first.painter().layout(detect.into(), FontId::proportional(12.), TEXT(), (width - 32.).max(1.));
    let was_automatic = automatic;
    checkbox(&mut first, detect, &mut automatic, width, 28., caption);
    if automatic != was_automatic {
        if automatic {
            let detected = AudioFileFormat::detect_converter();
            automatic = detected.is_some();
            if !automatic { manual = None; }
            found = Some(detected);
        } else {
            found = None;
        }
        app.synthesis.set_audio_converter(manual.clone(), automatic);
    }

    let button = Rect::from_center_size(
        pos2(bounds.right() - button_width * 0.5, bounds.center().y), vec2(button_width, 28.));
    let mut chooser = crate::ui::child(ui, button, "choose-converter");
    if chooser.add_enabled(!automatic, Button::new(choose).truncate().min_size(button.size())).clicked() && let Some(path) = rfd::FileDialog::new().set_title("FFmpeg").pick_file() {
        manual = Some(path);
        found = None;
        app.synthesis.set_audio_converter(manual.clone(), false);
    }

    let path = if automatic { found.as_ref().and_then(Option::as_ref) } else { manual.as_ref() };
    let line = Rect::from_min_max(control.left_bottom(), pos2(control.right(), bounds.bottom()));
    if let Some(path) = path {
        let path = path.display().to_string();
        ui.place(line, Label::new(&path).truncate()).on_hover_text(&path);
    } else if found == Some(None) {
        ui.place(line, Label::new(RichText::new(crate::i18n::message("未找到 FFmpeg，请在设置中选择音频转换器。"))
            .color(ui.visuals().error_fg_color)).truncate());
    }
    ui.data_mut(|data| {
        if let Some(found) = found { data.insert_temp(state, found); }
        else { data.remove::<Option<PathBuf>>(state); }
    });
}
