mod filters;
use super::{CARD, ERROR, INK, Panel, QUIET, Scope, child};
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

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Sort {
    #[default]
    Default,
    Name,
    NameReverse,
    Version,
}

impl Sort {
    fn label(self) -> &'static str {
        t(match self {
            Self::Default => "默认",
            Self::Name => "名称 A–Z",
            Self::NameReverse => "名称 Z–A",
            Self::Version => "版本最新",
        })
    }
}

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

pub(super) fn header(ui: &mut Ui, state: &mut Panel, invalid: usize, close: &mut bool) -> f32 {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 66.), Sense::hover());
    let mut x = bar.left() + 18.;
    if bar.width() >= 480. {
        Icon::Brand.paint(ui, Rect::from_center_size(pos2(x + 13., bar.center().y), Vec2::splat(26.)), INK);
        x += 34.;
        if bar.width() >= 730. {
            let name = ui.painter().text(
                pos2(x, bar.center().y),
                Align2::LEFT_CENTER,
                "RynthV",
                FontId::new(18., section_title_font().family),
                INK,
            );
            x = name.right() + 28.;
        }
    }
    let mut tools = child(
        ui,
        Rect::from_center_size(bar.right_center() - vec2(49., 0.), vec2(82., 34.)),
        "resource-tools",
    );
    tools.spacing_mut().item_spacing.x = 6.;
    tools.horizontal(|ui| {
        if ui
            .add(
                IconButton::new(Icon::Settings, t("资源目录设置"))
                    .size(Vec2::splat(34.))
                    .selected(state.settings)
                    .icon_size(18.),
            )
            .clicked()
        {
            state.settings = !state.settings;
        }
        *close = ui
            .add(IconButton::new(Icon::Close, t("Close")).size(Vec2::splat(34.)).icon_size(14.))
            .clicked();
    });
    let mut scopes = vec![Scope::All, Scope::Voices, Scope::Instruments];
    if invalid > 0 || state.scope == Scope::Invalid {
        scopes.push(Scope::Invalid);
    }
    let before = state.scope;
    let width = bar.right() - x - 96.;
    let tabs: Vec<_> = scopes
        .into_iter()
        .map(|scope| {
            let color = if scope == Scope::Invalid {
                ERROR
            } else if state.scope == scope && !state.settings {
                INK
            } else {
                QUIET
            };
            let label = ui.painter().layout_no_wrap(scope.title(invalid), FontId::proportional(15.), color);
            (scope, label)
        })
        .collect();
    if tabs.iter().map(|(_, g)| g.size().x + 30.).sum::<f32>() <= width {
        for (scope, label) in tabs {
            let r = Rect::from_min_size(pos2(x, bar.top()), vec2(label.size().x + 30., bar.height()));
            let response =
                ui.interact(r, ui.make_persistent_id(("library-tab", scope as u8)), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label.text()));
            if response.clicked() {
                state.scope = scope;
                state.settings = false;
            }
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(r, 0, Color32::from_white_alpha(8));
            }
            ui.painter().galley(r.center() - label.size() * 0.5, label, INK);
            if scope == state.scope && !state.settings {
                ui.painter().hline(r.x_range(), r.bottom() - 1., Stroke::new(2., QUIET));
            }
            x = r.right();
        }
    } else {
        let mut list = child(
            ui,
            Rect::from_center_size(pos2(x + width / 2., bar.center().y), vec2(width, 32.)),
            "short-tabs",
        );
        list.spacing_mut().interact_size.y = 32.;
        ComboBox::from_id_salt("scope").width(width).selected_text(state.scope.title(invalid)).show_ui(
            &mut list,
            |ui| {
                for (scope, _) in tabs {
                    if ui.selectable_value(&mut state.scope, scope, scope.title(invalid)).clicked() {
                        state.settings = false;
                    }
                }
            },
        );
    }
    if before != state.scope {
        state.filters = Default::default();
        state.reset_scroll = true;
        state.expanded = None;
    }
    ui.painter().hline(bar.x_range(), bar.bottom(), Stroke::new(1., Color32::from_gray(18)));
    bar.bottom()
}

pub(super) fn show(app: &mut App, ui: &mut Ui, state: &mut Panel) {
    let width = ui.available_width();
    let wide = width >= 626.;
    let searching = match state.scope {
        Scope::Voices => t("搜索歌声"),
        Scope::Instruments => t("Search Instruments"),
        _ => t("Search resources"),
    };
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 36.;
        ui.spacing_mut().item_spacing = vec2(12., 10.);
        ui.visuals_mut().widgets.inactive.weak_bg_fill = CARD;
        ui.visuals_mut().widgets.inactive.bg_fill = CARD;
        ui.visuals_mut().widgets.inactive.corner_radius = CornerRadius::same(12);
        let search_width = if wide { (width - 422.).clamp(188., 245.) } else { width };
        if wide {
            ui.horizontal(|ui| {
                search(ui, state, search_width, searching);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| tools(app, ui, state));
            });
        } else {
            search(ui, state, search_width, searching);
            ui.horizontal_wrapped(|ui| tools(app, ui, state));
        }
    });
    if state.filtering {
        ui.add_space(22.);
        filters::show(app, ui, state);
    }
}

fn search(ui: &mut Ui, state: &mut Panel, width: f32, hint: &'static str) {
    let (r, _) = ui.allocate_exact_size(vec2(width, 40.), Sense::hover());
    let clear = !state.query.is_empty();
    ui.painter().rect_filled(r, 5, Color32::from_gray(43));
    Icon::Magnifier.paint(
        ui,
        Rect::from_center_size(r.left_center() + vec2(20., 0.), Vec2::splat(16.)),
        QUIET,
    );
    let field = Rect::from_min_max(r.min + vec2(34., 0.), r.max - vec2(if clear { 34. } else { 8. }, 0.));
    let mut input = child(ui, field, "library-search");
    let response = input.add_sized(
        field.size(),
        TextEdit::singleline(&mut state.query)
            .hint_text(hint)
            .font(FontId::proportional(15.))
            .frame(Frame::NONE)
            .vertical_align(Align::Center),
    );
    if response.changed() {
        state.reset_scroll = true;
    }
    if state.history.is_none() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
        ui.scroll_to_rect(r, Some(Align::Min));
        response.request_focus();
    }
    if response.has_focus() {
        ui.painter().rect_stroke(r, 5, Stroke::new(1., QUIET), StrokeKind::Inside);
    }
    if clear {
        let mut right = child(
            ui,
            Rect::from_center_size(r.right_center() - vec2(18., 0.), Vec2::splat(26.)),
            "clear-library-query",
        );
        if right
            .add(IconButton::new(Icon::ClearSearch, t("清除搜索")).size(Vec2::splat(26.)).icon_size(12.))
            .clicked()
        {
            state.query.clear();
            state.reset_scroll = true;
            response.request_focus();
        }
    }
}

fn tools(app: &mut App, ui: &mut Ui, state: &mut Panel) {
    let width = ui.available_width();
    let active = state.filtering || state.filters.active();
    let size = vec2(if width >= 290. { 140. } else { 108. }, 36.);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t("筛选")));
    let ink = if active { accent(ui) } else { QUIET };
    ui.painter().rect_filled(
        rect,
        12,
        if response.hovered() || response.has_focus() { BUTTON_HOVER() } else { CARD },
    );
    let label = ui.painter().layout_no_wrap(t("筛选").into(), FontId::proportional(14.), ink);
    let start = rect.center() - vec2(((label.size().x + 32.).min(size.x - 14.)) / 2., 0.);
    Icon::ManagerFilter.paint(ui, Rect::from_center_size(start + vec2(12., 0.), Vec2::splat(24.)), ink);
    ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).galley(
        start + vec2(32., -label.size().y / 2.),
        label,
        ink,
    );
    if response.clicked() {
        state.filtering = !state.filtering;
    }
    let before = state.sort;
    ComboBox::from_id_salt("resource-sort")
        .icon(|ui, r, v, _| Icon::SortChevron.paint(ui, r, v.fg_stroke.color))
        .width(if width >= 300. { 130. } else { 100. })
        .selected_text(state.sort.label())
        .show_ui(ui, |ui| {
            for option in [Sort::Default, Sort::Name, Sort::NameReverse, Sort::Version] {
                ui.selectable_value(&mut state.sort, option, option.label());
            }
        })
        .response
        .on_hover_text(t("排序方式"));
    if before != state.sort {
        state.reset_scroll = true;
    }
    let voice = state.scope != Scope::Instruments;
    let inst = state.scope != Scope::Voices;
    if voice && app.synthesis.library.is_scanning() || inst && app.synthesis.instruments.is_scanning() {
        ui.spinner();
    } else if ui
        .add(IconButton::new(Icon::Reset, t("重新扫描")).size(Vec2::splat(34.)).icon_size(16.))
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
