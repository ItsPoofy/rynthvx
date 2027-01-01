use crate::i18n::t;
use crate::{app::App, model::Language, synthesis::voice::VoiceFamily};
use eframe::egui::{ComboBox, RichText, Ui};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Choice {
    #[default]
    Inherit,
    Native(String),
    Model(String),
}

impl Choice {
    pub(super) fn read(native: Option<&str>, model: Option<&str>) -> Self {
        if let Some(id) = model.filter(|id| !id.is_empty()) {
            Self::Model(id.to_owned())
        } else if let Some(id) = native.filter(|id| !id.is_empty()) {
            Self::Native(id.to_owned())
        } else {
            Self::Inherit
        }
    }

    pub(super) fn label(&self, app: &App, inherited: &str) -> String {
        match self {
            Self::Inherit => inherited.to_owned(),
            Self::Native(id) => Language::parse(id)
                .map_or_else(|| id.clone(), |lang| crate::i18n::t(lang.label()).to_owned()),
            Self::Model(id) => {
                let name =
                    app.synthesis.library.dictionary_model(id).map_or(id.as_str(), |row| row.label());
                format!("{name} (RNNI)")
            }
        }
    }
}

pub(super) enum Scope<'a> {
    Voice { default: &'a str, enabled: bool },
    Notes { inherited: Option<Choice> },
}

pub(super) fn show(
    ui: &mut Ui,
    app: &App,
    scope: Scope<'_>,
    choice: &mut Choice,
    mixed: bool,
    family: Option<VoiceFamily>,
    languages: &[Language],
) -> bool {
    let (key, default, effective) = match &scope {
        Scope::Voice { default, .. } => ("voice-language", *default, choice.clone()),
        Scope::Notes { inherited } => {
            let effective = if *choice == Choice::Inherit {
                inherited.as_ref().unwrap_or(choice).clone()
            } else {
                choice.clone()
            };
            ("note-language", t("继承歌声语言"), effective)
        }
    };
    let caption = if mixed {
        RichText::new(t("多个值")).italics()
    } else {
        RichText::new(effective.label(app, default))
    };
    let mut clicked = false;
    let reset = mixed || *choice != Choice::Inherit;
    let height = (ui.ctx().content_rect().height() * 0.7).clamp(108., 440.);
    ComboBox::from_id_salt(key)
        .icon(crate::ui::panels::controls::chevron)
        .width(ui.available_width()).height(height).truncate()
        .selected_text(caption).show_ui(ui, |ui| {
            ui.spacing_mut().item_spacing.y=2.;
            let mut row=|ui:&mut Ui,value:Choice,label:&str,active:bool|{
                if super::choice_row(ui,label,!mixed && active).clicked() {
                    *choice=value;
                    clicked=true;
                    ui.close();
                }
            };
            if let Scope::Voice{enabled,..}=&scope {
                ui.add_enabled_ui(*enabled,|ui|row(ui,Choice::Inherit,default,effective==Choice::Inherit));
            }
            for &lang in languages {
                let active=matches!(&effective,Choice::Native(id) if Language::parse(id)==Some(lang));
                row(ui,Choice::Native(lang.id().to_owned()),t(lang.label()),active);
            }
            if let Some(family)=family {
                let mut first=true;
                for model in app.synthesis.library.dictionary_models().filter(|r|r.supports(family,languages)) {
                    if first {ui.separator(); first=false;}
                    let active=matches!(&effective,Choice::Model(id) if app.synthesis.library.dictionary_model(id)
                        .is_some_and(|current|current.id==model.id));
                    row(ui,Choice::Model(model.id.clone()),&format!("{} (RNNI)",model.label()),active);
                }
            }
            if matches!(scope,Scope::Notes{..}) && (reset || effective==Choice::Inherit) {
                if !languages.is_empty(){ui.separator();}
                row(ui,Choice::Inherit,default,effective==Choice::Inherit);
            }
        });
    if (!mixed || clicked)
        && let Choice::Model(id) = if clicked { &*choice } else { &effective }
        && let Some(family) = family
    {
        if family.is_standard() {
            ui.weak(crate::i18n::t("RNNI pronunciation is unavailable for this voice."));
        } else if let Some(model) = app.synthesis.library.dictionary_model(id) {
            if !model.has_target() {
                ui.weak(t("No matching clf-data2 target dictionary"));
            } else if !model.supports(family, languages) {
                let missing: Vec<_> = model
                    .required_languages()
                    .filter(|lang| !languages.contains(lang))
                    .map(|lang| crate::i18n::t(lang.label()))
                    .collect();
                ui.weak(format!("{} · {}", crate::i18n::t("Missing voice languages"), missing.join(" · ")));
            }
        } else if !app.synthesis.library.scanning_dictionaries() {
            ui.weak(crate::i18n::t("Pronunciation model unavailable. Check its path in Resources."));
        }
    }
    clicked
}
