use crate::{model::PronunciationDictionary, ui::theme::*};
use eframe::egui::*;
use egui_extras::{Column, TableBuilder};

pub(super) fn show(
    ui: &mut Ui,
    dictionary: Option<&PronunciationDictionary>,
    selected: &str,
    height: f32,
) -> Option<String> {
    let mut clicked = None;
    Frame::new()
        .fill(BACKGROUND())
        .inner_margin(8)
        .show(ui, |ui| {
            let count = dictionary.map_or(0, |dict| dict.entries.len());
            let mut entries = dictionary.into_iter().flat_map(|dict| dict.entries.iter());
            let mut next = 0;
            TableBuilder::new(ui)
                .id_salt("dictionary-entries")
                .auto_shrink([false, false])
                .min_scrolled_height(0.0)
                .max_scroll_height((height - 40.0).max(0.0))
                .column(Column::remainder().clip(true))
                .column(Column::remainder().clip(true))
                .column(Column::remainder().clip(true))
                .header(24.0, |mut row| {
                    for label in ["Word", "Pronun.", "Phoneset"] {
                        row.col(|ui| {
                            ui.add(
                                Label::new(RichText::new(crate::i18n::t(label)).color(MUTED()))
                                    .truncate(),
                            );
                        });
                    }
                })
                .body(|body| {
                    body.rows(26.0, count, |mut row| {
                        let Some((word, phones)) = entries.nth(row.index() - next) else {
                            return;
                        };
                        next = row.index() + 1;
                        row.col(|ui| {
                            if ui
                                .add(
                                    Button::selectable(selected == word, word)
                                        .wrap_mode(TextWrapMode::Truncate),
                                )
                                .clicked()
                            {
                                clicked = Some(word.clone());
                            }
                        });
                        row.col(|ui| {
                            if ui
                                .add(Label::new(crate::ui::phoneme_text::display(phones).as_ref()).truncate().selectable(false).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(crate::ui::phoneme_text::display(phones).as_ref())
                                .clicked()
                            {
                                clicked = Some(word.clone());
                            }
                        });
                        row.col(|ui| {
                            let label = if dictionary
                                .is_some_and(|dictionary| dictionary.xsampa_entries.contains(word))
                            {
                                "X-SAMPA"
                            } else {
                                ""
                            };
                            ui.add(Label::new(RichText::new(label).color(MUTED())).truncate());
                        });
                    });
                });
        });
    clicked
}
