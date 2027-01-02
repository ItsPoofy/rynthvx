use super::super::{
    CARD, ERROR, INK, Panel, QUIET, Scope,
    catalog::{Item, Kind},
};
use crate::{
    app::App,
    i18n::t,
    ui::{
        icons::{Icon, IconButton},
        instruments, prompt,
        theme::*,
        voice_library,
    },
};
use eframe::egui::*;

pub(in crate::ui::resource_manager) fn show(app: &App, ctx: &Context, panel: &mut Panel) {
    let Some((key, selected)) = panel.history.clone() else {
        return;
    };
    let mut versions = panel
        .index
        .items(app, Scope::All)
        .map(|(_, item)| item)
        .filter(|v| v.key() == key)
        .collect::<Vec<_>>();
    versions.sort_by_key(|v| std::cmp::Reverse((v.revision(), v.complete(), !v.invalid())));
    versions.dedup_by_key(|v| v.revision());
    let Some(first) = versions.first() else {
        panel.history = None;
        return;
    };
    let item = versions
        .iter()
        .find(|v| v.revision() == selected)
        .unwrap_or(first);
    let width = (ctx.content_rect().width() - 72.).clamp(180., 652.);
    let height = (ctx.content_rect().height() - 86.).clamp(128., 530.);
    let mut close = false;
    let mut chosen = None;
    let response = Modal::new(Id::new("installed-versions"))
        .frame(Frame::NONE.fill(CARD).corner_radius(12).inner_margin(24))
        .backdrop_color(Color32::from_black_alpha(110))
        .show(ctx, |ui| {
            ui.set_width(width);
            let tall = width > 525. && height >= 240.;
            if tall {
                let left = ui.cursor().min;
                let side = Rect::from_min_size(left, vec2(188., height.min(145.)));
                let mut cover = crate::ui::child(ui, side, "cover");
                let (art, _) = cover.allocate_exact_size(Vec2::splat(80.), Sense::hover());
                match item {
                    Item::Voice(v) => voice_library::management::artwork(&cover, art, v),
                    Item::Instrument(e, _) => instruments::manager::artwork(&cover, art, Some(e)),
                    Item::Unavailable(_) => instruments::manager::artwork(&cover, art, None),
                }
                cover.add_space(12.);
                cover.add(
                    Label::new(
                        RichText::new(item.name())
                            .font(section_title_font())
                            .size(15.),
                    )
                    .truncate(),
                );
                cover.label(RichText::new(format!("v{}", item.revision())).color(accent(ui)));
            }
            let left = ui.cursor().min;
            let margin = if tall { 226. } else { 0. };
            let height = ui
                .horizontal(|ui| {
                    if tall {
                        ui.add_space(margin - ui.spacing().item_spacing.x);
                    }
                    ui.vertical(|ui| {
                        ui.set_width(width - margin);
                        ui.horizontal(|ui| {
                            ui.set_height(28.);
                            ui.label(
                                RichText::new(if tall {
                                    t("Latest version")
                                } else {
                                    item.name()
                                })
                                .font(section_title_font())
                                .size(16.),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                close = ui
                                    .add(
                                        IconButton::new(Icon::Close, t("Close"))
                                            .size(Vec2::splat(26.))
                                            .icon_size(14.),
                                    )
                                    .clicked();
                            });
                        });
                        let available = height - 40.;
                        ScrollArea::vertical()
                            .id_salt(&key)
                            .max_height(available)
                            .min_scrolled_height(available)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 0.;
                                for (i, entry) in versions.iter().enumerate() {
                                    if i == 1 {
                                        ui.add_space(14.);
                                        ui.label(
                                            RichText::new(t("Earlier versions"))
                                                .font(section_title_font())
                                                .size(16.),
                                        );
                                        ui.add_space(10.);
                                    }
                                    let version = entry.revision();
                                    let (r, rsp) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), 78.),
                                        Sense::click(),
                                    );
                                    let ink = if !entry.complete() {
                                        ERROR
                                    } else if version == selected {
                                        accent(ui)
                                    } else {
                                        QUIET
                                    };
                                    if rsp.hovered() || rsp.has_focus() {
                                        ui.painter().rect_filled(
                                            r.shrink2(vec2(0., 6.)),
                                            6,
                                            BUTTON_HOVER(),
                                        );
                                    }
                                    let label = if entry.complete() {
                                        if version == selected {
                                            t("Selected")
                                        } else {
                                            t("Select")
                                        }
                                    } else {
                                        t("处理问题")
                                    };
                                    let button = Button::new(RichText::new(label).color(ink))
                                        .corner_radius(14)
                                        .stroke(Stroke::new(1., ink));
                                    let action_width = (r.width() * 0.42).clamp(72., 128.);
                                    let button_rect = Rect::from_min_size(
                                        pos2(r.right() - action_width - 4., r.center().y - 16.),
                                        vec2(action_width, 32.),
                                    );
                                    let mut buttons =
                                        crate::ui::child(ui, button_rect, ui.id().with(version));
                                    let clicked = prompt::action_button(
                                        &mut buttons,
                                        button,
                                        button_rect.size(),
                                        true,
                                        CARD,
                                    )
                                    .clicked();
                                    let text = if width >= 445. {
                                        format!("{}  (v{})", entry.name(), version)
                                    } else {
                                        format!("v{version}")
                                    };
                                    let title = Rect::from_min_max(
                                        r.min + vec2(4., 0.),
                                        pos2(button_rect.left() - 6., r.bottom()),
                                    );
                                    ui.painter()
                                        .with_clip_rect(ui.clip_rect().intersect(title))
                                        .text(
                                            title.left_center(),
                                            Align2::LEFT_CENTER,
                                            &text,
                                            FontId::proportional(14.),
                                            INK,
                                        );
                                    ui.painter().hline(
                                        r.x_range(),
                                        r.bottom(),
                                        Stroke::new(0.5, BORDER()),
                                    );
                                    rsp.widget_info(|| {
                                        WidgetInfo::selected(
                                            WidgetType::SelectableLabel,
                                            true,
                                            version == selected,
                                            text.as_str(),
                                        )
                                    });
                                    if rsp.clicked() || clicked {
                                        chosen = Some(*entry);
                                    }
                                }
                            });
                    });
                })
                .response
                .rect
                .height();
            if tall {
                ui.painter().vline(
                    left.x + 194.,
                    left.y..=left.y + height.max(154.),
                    Stroke::new(0.5, BORDER()),
                );
            }
        });
    if let Some(item) = chosen {
        let version = item.revision();
        let visible = panel.scope != Scope::Invalid || item.invalid();
        if !visible || !item.matches(&panel.query.to_lowercase()) || !panel.filters.includes(item) {
            panel.scope = if key.0 == Kind::Instrument {
                Scope::Instruments
            } else {
                Scope::Voices
            };
            panel.query.clear();
            panel.filters = Default::default();
        }
        panel.versions.insert(key.clone(), version);
        panel.reveal = Some(key.clone());
        panel.expanded = (!item.complete()).then_some(key);
        close = true;
    }
    if close
        || response.is_top_modal && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        panel.history = None;
    }
}
