use super::{
    articulation_shortcuts::{self, Capture, Target},
    widgets::section,
};
use crate::{
    app::App,
    i18n::t,
    ui::{
        icons::{Icon, IconButton},
        instruments::bindings::ACTIONS,
        shortcuts::Command,
        theme::*,
    },
};
use eframe::egui::*;

#[derive(Default, Clone)]
struct Filter {
    text: String,
    instruments: Option<bool>,
}

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    let id = articulation_shortcuts::id();
    let mut capture = ui.data(|d| d.get_temp::<Capture>(id)).unwrap_or_default();
    let mut filter = ui.data(|d| d.get_temp::<Filter>(id.with("filter"))).unwrap_or_default();
    capture.receive(ui.ctx(), &mut app.preferences);
    let ix = *filter.instruments.get_or_insert_with(|| app.editor.current_track().is_instrument());
    ui.horizontal_wrapped(|ui| {
        let r = ui.add_sized(
            vec2((ui.available_width() - 200.).max(154.).min(ui.available_width()), 28.),
            crate::ui::text_field(&mut filter.text)
                .hint_text(t("Search shortcuts")),
        );
        if r.clicked() {
            capture = Capture::default();
        }
        for (label, instrument) in [("Voices", false), ("Instruments", true)] {
            if ui.selectable_label(instrument == ix, t(label)).clicked() {
                filter.instruments = Some(instrument);
                capture = Capture::default();
            }
        }
    });
    let q = filter.text.trim().to_lowercase();
    let mut last = None;
    let commands =
        Command::ALL.iter().copied().filter(|c| c.visible(ix)).map(|c| (c.section(), Target::Editor(c)));
    let articulations =
        ACTIONS.iter().filter(|_| ix).map(|(s, _)| (t("Articulation"), Target::Articulation(s)));
    for (group, target) in commands.chain(articulations) {
        let label = target.title(ix);
        let text = target.shortcut(&app.preferences, ix);
        if !q.is_empty()
            && !label.to_lowercase().contains(&q)
            && !text.to_lowercase().contains(&q)
            && !group.to_lowercase().contains(&q)
        {
            continue;
        }
        if last != Some(group) {
            section(ui, group);
            last = Some(group);
        }
        ui.push_id(format!("{target:?}"), |ui| row(ui, app, &mut capture, target, ix, &label, &text));
    }
    if last.is_none() {
        ui.weak(t("No matches"));
    }
    ui.data_mut(|d| {
        d.insert_temp(id, capture);
        d.insert_temp(id.with("filter"), filter);
    });
}

fn row(
    ui: &mut Ui,
    app: &mut App,
    capture: &mut Capture,
    target: Target,
    ix: bool,
    label: &str,
    text: &str,
) {
    let waiting = capture.action == Some(target);
    let edit = target.can_change(ix);
    let custom = target.edited(&app.preferences);
    let caption = if waiting {
        t("Press a shortcut")
    } else if text.is_empty() {
        t("Click to assign")
    } else {
        text
    };
    let stack = ui.available_width() < 340.;
    let slot = if stack { ui.available_width() } else { (ui.available_width() * 0.43).clamp(158., 235.) };
    let input_width = slot - if custom { 32. } else { 0. };
    let mut changed = false;
    let mut button = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let bg = if waiting {
                accent(ui).lerp_to_gamma(BUTTON(), 0.6)
            } else if !edit {
                PANEL()
            } else {
                BUTTON()
            };
            let color = if text.is_empty() && !waiting { MUTED() } else { TEXT() };
            let widget = Button::new(RichText::new(caption).color(color))
                .selected(waiting)
                .corner_radius(4)
                .truncate();
            let response =
                crate::ui::prompt::action_button(ui, widget, vec2(input_width.min(196.), 28.), edit, bg);
            if response.clicked() {
                response.surrender_focus();
                capture.action = (!waiting).then_some(target);
                capture.error = None;
                changed = true;
            }
            if custom
                && (response.secondary_clicked()
                    || ui
                        .add(IconButton::new(Icon::Reset, t("重置")).size(Vec2::splat(26.)).icon_size(13.))
                        .clicked())
            {
                capture.reset(target, &mut app.preferences);
                changed = true;
            }
        });
    };
    if stack {
        ui.label(label);
        ui.horizontal(|ui| button(ui));
    } else {
        ui.horizontal(|ui| {
            ui.set_min_height(34.);
            ui.allocate_ui(vec2((ui.available_width() - slot - 10.).max(1.), 28.), |ui| {
                ui.add(Label::new(label).wrap());
            });
            button(ui);
        });
    }
    if capture.action == Some(target)
        && let Some(error) = &capture.error
    {
        ui.colored_label(Color32::from_rgb(234, 149, 126), error);
    }
    if changed {
        ui.ctx().request_repaint();
    }
}
