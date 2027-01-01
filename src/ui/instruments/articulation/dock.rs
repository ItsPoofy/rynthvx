use super::*;
use crate::ui::icons::{Icon, IconButton};

pub fn toolbar(app: &mut App, ui: &mut Ui, canvas: Rect) {
    if canvas.width() < 80.0 || canvas.height() < 48.0 {
        return;
    }
    let selection = Selection::read(app, ui.ctx());
    let button_width = 32.0_f32;
    let mut width = 36.0 + 2.0 * button_width;
    for button in BUTTONS {
        if selection.shown(button.name) {
            width += button_width;
        }
    }
    let technique_width = |tech: &Technique| if tech.default == "Senza Sordino" { 104.0 } else { 80.0 };
    for tech in selection.techniques() {
        width += technique_width(tech) + 4.0;
    }
    if selection.shown("Trill") {
        width += 86.0;
    }
    let size = vec2(width.min(canvas.width() - 8.), 36.);
    let travel = (canvas.size() - size - vec2(8.0, 8.0)).max(Vec2::ZERO);
    let mut position = app.view.instrument_dock;
    if position == crate::ui::state::dock_position() && travel.y > 0. {
        position[1] = (1. - 22. / travel.y).max(0.5);
    }
    let origin = canvas.min + vec2(4.0 + travel.x * position[0], 4.0 + travel.y * position[1]);
    let color = accent(ui);
    Area::new(Id::new("instrument-articulation-toolbar"))
        .order(Order::Middle)
        .movable(false)
        .fixed_pos(origin)
        .constrain_to(canvas)
        .show(ui.ctx(), |ui| {
            Frame::new()
                .fill(palette::tokens().menu)
                .corner_radius(6)
                .stroke(Stroke::new(0.5, EDGE()))
                .inner_margin(Margin::same(2))
                .show(ui, |ui| {
                    ui.set_width(size.x - 5.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let grip_width = 22.0;
                        ScrollArea::horizontal()
                            .id_salt("articulation-buttons")
                            .max_width((size.x - 7.0 - grip_width).max(20.0))
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let button = |icon, label| {
                                        IconButton::new(icon, label)
                                            .size(vec2(30.0, 30.0))
                                            .icon_size(24.0)
                                            .tint(color)
                                    };
                                    if ui
                                        .add_enabled(
                                            selection.editable,
                                            button(Icon::Reset, crate::i18n::t("Clear")).shortcut(|| {
                                                app.preferences
                                                    .instrument_shortcuts
                                                    .get("Clear")
                                                    .map(|key| key.label())
                                            }),
                                        )
                                        .clicked()
                                    {
                                        selection.clear(app);
                                    }
                                    ui.add_space(2.);
                                    if ui
                                        .add_enabled(
                                            super::super::smart::can_toggle(app),
                                            button(Icon::DockSmart, crate::i18n::t("Smart Articulations"))
                                                .selected(super::super::smart::chosen(app)),
                                        )
                                        .clicked()
                                    {
                                        super::super::smart::toggle(app);
                                    }
                                    ui.add_space(4.);
                                    for tech in selection.techniques() {
                                        selection.technique(app, ui, tech, technique_width(tech));
                                    }
                                    for item in BUTTONS {
                                        let name = item.name;
                                        if !selection.shown(name) {
                                            continue;
                                        }
                                        if name == "Trill" {
                                            ui.add_space(5.);
                                        }
                                        let response = ui.add_enabled(
                                            selection.allowed(name),
                                            button(item.icon, super::super::native_label(item.label))
                                                .selected(selection.on(name))
                                                .shortcut(|| {
                                                    app.preferences
                                                        .instrument_shortcuts
                                                        .get(name)
                                                        .map(|key| key.label())
                                                }),
                                        );
                                        if matches!(name, "Staccato" | "Trill") {
                                            ui.painter().vline(
                                                response.rect.left() - 1.0,
                                                response.rect.top()..=response.rect.bottom(),
                                                Stroke::new(0.5, BORDER()),
                                            );
                                        }
                                        if response.clicked() {
                                            selection.toggle(app, name);
                                        }
                                    }
                                    ui.visuals_mut().override_text_color = Some(color);
                                    selection.interval(app, ui);
                                })
                            });
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(grip_width, 30.0), Sense::drag());
                        ui.painter().vline(
                            rect.left() - 1.0,
                            rect.top() + 2.0..=rect.bottom() - 2.0,
                            Stroke::new(0.5, BORDER()),
                        );
                        Icon::DockGrip.paint(
                            ui,
                            Rect::from_center_size(rect.center(), Vec2::splat(16.)),
                            if response.hovered() || response.dragged() {
                                TEXT()
                            } else {
                                MUTED().lerp_to_gamma(BUTTON(), 0.55)
                            },
                        );
                        let drag_id = Id::new("instrument-dock-drag");
                        if response.drag_started()
                            && let Some(start) = ui.input(|i| i.pointer.press_origin())
                        {
                            ui.ctx().data_mut(|d| d.insert_temp(drag_id, (position, start)));
                        }
                        if (response.dragged() || response.drag_stopped())
                            && let Some((initial, start)) =
                                ui.ctx().data(|d| d.get_temp::<([f32; 2], Pos2)>(drag_id))
                        {
                            let pointer = ui
                                .input(|i| {
                                    i.events
                                        .iter()
                                        .find_map(|event| match event {
                                            Event::PointerButton {
                                                pos,
                                                button: PointerButton::Primary,
                                                pressed: false,
                                                ..
                                            } => Some(*pos),
                                            _ => None,
                                        })
                                        .or_else(|| i.pointer.interact_pos())
                                })
                                .unwrap_or(start);
                            let delta = pointer - start;
                            for (i, d) in [delta.x, delta.y].into_iter().enumerate() {
                                let span = if i == 0 { travel.x } else { travel.y };
                                if span > 0.0 {
                                    app.view.instrument_dock[i] = (initial[i] + d / span).clamp(0.0, 1.0);
                                }
                            }
                        }
                        if response.drag_stopped() {
                            ui.ctx().data_mut(|d| d.remove::<([f32; 2], Pos2)>(drag_id));
                        }
                        response.on_hover_cursor(CursorIcon::Grab);
                    });
                });
        });
}
