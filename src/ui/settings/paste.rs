use super::widgets::{row, section};
use crate::{
    app::App,
    i18n::t,
    model::ticks,
    ui::{lanes, piano, prompt, theme::section_title_font},
};
use eframe::egui::*;
use rynthv::clipboard::Content;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Position {
    Playhead,
    Relative,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum GroupMode {
    Separate,
    Linked,
}

#[derive(Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PasteOptions {
    position: Option<Position>,
    groups: Option<GroupMode>,
}

impl PasteOptions {
    pub fn voice() -> Self {
        Self { position: Some(Position::Playhead), groups: Some(GroupMode::Separate) }
    }

    pub fn linked(self) -> bool {
        self.groups == Some(GroupMode::Linked)
    }

    fn position(&mut self, ui: &mut Ui, allow_reset: bool) {
        choices(
            ui,
            "paste-position",
            &mut self.position,
            allow_reset,
            [
                (Position::Playhead, t("At the playhead")),
                (Position::Relative, t("Relative to the left edge of the view")),
            ],
        );
    }

    fn groups(&mut self, ui: &mut Ui, allow_reset: bool) {
        choices(
            ui,
            "paste-groups",
            &mut self.groups,
            allow_reset,
            [
                (GroupMode::Linked, t("Paste as linked groups")),
                (GroupMode::Separate, t("Paste as separate groups")),
            ],
        );
    }

    pub(super) fn settings(&mut self, ui: &mut Ui) {
        section(ui, t("Copy and Paste"));
        row(ui, t("Paste position"), |ui| self.position(ui, true));
        row(ui, t("音符组"), |ui| self.groups(ui, true));
    }
}

fn choices<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: &str,
    value: &mut Option<T>,
    allow_reset: bool,
    options: [(T, &'static str); 2],
) {
    let text = options
        .iter()
        .find(|(v, _)| Some(*v) == *value)
        .map_or(t("Ask on next paste"), |(_, label)| *label);
    ComboBox::from_id_salt(id)
        .icon(crate::ui::panels::controls::chevron)
        .width(ui.available_width())
        .selected_text(text)
        .show_ui(ui, |ui| {
            if allow_reset {
                ui.selectable_value(value, None, t("Ask on next paste"));
            }
            for (option, label) in options {
                ui.selectable_value(value, Some(option), label);
            }
        });
}

pub struct PendingPaste {
    data: Content,
    project: (u64, u64),
    track: crate::model::EntityId,
    playhead: i64,
    start: i64,
    options: PasteOptions,
}

impl PendingPaste {
    pub(crate) fn receive(app: &mut App, data: Content) {
        if app.paste.is_some() || app.editor.is_editing() || app.editor.track_focus {
            return;
        }
        let instrument = app.editor.current_track().is_instrument();
        let mut options = *app.preferences.paste_options(instrument);
        let ask = options.position.is_none() || !data.groups.is_empty() && options.groups.is_none();
        options.position.get_or_insert(Position::Playhead);
        options.groups.get_or_insert(if instrument { GroupMode::Linked } else { GroupMode::Separate });
        let start =
            ticks(if data.groups.is_empty() { app.view.piano.start } else { app.view.arrangement.start });
        let paste = Self {
            data,
            project: (app.editor.instance, app.editor.revision),
            track: app.editor.track,
            playhead: app.editor.transport.position,
            start,
            options,
        };
        if ask {
            app.paste = Some(paste);
        } else {
            paste.apply(app);
        }
    }

    fn apply(self, app: &mut App) {
        if self.project != (app.editor.instance, app.editor.revision) || self.track != app.editor.track {
            return;
        }
        let data = self.data;
        let at = if self.options.position == Some(Position::Relative) && data.position_set {
            let Some(at) = data
                .origin()
                .and_then(|origin| origin.checked_sub(data.position))
                .and_then(|x| x.checked_add(self.start))
            else {
                app.error = Some(t("粘贴位置超出可用范围。").into());
                return;
            };
            at.max(0)
        } else {
            self.playhead
        };
        if !app.editor.group_focus && lanes::parameter_active(app) {
            lanes::parameter_paste_content(app, data, at);
        } else if !app.editor.group_focus && app.piano_tool == piano::Tool::PitchAnchor {
            piano::anchor_paste_content(app, data, at);
        } else {
            match app.paste_content(data, at) {
                Err(error) => app.error = Some(error),
                Ok(0) => {}
                Ok(_) => app.status = t("粘贴").into(),
            }
        }
    }

    pub fn show(app: &mut App, ctx: &Context) {
        let Some(mut pending) = app.paste.take() else { return };
        let popup = Popup::is_any_open(ctx);
        let modal = Modal::new(Id::new("paste-options"))
            .frame(prompt::form_frame())
            .backdrop_color(Color32::from_black_alpha(52))
            .show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 72.).clamp(150., 312.));
                ui.spacing_mut().item_spacing.y = 10.;
                ui.spacing_mut().interact_size.y = 30.;
                ui.label(RichText::new(t("Copy and Paste")).font(section_title_font()).size(16.));
                ui.add_space(4.);
                ui.label(t("Paste position"));
                pending.options.position(ui, false);
                ui.label(t("音符组"));
                pending.options.groups(ui, false);
                ui.add_space(5.);
                prompt::confirm_row(ui, true, true)
            });
        let (mut apply, mut cancel) = modal.inner;
        if modal.is_top_modal && !popup && !modal.any_popup_open {
            cancel |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            if !ctx.egui_wants_keyboard_input() {
                apply |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            }
        }
        if cancel {
            return;
        }
        if apply {
            let instrument = app.editor.current_track().is_instrument();
            *app.preferences.paste_options(instrument) = pending.options;
            pending.apply(app);
        } else {
            app.paste = Some(pending);
        }
    }
}
