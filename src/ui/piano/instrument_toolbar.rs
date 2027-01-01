use super::Tool;
use crate::{
    app::App,
    i18n,
    ui::{
        child,
        icons::{Icon, IconButton},
        state::DragPayload,
        theme::*,
    },
};
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RollTool {
    Select,
    Draw,
    Erase,
}

impl RollTool {
    fn from_piano(tool: Tool) -> Self {
        match tool {
            Tool::PitchAnchor | Tool::NoteSelect => Self::Select,
            Tool::PitchDraw | Tool::NoteDraw => Self::Draw,
            Tool::PitchErase | Tool::NoteErase => Self::Erase,
        }
    }
}

fn select(app: &mut App, pitch: bool, tool: RollTool) {
    let tool = match (pitch, tool) {
        (false, RollTool::Select) => Tool::NoteSelect,
        (false, RollTool::Draw) => Tool::NoteDraw,
        (false, RollTool::Erase) => Tool::NoteErase,
        (true, RollTool::Select) => Tool::PitchAnchor,
        (true, RollTool::Draw) => Tool::PitchDraw,
        (true, RollTool::Erase) => Tool::PitchErase,
    };
    super::set_tool(app, tool);
}

pub fn instrument_tool(app: &mut App, tool: RollTool) {
    let pitch = app.piano_tool.is_pitch();
    select(app, pitch, tool);
}

pub fn instrument_mode(app: &mut App, pitch: bool) {
    let tool = RollTool::from_piano(app.piano_tool);
    select(app, pitch, tool);
}

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    let rect = ui.max_rect();
    use crate::ui::shortcuts::Command;
    let pitch = app.piano_tool.is_pitch();
    let grid_inline = rect.width() >= 368.;
    let compact = rect.width() < 505.;
    let center = pos2(
        if compact {
            rect.center()
                .x
                .min(rect.right() - if grid_inline { 224. } else { 129. })
                .max(rect.left() + 124.)
        } else {
            rect.center().x
        },
        rect.center().y,
    );
    let mut left = child(
        ui,
        Rect::from_min_max(rect.min + vec2(11.0, 0.0), pos2(center.x - 52.0, rect.bottom())),
        "instrument-roll-mode",
    );
    left.horizontal_centered(|ui| {
        let captions = [i18n::t("Notes"), i18n::t("Pitch")];
        let show_text = captions
            .iter()
            .map(|s| ui.painter().layout_no_wrap((*s).into(), FontId::proportional(13.), TEXT()).size().x)
            .sum::<f32>()
            + 62.
            <= ui.available_width();
        ui.spacing_mut().item_spacing.x = 4.0;
        for (mode, icon, key) in [(false, Icon::Notes, "Notes"), (true, Icon::Pitch, "Pitch")] {
            let title = i18n::t(key);
            let text = ui.painter().layout_no_wrap(
                title.into(),
                FontId::proportional(13.0),
                if mode == pitch { TEXT() } else { MUTED() },
            );
            let (r, response) = ui.allocate_exact_size(
                vec2(if show_text { text.size().x + 29. } else { 27. }, 26.),
                Sense::click_and_drag(),
            );
            response.widget_info(|| {
                WidgetInfo::selected(WidgetType::SelectableLabel, true, mode == pitch, title)
            });
            if response.hovered() {
                ui.painter().rect_filled(r, 3, BUTTON());
            }
            icon.paint(
                ui,
                Rect::from_center_size(pos2(r.left() + 10.0, r.center().y), Vec2::splat(15.0)),
                if mode == pitch { TEXT() } else { MUTED() },
            );
            if show_text {
                ui.painter().galley(pos2(r.left() + 22., r.center().y - text.size().y * 0.5), text, TEXT());
            }
            response.dnd_set_drag_payload(DragPayload::Piano);
            let command = if mode { Command::PitchMode } else { Command::NotesMode };
            if command.hint(response, &app.preferences, true).clicked() {
                command.perform(app, ui.ctx());
                app.piano_collapsed = false;
            }
        }
    });
    let segment = Rect::from_center_size(center, vec2(96.0, 24.0));
    ui.painter().rect_filled(segment, 4, BUTTON());
    let mut edit = child(ui, segment, "instrument-roll-edit");
    edit.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let active = RollTool::from_piano(app.piano_tool);
        for (tool, icon, command) in [
            (RollTool::Select, Icon::Pointer, Command::Pointer),
            (RollTool::Draw, Icon::Pencil, Command::Pencil),
            (RollTool::Erase, Icon::Eraser, Command::Eraser),
        ] {
            if ui
                .add(
                    IconButton::command(icon, command, app)
                        .size(vec2(32.0, 24.0))
                        .icon_size(18.0)
                        .grouped()
                        .selected(active == tool),
                )
                .clicked()
            {
                command.perform(app, ui.ctx());
            }
        }
    });
    let mut right = child(
        ui,
        Rect::from_min_max(
            pos2(center.x + 52.0, rect.top()),
            rect.max - vec2(if compact { 12. } else { 20. }, 0.),
        ),
        "instrument-roll-display",
    );
    right.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        super::toolbar::display_options(app, ui, !grid_inline, if compact { 32. } else { 44. });
        if ui
            .add(
                IconButton::command(Icon::Magnet, Command::Snap, app)
                    .size(vec2(32.0, 24.0))
                    .framed()
                    .selected(app.view.snap),
            )
            .clicked()
        {
            Command::Snap.perform(app, ui.ctx());
        }
        if grid_inline {
            crate::ui::grid::picker(ui, &mut app.view, if compact { 82. } else { 96. });
        }
    });
}
