use super::{prompt, slider::Slider, theme::*};
use crate::{
    app::App,
    i18n::t,
    model::{EntityId, QUARTER, ticks},
};
use eframe::egui::*;

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Tool {
    Transpose,
    CloseGaps,
    GoToBar,
}

pub struct Dialog {
    tool: Tool,
    instance: EntityId,
    reference: Option<EntityId>,
    revision: u64,
    text: String,
    focus: bool,
    threshold: u8,
    affected: usize,
}

pub fn open(app: &mut App, tool: Tool) {
    app.commit_lyric();
    super::tempo_input::finish(app);
    app.editor.finish();
    if tool != Tool::GoToBar && app.editor.selected.is_empty() {
        return;
    }
    let text = String::new();
    let threshold = app.preferences.short_gap_power.min(7);
    app.note_tool = Some(Dialog {
        tool,
        instance: app.editor.instance,
        reference: app.editor.reference,
        revision: app.editor.revision,
        text,
        focus: true,
        threshold,
        affected: if tool == Tool::CloseGaps { app.editor.gap_count(QUARTER >> threshold) } else { 0 },
    });
}

pub fn align(app: &mut App) {
    let prevent = app.preferences.prevent_note_overlap_resize;
    app.editor.align_notes(ticks(app.view.step()), prevent);
}

fn numeric(ui: &mut Ui, dialog: &mut Dialog) -> Option<i32> {
    let shift = dialog.tool == Tool::Transpose;
    ui.spacing_mut().item_spacing.y = 6.;
    ui.weak(t(if shift { "Pitch shift (semitones)" } else { "Bar number" }));
    let field = ui.add_sized(
        vec2(ui.available_width(), 28.),
        crate::ui::number_editor(&mut dialog.text)
            .id(ui.id().with("amount"))
            .char_limit(10)
            .vertical_align(Align::Center)
            .background_color(PANEL())
            .margin(vec2(6., 0.)),
    );
    if dialog.focus {
        dialog.focus = false;
        field.request_focus();
        if let Some(mut state) = TextEdit::load_state(ui.ctx(), field.id) {
            state.cursor.set_char_range(Some(text::CCursorRange::two(
                text::CCursor::new(0),
                text::CCursor::new(dialog.text.chars().count()),
            )));
            state.store(ui.ctx(), field.id);
        }
    }
    let value = dialog
        .text
        .trim()
        .parse::<i32>()
        .ok()
        .filter(|v| if shift { (-127..=127).contains(v) } else { *v > 0 });
    if value.is_none() && !dialog.text.is_empty() {
        ui.painter().rect_stroke(field.rect, 4, Stroke::new(1., Color32::LIGHT_RED), StrokeKind::Inside);
    }
    ui.add_space(14.);
    value
}

pub fn show(app: &mut App, ctx: &Context) {
    let Some(mut state) = app.note_tool.take() else { return };
    if app.editor.instance != state.instance
        || app.editor.revision != state.revision
        || app.editor.reference != state.reference
    {
        return;
    }
    let mut value = None;
    let mut apply = false;
    let mut cancel = false;
    let modal =
        Modal::new(Id::new(("score-tool", state.tool as u8))).frame(prompt::form_frame()).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 68.).clamp(174., 312.));
            ui.spacing_mut().item_spacing.y = 14.;
            let name = match state.tool {
                Tool::Transpose => "Transpose",
                Tool::GoToBar => "Go to Bar",
                Tool::CloseGaps => "Remove Short Gaps",
            };
            ui.label(RichText::new(t(name)).font(section_title_font()).size(16.));
            if state.tool == Tool::CloseGaps {
                let count = state.affected;
                ui.weak(crate::lformat!("Notes to extend: {count}"));
                if let Some(update) = Slider::new(
                    ui.id().with("gap-length"),
                    t("Threshold"),
                    f64::from(state.threshold),
                    0.,
                    7.,
                    4.,
                )
                .step(1.)
                .live()
                .format(&|v| crate::lformat!("1/{} Quarter", 1 << v as u8))
                .show(ui)
                .change
                {
                    state.threshold = update.value as u8;
                    state.affected = app.editor.gap_count(QUARTER >> state.threshold);
                }
                value = Some(i32::from(state.threshold));
            } else {
                value = numeric(ui, &mut state);
            }
            (apply, cancel) = prompt::confirm_row(ui, value.is_some(), true);
        });
    if modal.is_top_modal && !modal.any_popup_open {
        cancel |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        apply |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    }
    if cancel {
        return;
    }
    if apply && let Some(n) = value {
        match state.tool {
            Tool::Transpose => app.editor.transpose(n),
            Tool::GoToBar => app.editor.transport.position = app.editor.project.time.bar_position(n - 1),
            Tool::CloseGaps => {
                app.preferences.short_gap_power = state.threshold;
                app.editor.close_gaps(QUARTER >> state.threshold);
            }
        }
    } else {
        app.note_tool = Some(state);
    }
}
