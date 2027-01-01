mod appearance;
mod articulation_shortcuts;
mod dictionaries;
mod experiments;
mod override_controls;
mod pages;
mod paste;
mod preferences;
mod recording;
mod resources;
mod scrolling;
mod shortcuts;
mod vocoder;
mod waveform;
mod widgets;
pub(crate) use widgets::toggle;

use crate::{
    app::App,
    ui::{
        child,
        icons::{Icon, IconButton},
        theme::*,
    },
};
use eframe::egui::*;
pub(crate) use paste::PendingPaste;
pub use preferences::Preferences;
pub(crate) use scrolling::{Motion, Navigation};

pub(super) use override_controls::model_field;

use crate::ui::theme::palette::tokens;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Page {
    #[default]
    General,
    Appearance,
    Audio,
    Editing,
    Recording,
    Rendering,
    Shortcuts,
    Experiments,
    Resources,
}

impl Page {
    const ALL: [Self; 9] = [
        Self::General,
        Self::Audio,
        Self::Editing,
        Self::Recording,
        Self::Rendering,
        Self::Shortcuts,
        Self::Appearance,
        Self::Experiments,
        Self::Resources,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Resources => crate::i18n::t("Resources"),
            Self::General => crate::i18n::t("常规"),
            Self::Appearance => crate::i18n::t("外观"),
            Self::Audio => crate::i18n::t("音频与 MIDI"),
            Self::Editing => crate::i18n::t("编辑器"),
            Self::Recording => crate::i18n::t("Realtime Input"),
            Self::Rendering => crate::i18n::t("Rendering"),
            Self::Experiments => crate::i18n::t("实验功能"),
            Self::Shortcuts => crate::i18n::t("快捷键"),
        }
    }
}

pub fn show(app: &mut App, ctx: &Context) {
    let id = Id::new("settings-page");
    let mut page = ctx.data_mut(|data| data.get_temp::<Page>(id).unwrap_or_default());
    let previous_page = page;
    let canvas = ctx.content_rect();
    let size = (canvas.size() - vec2(16.0, 16.0)).max(vec2(1.0, 1.0)).min(vec2(808.0, 650.0));
    let compact = size.x < 520.0;
    let travel = ((canvas.size() - size) * 0.5).max(Vec2::ZERO);
    let position = Id::new("settings-position");
    let mut offset = ctx.data(|d| d.get_temp::<Vec2>(position)).unwrap_or_default().clamp(-travel, travel);
    let before = app.preferences.clone();
    let mut close = false;
    let dialog = Id::new("settings");
    let modal = Modal::new(dialog)
        .area(Modal::default_area(dialog).anchor(Align2::CENTER_CENTER, offset))
        .backdrop_color(BACKGROUND().gamma_multiply(0.6))
        .frame(Frame::NONE.fill(widgets::surface()).corner_radius(4))
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().rect_stroke(rect, 4, Stroke::new(1.0, tokens().divider), StrokeKind::Inside);
            let header = Rect::from_min_size(rect.min, vec2(rect.width(), 53.0));
            let drag_rect = Rect::from_min_max(header.min, header.max - vec2(46.0, 0.0));
            let drag = ui.interact(drag_rect, position.with("drag"), Sense::drag());
            if drag.dragged() {
                offset = (offset + drag.drag_delta()).clamp(-travel, travel);
                ctx.data_mut(|d| d.insert_temp(position, offset));
            }
            let mut title = child(ui, header.shrink2(vec2(18.0, 10.0)), "settings-title");
            title.spacing_mut().interact_size.y = 30.0;
            title.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                Icon::SettingsTitle.paint(ui, icon, ICON_TOOL());
                ui.label(RichText::new(crate::i18n::t("设置")).font(section_title_font()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    close = ui
                        .add(
                            IconButton::new(Icon::Close, crate::i18n::t("关闭设置"))
                                .size(Vec2::splat(24.0))
                                .icon_size(13.0),
                        )
                        .clicked();
                });
            });
            ui.painter().hline(header.x_range(), header.bottom(), Stroke::new(1.0, tokens().panel));
            let content_rect = if compact {
                let top = Rect::from_min_max(
                    header.left_bottom() + vec2(12.0, 8.0),
                    pos2(rect.right() - 12.0, header.bottom() + 40.0),
                );
                let mut tabs = child(ui, top, "settings-page-selector");
                ComboBox::from_id_salt("page")
                    .width(top.width())
                    .icon(crate::ui::panels::controls::chevron)
                    .selected_text(page.label())
                    .show_ui(&mut tabs, |ui| {
                        for candidate in Page::ALL {
                            ui.selectable_value(&mut page, candidate, candidate.label());
                        }
                    });
                Rect::from_min_max(pos2(rect.left() + 12.0, top.bottom() + 8.0), rect.max - vec2(0.0, 8.0))
            } else {
                let base = if size.x >= 680.0 { 192.0 } else { 152.0 };
                let preferred = Page::ALL
                    .iter()
                    .map(|p| {
                        ui.painter()
                            .layout_no_wrap(p.label().to_owned(), section_title_font(), TEXT())
                            .size()
                            .x
                            + 74.
                    })
                    .fold(base, f32::max);
                let split = rect.left() + preferred.min((size.x - 396.).clamp(base, 256.));
                let nav_rect = Rect::from_min_max(
                    rect.min + vec2(14.0, 69.5),
                    pos2(split - 16.0, rect.bottom() - 8.0),
                );
                let mut nav = child(ui, nav_rect, "settings-navigation");
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .id_salt("settings-navigation-scroll")
                    .show(&mut nav, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        for candidate in Page::ALL {
                            if navigation(ui, candidate, page == candidate).clicked() {
                                page = candidate;
                            }
                        }
                    });
                ui.painter().vline(
                    split,
                    header.bottom() + 7.0..=rect.bottom() - 8.0,
                    Stroke::new(0.5, tokens().divider),
                );
                Rect::from_min_max(pos2(split + 20.0, header.bottom() + 17.0), rect.max - vec2(0.0, 12.0))
            };
            if !content_rect.is_positive() {
                return;
            }
            let mut content = child(ui, content_rect, ("settings-content", page));
            let scroll = &mut content.spacing_mut().scroll;
            scroll.floating = false;
            scroll.bar_width = 4.;
            scroll.bar_inner_margin = 8.;
            scroll.bar_outer_margin = 8.;
            let page_width = (content_rect.width() - 20.).max(1.);
            content.spacing_mut().item_spacing.y = 8.0;
            content.spacing_mut().interact_size.y = 28.0;
            content.visuals_mut().widgets.inactive.bg_fill = widgets::field_color();
            content.visuals_mut().widgets.inactive.weak_bg_fill = widgets::field_color();
            content.visuals_mut().widgets.inactive.corner_radius = CornerRadius::same(4);
            let section = (page == Page::Resources).then(|| {
                let header_rect = Rect::from_min_size(content_rect.min, vec2(page_width, content_rect.height()));
                let mut header = child(&mut content, header_rect, "settings-resources-header");
                let section = resources::header(app, &mut header);
                content.advance_cursor_after_rect(header.min_rect());
                section
            });
            ScrollArea::vertical()
                .id_salt(("settings-page-scroll", page, section))
                .auto_shrink([false, false])
                .show(&mut content, |ui| {
                    ui.set_width(ui.available_width().min(page_width));
                    if !compact && section.is_none() {
                        let (heading, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
                        ui.painter().text(
                            heading.left_center(),
                            Align2::LEFT_CENTER,
                            page.label(),
                            FontId::new(15.0, FontFamily::Name("SectionTitle".into())),
                            TEXT(),
                        );
                        ui.add_space(2.0);
                    }
                    match page {
                        Page::Resources => section.unwrap_or_default().show(app, ui),
                        Page::General => pages::general(app, ui),
                        Page::Appearance => appearance::show(ui, &mut app.preferences),
                        Page::Audio => pages::audio(app, ui),
                        Page::Editing => pages::editing(app, ui),
                        Page::Recording => recording::show(app, ui),
                        Page::Rendering => pages::rendering(app, ui),
                        Page::Experiments => experiments::show(app, ui),
                        Page::Shortcuts => shortcuts::show(app, ui),
                    }
                });
        });
    ctx.data_mut(|data| data.insert_temp(id, page));
    if app.preferences != before {
        app.preferences.apply(ctx);
    }
    if close
        || (modal.is_top_modal
            && !modal.any_popup_open
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
    {
        app.settings = false;
    }
    if !app.settings || page != previous_page {
        articulation_shortcuts::cancel(ctx);
    }
}

fn navigation(ui: &mut Ui, page: Page, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    if selected || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 4, if selected { BUTTON_ACTIVE() } else { BUTTON() });
    }
    let icon = Rect::from_center_size(rect.left_center() + vec2(20.0, 0.0), Vec2::splat(18.0));
    let glyph = match page {
        Page::Resources => Icon::Cloud,
        Page::Experiments => Icon::Settings,
        Page::Appearance => Icon::PitchDraw,
        Page::General => Icon::SettingsGeneral,
        Page::Audio => Icon::SettingsAudio,
        Page::Editing => Icon::SettingsEditing,
        Page::Recording => Icon::SettingsRecording,
        Page::Rendering => Icon::SettingsRendering,
        Page::Shortcuts => Icon::SettingsShortcuts,
    };
    glyph.paint(ui, icon, ICON_TOOL());
    let font = if selected { section_title_font() } else { FontId::proportional(12.) };
    let mut job = text::LayoutJob::simple_singleline(page.label().to_owned(), font, TEXT());
    job.wrap = text::TextWrapping::truncate_at_width((rect.width() - 42.).max(10.));
    let text = ui.painter().layout_job(job);
    if text.elided {
        response.clone().on_hover_text(page.label());
    }
    ui.painter().galley(rect.left_center() + vec2(37., -text.size().y * 0.5), text, TEXT());
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, page.label()));
    response.on_hover_cursor(CursorIcon::PointingHand)
}
