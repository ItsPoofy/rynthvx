use crate::{
    app::App,
    ui::{
        icons::{Icon, IconButton},
        shortcuts::Command,
        state::DragPayload,
        theme::*,
    },
};
use eframe::egui::*;

pub fn toolbar(app: &mut App, ui: &mut Ui) {
    if app.editor.current_track().is_instrument() {
        super::instrument_toolbar::show(app, ui);
        return;
    }
    match app.piano_tool {
        super::Tool::NoteErase => app.piano_tool = super::Tool::NoteSelect,
        super::Tool::PitchErase => app.piano_tool = super::Tool::PitchDraw,
        _ => {}
    }
    let width = ui.available_width();
    let narrow = width < 472.;
    let compact = width < 647.;
    let grid_inline = width >= 310.;
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        title(app, ui, narrow);
        editing_tools(app, ui, if narrow { 28. } else { 40. });
        ui.add_space(if narrow { 6. } else { 15. });
        if !compact {
            for (icon, action, active) in [
                (Icon::Pitch, Command::PitchCurve, app.show_pitch),
                (Icon::Waveform, Command::Waveform, app.show_waveform),
                (Icon::Retake, Command::Takes, app.show_retakes),
            ] {
                let button =
                    IconButton::command(icon, action, app).framed().size(vec2(32., 24.)).selected(active);
                if ui.add(button).clicked() {
                    action.perform(app, ui.ctx());
                }
                ui.add_space(8.);
            }
            super::scale_guide::toggle(app, ui);
            ui.add_space(if width >= 800. { 20. } else { 8. });
            let caption = crate::i18n::t("网格");
            let w =
                ui.painter().layout_no_wrap(caption.into(), FontId::proportional(13.), MUTED()).size().x;
            if ui.available_width() > w + 274. {
                ui.add(Label::new(RichText::new(caption).color(MUTED())).selectable(false));
                ui.add_space(8.);
            }
        }
        if grid_inline {
            crate::ui::grid::picker(ui, &mut app.view, if narrow { 82. } else { 100. });
            ui.add_space(if narrow { 6. } else { 10. });
        }
        if ui
            .add(
                IconButton::command(Icon::Magnet, Command::Snap, app)
                    .size(vec2(32., 24.))
                    .framed()
                    .selected(app.view.snap),
            )
            .clicked()
        {
            Command::Snap.perform(app, ui.ctx());
        }
        if compact || ui.available_width() < 125. {
            ui.add_space(6.);
            display_options(app, ui, !grid_inline, 32.);
        } else {
            crate::ui::scale::controls::toolbar(app, ui);
        }
    });
}

pub(super) fn display_options(app: &mut App, ui: &mut Ui, grid: bool, width: f32) {
    let instrument = app.editor.current_track().is_instrument();
    let view =
        ui.add(IconButton::new(Icon::Visibility, crate::i18n::t("查看")).size(vec2(width, 24.)).framed());
    Popup::menu(&view).style(crate::ui::chrome::menu_style).show(|ui| {
        ui.set_min_width(205.);
        if grid {
            ui.label(crate::i18n::t("网格"));
            crate::ui::grid::picker(ui, &mut app.view, 205.);
            ui.separator();
        }
        ui.checkbox(&mut app.show_pitch, crate::i18n::t("显示音高曲线"));
        ui.checkbox(&mut app.show_waveform, crate::i18n::t("显示渲染波形"));
        if !instrument {
            ui.checkbox(&mut app.show_retakes, crate::i18n::t("显示 AI 重录小部件"));
        }
        ui.checkbox(&mut app.view.scale.enabled, crate::i18n::t("显示调式音阶"));
        crate::ui::scale::controls::panel(app, ui);
        ui.separator();
        if ui.button(crate::i18n::t("展开 / 折叠钢琴卷帘")).clicked() {
            app.commit_lyric();
            app.piano_collapsed = !app.piano_collapsed;
            ui.close();
        }
    });
}

fn title(app: &mut App, ui: &mut Ui, narrow: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(if narrow { 29. } else { 123. }, 28.), Sense::hover());
    let mut header = crate::ui::child(ui, rect, "piano-title");
    header.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(4.0);
        if ui
            .add(
                IconButton::new(
                    if app.piano_collapsed { Icon::ChevronRight } else { Icon::ChevronDown },
                    crate::i18n::t("展开 / 折叠钢琴卷帘"),
                )
                .size(vec2(20.0, 24.0))
                .icon_size(12.0),
            )
            .clicked()
        {
            app.commit_lyric();
            app.piano_collapsed = !app.piano_collapsed;
            ui.ctx().request_repaint();
        }
        if !narrow {
            ui.add_space(3.);
            crate::ui::section_title(ui, crate::i18n::t("钢琴卷帘"), DragPayload::Piano);
        }
    });
}

fn editing_tools(app: &mut App, ui: &mut Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(4. * width, 24.), Sense::hover());
    ui.painter().rect_filled(rect, 3, BUTTON());
    let mut group = crate::ui::child(ui, rect, "piano-editing-tools");
    group.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        use crate::ui::shortcuts::Command::*;
        for (icon, command, tool) in [
            (Icon::NoteSelect, NotePointer, super::Tool::NoteSelect),
            (Icon::NoteDraw, NotePencil, super::Tool::NoteDraw),
            (Icon::PitchAnchor, PitchPointer, super::Tool::PitchAnchor),
            (Icon::PitchDraw, PitchPencil, super::Tool::PitchDraw),
        ] {
            let button = IconButton::command(icon, command, app)
                .size(vec2(width, 24.))
                .grouped()
                .selected(app.piano_tool == tool);
            if ui.add(button).clicked() {
                command.perform(app, ui.ctx());
            }
        }
    });
}
