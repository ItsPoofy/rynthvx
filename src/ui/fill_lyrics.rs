use crate::{
    app::App,
    editor::{LyricSelection, split_lyrics},
    ui::theme::*,
};
use eframe::egui::{
    text::{CCursor, CCursorRange},
    *,
};

pub struct FillLyrics {
    selection: LyricSelection,
    text: String,
    repeat: bool,
    by_character: bool,
    focus: bool,
    words: Vec<String>,
}

pub fn open(app: &mut App) {
    super::tempo_input::finish(app);
    app.commit_lyric();
    app.editor.finish();
    if let Some((selection, text)) = app.editor.lyric_selection() {
        app.fill_lyrics = Some(FillLyrics {
            selection,
            words: split_lyrics(&text,app.preferences.split_lyric_characters),
            text,
            repeat: app.preferences.repeat_lyrics,
            by_character: app.preferences.split_lyric_characters,
            focus: true,
        });
    }
}

pub fn show(app: &mut App, ctx: &Context) {
    let Some(mut edit) = app.fill_lyrics.take() else {
        return;
    };
    let width = (ctx.content_rect().width()-72.).clamp(180.,372.);
    let input_height = (ctx.content_rect().height()-242.).clamp(52.,238.);
    let mut submit = false;
    let mut cancel = false;
    let mut changed = false;
    let modal = Modal::new(Id::new("fill-lyrics"))
        .frame(super::prompt::form_frame())
        .backdrop_color(Color32::from_black_alpha(52))
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.horizontal(|ui|{
                ui.label(RichText::new(crate::i18n::t("填入歌词")).font(section_title_font()).size(16.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui|{
                    let count=edit.words.len();
                    let total=edit.selection.len();
                    let ink=if count>total { Color32::from_rgb(241,174,115) }else{MUTED()};
                    ui.label(RichText::new(format!("{count} / {total}")).color(ink));
                });
            });
            ui.add_space(4.);
            let input_id = Id::new("fill-lyrics-text");
            if edit.focus {
                TextEdit::store_state(ctx, input_id, Default::default());
            }
            Frame::new()
                .fill(PANEL())
                .stroke(Stroke::new(1.0, MUTED()))
                .corner_radius(4)
                .inner_margin(5)
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("fill-lyrics-scroll")
                        .max_height(input_height)
                        .min_scrolled_height(input_height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let input = ui.add(
                                TextEdit::multiline(&mut edit.text)
                                    .id(input_id)
                                    .desired_width(f32::INFINITY)
                                    .min_size(vec2(0.0, input_height))
                                    .frame(Frame::NONE)
                                    .margin(0.0),
                            );
                            changed=input.changed();
                            if edit.focus {
                                input.request_focus();
                                if let Some(mut state) = TextEdit::load_state(ctx, input.id) {
                                    state.cursor.set_char_range(Some(CCursorRange::two(
                                        CCursor::new(0),
                                        CCursor::new(edit.text.chars().count()),
                                    )));
                                    state.store(ctx, input.id);
                                }
                                edit.focus = false;
                                ctx.request_repaint();
                            }
                        });
                });
            ui.checkbox(&mut edit.repeat, crate::i18n::t("循环填入"));
            changed|=ui.checkbox(&mut edit.by_character, crate::i18n::t("逐字填入")).changed();
            if changed {edit.words=split_lyrics(&edit.text,edit.by_character);}
            ui.add_space(14.);
            (submit,cancel)=super::prompt::confirm_row(ui,!edit.words.is_empty(),false);
        });
    if modal.is_top_modal && !modal.any_popup_open {
        cancel |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    }
    if cancel {
        ctx.memory_mut(|m| m.surrender_focus(Id::new("fill-lyrics-text")));
        return;
    }
    if submit && !edit.words.is_empty() {
        app.preferences.repeat_lyrics=edit.repeat;
        app.preferences.split_lyric_characters=edit.by_character;
        let changed = app.editor.fill_lyrics(&edit.selection, &edit.words, edit.repeat);
        if changed>0 {app.status = crate::lformat!("已更新 {changed} 个音符的歌词");}
        ctx.memory_mut(|m| m.surrender_focus(Id::new("fill-lyrics-text")));
    } else {
        app.fill_lyrics = Some(edit);
    }
}
