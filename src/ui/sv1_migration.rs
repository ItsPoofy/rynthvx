use crate::{
    i18n::t,
    ui::{prompt, theme},
};
use eframe::egui::*;
use rynthv::storage::sv1_migration::Sv1MigrationOptions;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ConversionAction {
    Cancel,
    ImportWithoutChanges,
    ApplyChanges,
}

pub fn dialog(ctx: &Context, options: &mut Sv1MigrationOptions) -> Option<ConversionAction> {
    let instrument = theme::palette::tokens().instrument;
    let modal = Modal::new(Id::new("sv1-project-conversion"))
        .frame(prompt::modal_frame(instrument).inner_margin(24))
        .show(ctx, |ui| {
            let width = if instrument { 312. } else { 372. };
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.;
            ui.label(RichText::new(t("Project Conversion")).font(FontId::new(17., theme::section_title_font().family)));
            ui.add_space(16.);
            let message = t("This project was created in version 1. Some settings may work differently.");
            ui.add(Label::new(RichText::new(message).size(12.).color(theme::MUTED())).wrap());
            ui.add_space(18.);
            ui.label(RichText::new(t("Choose which changes to apply:")).size(12.));
            ui.add_space(12.);
            let mut rows = vec![
                (&mut options.convert_manual_mode, t("Convert Manual mode to Rigid/Stable mode")),
                (&mut options.convert_manual_pitch, t("Convert Manual mode pitch into Control Points")),
                (&mut options.convert_pitch_deviation, t("Convert Pitch Deviation into Control Curves")),
                (&mut options.reset_ai_retakes, t("Reset AI Retakes")),
            ];
            if !instrument {
                rows.extend([
                    (&mut options.remap_tension, t("Remap Tension parameters")),
                    (&mut options.reset_phoneme_strength, t("Reset Phoneme Strength")),
                ]);
            }
            for (value, caption) in rows {
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 30.;
                    ui.spacing_mut().icon_width = 14.;
                    ui.spacing_mut().icon_spacing = 5.;
                    ui.checkbox(value, RichText::new(caption).size(12.));
                });
            }
            ui.add_space(if instrument { 24. } else { 31. });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.;
                let ink = if instrument { theme::TEXT() } else { theme::CANVAS() };
                let apply = Button::new(RichText::new(t("Apply Changes").to_uppercase()).size(13.).color(ink)).corner_radius(4);
                let apply = prompt::action_button(ui, apply, vec2(if instrument {152.} else {120.}, 32.), true, prompt::modal_accent(ui, instrument)).clicked();
                let keep = Button::new(RichText::new(t("Import Without Changes").to_uppercase()).size(13.)).corner_radius(4);
                let keep = prompt::action_button(ui, keep, vec2(if instrument {152.} else {200.}, 32.), true, prompt::modal_button(instrument)).clicked();
                if apply {
                    if instrument {
                        options.remap_tension = false;
                        options.reset_phoneme_strength = false;
                    }
                    Some(ConversionAction::ApplyChanges)
                }
                else if keep { Some(ConversionAction::ImportWithoutChanges) }
                else { None }
            }).inner
        });
    if modal.inner.is_some() || !modal.is_top_modal || modal.any_popup_open {
        return modal.inner;
    }
    ctx.input_mut(|input| {
        if input.consume_key(Modifiers::NONE, Key::Escape) {
            Some(ConversionAction::Cancel)
        } else if input.consume_key(Modifiers::NONE, Key::Enter) {
            if instrument {
                options.remap_tension = false;
                options.reset_phoneme_strength = false;
            }
            Some(ConversionAction::ApplyChanges)
        } else {
            None
        }
    })
}
