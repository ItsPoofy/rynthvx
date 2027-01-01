use crate::{
    app::App,
    i18n::t,
    ui::{instruments, theme::*, voice_library},
};
use eframe::egui::*;

#[derive(Debug, Default, Clone, Copy, Hash, PartialEq, Eq)]
pub(super) enum Section {
    #[default]
    Voices,
    Instruments,
    Pronunciation,
    Transcription,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::Voices => t("Voices"),
            Self::Instruments => t("Instruments"),
            Self::Pronunciation => t("Language Packs"),
            Self::Transcription => t("Audio to Notes"),
        }
    }

    pub fn show(self, app: &mut App, ui: &mut Ui) {
        match self {
            Self::Voices => voice_library::settings(app, ui),
            Self::Instruments => instruments::settings(app, ui),
            Self::Pronunciation => super::dictionaries::show(app, ui),
            Self::Transcription => {
                super::widgets::section(ui, t("Audio to Notes"));
                super::model_field(ui, "audio2score.dnni", &mut app.preferences.audio_score_model);
            }
        }
    }
}

pub(super) fn header(app: &mut App, ui: &mut Ui) -> Section {
    let id = ui.make_persistent_id("resource-section");
    let mut active = ui.data(|d| d.get_temp::<Section>(id)).unwrap_or_default();
    if ui.available_width() >= 372. {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t("Resources"))
                    .font(FontId::new(15., FontFamily::Name("SectionTitle".into()))),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| manage(app, ui));
        });
    } else {
        manage(app, ui);
    }
    let tabs = [Section::Voices, Section::Instruments, Section::Pronunciation, Section::Transcription];
    let labels =
        tabs.map(|s| ui.painter().layout_no_wrap(s.title().into(), FontId::proportional(12.), TEXT()));
    let space = ui.available_width();
    if labels.iter().map(|l| l.size().x + 28.).sum::<f32>() <= space {
        let (rect, base) = ui.allocate_exact_size(vec2(space, 32.), Sense::hover());
        let mut x = rect.left();
        ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1., palette::tokens().divider));
        for (tab, text) in tabs.into_iter().zip(labels) {
            let r = Rect::from_min_size(pos2(x, rect.top()), vec2(text.size().x + 28., rect.height()));
            x = r.right();
            let res = ui.interact(r, base.id.with(tab), Sense::click());
            if res.clicked() {
                active = tab
            }
            let selected = active == tab;
            res.widget_info(|| {
                WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, tab.title())
            });
            if res.hovered() || res.has_focus() {
                ui.painter().rect_filled(r.shrink(1.), 3, BUTTON_HOVER());
            }
            if selected {
                ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(2., accent(ui)));
            }
            let at = r.center() - text.size() * 0.5;
            ui.painter().galley_with_override_text_color(at, text, if selected { TEXT() } else { MUTED() });
        }
    } else {
        ComboBox::from_id_salt("resource-category")
            .width(space)
            .selected_text(active.title())
            .icon(crate::ui::panels::controls::chevron)
            .show_ui(ui, |ui| {
                for tab in tabs {
                    ui.selectable_value(&mut active, tab, tab.title());
                }
            });
    }
    ui.data_mut(|d| d.insert_temp(id, active));
    active
}

fn manage(app: &mut App, ui: &mut Ui) {
    if ui.add(Button::new(t("Manage Resources")).min_size(vec2(0., 28.)).truncate()).clicked() {
        app.resources.all();
        app.settings = false;
    }
}
