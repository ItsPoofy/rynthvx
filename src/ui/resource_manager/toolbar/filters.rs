use super::super::{
    CARD, Panel, QUIET, Scope,
    catalog::{Generation, Item},
    voice_library,
};
use crate::{
    app::App,
    i18n::t,
    ui::{prompt, theme::*},
};
use eframe::egui::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Ord, PartialOrd, Eq, PartialEq)]
enum Field {
    Type,
    Language,
    Genre,
    Category,
    Room,
    Vendor,
    Status,
}

impl Field {
    fn label(self) -> &'static str {
        t(match self {
            Self::Type => "Type",
            Self::Language => "Language",
            Self::Genre => "Genre",
            Self::Vendor => "厂商",
            Self::Category => "Instrument",
            Self::Room => "Room",
            Self::Status => "Status",
        })
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(in crate::ui::resource_manager) struct Filters(BTreeMap<Field, String>);

impl Filters {
    pub fn active(&self) -> bool {
        !self.0.is_empty()
    }

    pub fn includes(&self, item: Item<'_>) -> bool {
        self.0.iter().all(|(&field, value)| {
            let mut found = false;
            visit(item, |f, s| found |= f == field && s == value);
            found
        })
    }
}

fn visit<'a>(item: Item<'a>, mut emit: impl FnMut(Field, &'a str)) {
    emit(Field::Type, item.family());
    emit(Field::Vendor, item.vendor());
    emit(Field::Status, t(if item.complete() { "可加载" } else { "处理问题" }));
    match item {
        Item::Voice(e) => {
            for lang in &e.languages {
                emit(Field::Language, voice_library::language_name(lang));
            }
            for genre in &e.genres {
                emit(Field::Genre, t(genre));
            }
        }
        Item::Instrument(e) => {
            if let Some(category) = e.category.as_deref() {
                emit(Field::Category, t(category));
            }
            if let Some(name) = e.room.as_deref() {
                emit(Field::Room, name);
            }
        }
        Item::Unavailable(_) => {}
    }
}

#[derive(Clone)]
struct Options {
    generation: Generation,
    scope: Scope,
    values: Arc<BTreeMap<Field, BTreeSet<String>>>,
}

fn options(app: &App, ui: &Ui, state: &Panel) -> Arc<BTreeMap<Field, BTreeSet<String>>> {
    let id = ui.make_persistent_id("resource-filter-options");
    let generation = Generation::current(app);
    if let Some(cached) = ui.data(|data| data.get_temp::<Options>(id))
        && cached.generation == generation
        && cached.scope == state.scope
    {
        return cached.values;
    }
    let mut values = BTreeMap::<Field, BTreeSet<&str>>::new();
    for (_, item) in state.index.items(app, state.scope) {
        visit(item, |field, value| {
            if !value.is_empty() {
                values.entry(field).or_default().insert(value);
            }
        });
    }
    let values = Arc::new(
        values
            .into_iter()
            .map(|(field, names)| (field, names.into_iter().map(str::to_owned).collect::<BTreeSet<_>>()))
            .collect::<BTreeMap<_, _>>(),
    );
    ui.data_mut(|data| {
        data.insert_temp(id, Options { generation, scope: state.scope, values: Arc::clone(&values) })
    });
    values
}

pub(super) fn show(app: &App, ui: &mut Ui, state: &mut Panel) {
    let values = options(app, ui, state);
    let fields = values
        .iter()
        .map(|(&field, set)| (field, set))
        .filter(|(field, set)| {
            state.filters.0.contains_key(field)
                || match field {
                    Field::Type => state.scope != Scope::Instruments,
                    Field::Status | Field::Vendor => set.len() > 1,
                    _ => !set.is_empty(),
                }
        })
        .collect::<Vec<_>>();
    Frame::new().fill(CARD).corner_radius(8).inner_margin(20).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(22., 16.);
        let count = if ui.available_width() >= 650. && fields.len() != 4 {
            3
        } else if ui.available_width() >= 355. {
            2
        } else {
            1
        };
        for row in fields.chunks(count) {
            ui.columns(row.len(), |cols| {
                for (ui, (field, options)) in cols.iter_mut().zip(row) {
                    ui.spacing_mut().item_spacing.y = 5.;
                    ui.spacing_mut().interact_size.y = 30.;
                    ui.label(RichText::new(field.label()).size(12.).color(QUIET));
                    let current = state.filters.0.get(field).map(String::as_str).unwrap_or_default();
                    let mut next = current;
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = CARD;
                    ui.visuals_mut().widgets.inactive.bg_fill = CARD;
                    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                    ui.spacing_mut().button_padding.x = 2.;
                    let field_box = ComboBox::from_id_salt(ui.id().with((*field as u8, "criterion")))
                        .width(ui.available_width())
                        .icon(crate::ui::panels::controls::chevron)
                        .truncate()
                        .selected_text(if current.is_empty() { t("全部") } else { current })
                        .show_ui(ui, |ui| {
                            ui.spacing_mut().button_padding.x = 6.;
                            ui.selectable_value(&mut next, "", t("全部"));
                            for option in options.iter() {
                                ui.selectable_value(&mut next, option.as_str(), option.as_str());
                            }
                        })
                        .response;
                    let line = if field_box.has_focus() || field_box.hovered() {
                        accent(ui)
                    } else {
                        Color32::from_gray(78)
                    };
                    ui.painter().hline(
                        field_box.rect.x_range(),
                        field_box.rect.bottom(),
                        Stroke::new(1., line),
                    );
                    if next != current {
                        if next.is_empty() {
                            state.filters.0.remove(field);
                        } else {
                            state.filters.0.insert(*field, next.to_owned());
                        }
                        state.reset_scroll = true;
                    }
                }
            });
        }
        ui.vertical_centered(|ui| {
            let ink = if state.filters.active() { accent(ui) } else { QUIET };
            let reset = Button::new(RichText::new(t("Reset filters")).color(ink))
                .stroke(Stroke::new(1., ink))
                .corner_radius(12);
            if prompt::action_button(
                ui,
                reset,
                vec2(ui.available_width().min(172.), 36.),
                state.filters.active(),
                CARD,
            )
            .clicked()
            {
                state.filters = Default::default();
                state.reset_scroll = true;
            }
        });
    });
}
