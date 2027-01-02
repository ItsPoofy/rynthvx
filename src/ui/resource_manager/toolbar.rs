mod filters;
use super::{ERROR, INK, Panel, QUIET, Scope, child};
use crate::{
    app::App,
    i18n::t,
    ui::{
        icons::{Icon, IconButton},
        theme::*,
    },
};
use eframe::egui::*;
pub(super) use filters::Filters;

impl Scope {
    fn title(self, invalid: usize) -> String {
        match self {
            Scope::All => t("全部").into(),
            Scope::Voices => t("Voices").into(),
            Scope::Instruments => t("Instruments").into(),
            Scope::Invalid => format!("{}  {invalid}", t("Invalid")),
        }
    }
}

pub(super) fn header(
    ui: &mut Ui,
    state: &mut Panel,
    invalid: usize,
    close: &mut bool,
    open_settings: &mut bool,
) -> f32 {
    let (bar, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), super::HEADER_HEIGHT),
        Sense::hover(),
    );
    let mut x = bar.left() + 16.;
    if bar.width() >= 480. {
        Icon::Brand.paint(
            ui,
            Rect::from_center_size(pos2(x + 11., bar.center().y), Vec2::splat(22.)),
            INK,
        );
        x += 30.;
        if bar.width() >= 730. {
            let title = |x: f32, text: &str, font: FontId, color: Color32| {
                let label = ui.painter().layout_no_wrap(text.to_owned(), font, color);
                let y = (bar.center().y - label.mesh_bounds.center().y).round();
                let right = x + label.size().x;
                ui.painter().galley(pos2(x, y), label, color);
                right
            };
            x = title(
                x,
                "RynthVX",
                FontId::new(18., section_title_font().family),
                INK,
            ) + 8.;
            if bar.width() >= 1000. {
                x = title(x, t("Product Manager"), FontId::proportional(13.), QUIET) + 16.;
            } else {
                x += 16.;
            }
        }
    }
    let mut tools = child(
        ui,
        Rect::from_center_size(bar.right_center() - vec2(43., 0.), vec2(54., 24.)),
        "resource-tools",
    );
    tools.spacing_mut().item_spacing.x = 6.;
    tools.horizontal_centered(|ui| {
        if ui
            .add(
                IconButton::new(Icon::Settings, t("资源目录设置"))
                    .size(Vec2::splat(24.))
                    .icon_size(16.),
            )
            .clicked()
        {
            *open_settings = true;
        }
        *close = ui
            .add(
                IconButton::new(Icon::Close, t("Close"))
                    .size(Vec2::splat(24.))
                    .icon_size(13.),
            )
            .clicked();
    });
    let mut scopes = vec![Scope::All, Scope::Voices, Scope::Instruments];
    if invalid > 0 || state.scope == Scope::Invalid {
        scopes.push(Scope::Invalid);
    }
    let before = state.scope;
    let width = bar.right() - x - 80.;
    let tabs: Vec<_> = scopes
        .into_iter()
        .map(|scope| {
            let color = if scope == Scope::Invalid {
                ERROR
            } else if state.scope == scope {
                INK
            } else {
                QUIET
            };
            let label =
                ui.painter()
                    .layout_no_wrap(scope.title(invalid), FontId::proportional(15.), color);
            (scope, label)
        })
        .collect();
    if tabs.iter().map(|(_, g)| g.size().x + 30.).sum::<f32>() <= width {
        for (scope, label) in tabs {
            let r =
                Rect::from_min_size(pos2(x, bar.top()), vec2(label.size().x + 30., bar.height()));
            let response = ui
                .interact(
                    r,
                    ui.make_persistent_id(("library-tab", scope as u8)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label.text()));
            if response.clicked() {
                state.scope = scope;
            }
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(r, 0, Color32::from_white_alpha(8));
            }
            ui.painter().galley(
                r.center() - vec2(label.size().x * 0.5, label.mesh_bounds.center().y),
                label,
                INK,
            );
            if scope == state.scope {
                ui.painter()
                    .hline(r.x_range(), r.bottom() - 1., Stroke::new(2., QUIET));
            }
            x = r.right();
        }
    } else {
        let mut list = child(
            ui,
            Rect::from_center_size(pos2(x + width / 2., bar.center().y), vec2(width, 28.)),
            "short-tabs",
        );
        list.spacing_mut().interact_size.y = 28.;
        dropdown("scope")
            .truncate()
            .width(width)
            .selected_text(state.scope.title(invalid))
            .show_ui(&mut list, |ui| {
                for (scope, _) in tabs {
                    ui.selectable_value(&mut state.scope, scope, scope.title(invalid));
                }
            });
    }
    if before != state.scope {
        state.filters = Default::default();
        state.reset_scroll = true;
        state.expanded = None;
    }
    ui.painter().hline(
        bar.x_range(),
        bar.bottom(),
        Stroke::new(1., Color32::from_gray(18)),
    );
    bar.bottom()
}

pub(super) fn show(app: &mut App, ui: &mut Ui, state: &mut Panel) {
    let width = ui.available_width();
    let wide = width >= 670.;
    ui.scope(|ui| {
        super::presentation::toolbar_style(ui);
        ui.spacing_mut().item_spacing = vec2(10., 10.);
        let searching = match state.scope {
            Scope::Voices => t("Search Voices"),
            Scope::Instruments => t("Search Instruments"),
            _ => t("Search resources"),
        };
        if wide {
            ui.allocate_ui_with_layout(
                vec2(width, 36.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    search(ui, state, (width - 350.).clamp(180., 350.), searching);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        tools(app, ui, state)
                    });
                },
            );
        } else {
            search(ui, state, width, searching);
            ui.add_space(10.);
            ui.horizontal_wrapped(|ui| tools(app, ui, state));
        }
    });
    if state.filtering {
        ui.add_space(22.);
        filters::show(app, ui, state);
    }
}

fn search(ui: &mut Ui, state: &mut Panel, width: f32, hint: &'static str) {
    let before = state.query.clone();
    super::presentation::search(ui, &mut state.query, width, hint);
    state.reset_scroll |= state.query != before;
}

fn tools(app: &mut App, ui: &mut Ui, state: &mut Panel) {
    let reverse = ui.layout().main_dir() == Direction::RightToLeft;
    if reverse {
        filter(ui, state);
    } else {
        refresh(app, ui, state);
    }
    let before = state.sort;
    super::sorting(ui, &mut state.sort);
    state.reset_scroll |= before != state.sort;
    if reverse {
        refresh(app, ui, state);
    } else {
        filter(ui, state);
    }
}

fn filter(ui: &mut Ui, state: &mut Panel) {
    let active = state.filtering || state.filters.active();
    if super::filter_button(ui, t("Filter"), active).clicked() {
        state.filtering = !state.filtering;
    }
}

fn refresh(app: &mut App, ui: &mut Ui, state: &Panel) {
    let voice = state.scope != Scope::Instruments;
    let inst = state.scope != Scope::Voices;
    if voice && app.synthesis.library.is_scanning()
        || inst && app.synthesis.instruments.is_scanning()
    {
        ui.spinner();
    } else if ui
        .add(
            Button::new(t("Refresh"))
                .min_size(vec2(52., 36.))
                .corner_radius(4),
        )
        .clicked()
    {
        if voice {
            app.synthesis.rescan_voices();
        }
        if inst {
            app.synthesis.rescan_instruments();
        }
    }
}
