use crate::{
    app::App,
    editor::tuning::{Retune, Scope},
    i18n::t,
    model::{scala::interval, tuning::Tuning},
    ui::{choice_row, modify_dialogs, panels::controls, theme::*},
};
use eframe::egui::*;

#[derive(Clone)]
pub struct ScaleEdit {
    scope: Scope,
    backup: Option<(Tuning, bool)>,
    divisions: usize,
    period: f64,
    scale: Tuning,
    intervals: String,
    labels: String,
    highlight: String,
    mode: Retune,
    follow: bool,
    remove: bool,
    custom: bool,
    error: Option<String>,
}
impl ScaleEdit {
    pub fn new(scope: Scope, tuning: Tuning) -> Self {
        let mut edit = Self {
            scope,
            backup: None,
            divisions: 12,
            period: 1200.,
            scale: Tuning::default(),
            intervals: String::new(),
            labels: String::new(),
            highlight: String::new(),
            mode: Retune::Preserve,
            follow: true,
            remove: false,
            custom: false,
            error: None,
        };
        edit.load(tuning);
        edit
    }
    fn load(&mut self, t: Tuning) {
        self.remove = false;
        self.divisions = t.steps.len();
        self.period = t.period();
        self.intervals = t
            .steps
            .iter()
            .map(|x| format!("{x:.10}"))
            .collect::<Vec<_>>()
            .join(" ");
        self.labels = t.labels.join(" ");
        self.highlight = t
            .highlight
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        self.scale = t;
    }
    fn parse(&self) -> Result<Tuning, String> {
        let mut t = self.scale.clone();
        if t.name.trim().is_empty()
            || t.name.contains(['\n', '\r'])
            || t.name.trim_start().starts_with('!')
        {
            return Err("Enter a valid scale name".into());
        }
        t.steps = self
            .intervals
            .split_whitespace()
            .map(interval)
            .collect::<Result<_, _>>()?;
        t.labels = self.labels.split_whitespace().map(String::from).collect();
        t.highlight = self
            .highlight
            .split_whitespace()
            .map(|v| v.parse::<usize>().map_err(|_| "Invalid highlighted degree"))
            .collect::<Result<_, _>>()?;
        t.validate()?;
        Ok(t)
    }

    fn presets(&mut self, ui: &mut Ui, custom: &mut Vec<Tuning>) {
        let current = if self.remove {
            t("No Project Tuning")
        } else {
            &self.scale.name
        };
        dropdown("temperament")
            .width(ui.available_width())
            .selected_text(current)
            .truncate()
            .show_ui(ui, |ui| self.preset_items(ui, custom));
    }
    fn preset_items(&mut self, ui: &mut Ui, custom: &mut Vec<Tuning>) {
        if self.scope == Scope::Project
            && choice_row(ui, t("No Project Tuning"), self.remove).clicked()
        {
            self.remove = true;
        }
        for n in [12, 19, 24, 31, 53] {
            if choice_row(
                ui,
                &format!("{n} EDO"),
                !self.remove && self.scale.name == format!("{n} equal divisions"),
            )
            .clicked()
            {
                self.load(Tuning::equal(n, 1200.));
            }
        }
        if choice_row(
            ui,
            "Bohlen-Pierce",
            !self.remove && self.scale.name == "Bohlen-Pierce",
        )
        .clicked()
        {
            let mut scale = Tuning::equal(13, 1200. * 3_f64.log2());
            scale.name = "Bohlen-Pierce".into();
            self.load(scale);
        }
        for (name, ratios) in [
            (
                "Just",
                "16/15 9/8 6/5 5/4 4/3 45/32 3/2 8/5 5/3 9/5 15/8 2/1",
            ),
            (
                "Pythagorean",
                "256/243 9/8 32/27 81/64 4/3 729/512 3/2 128/81 27/16 16/9 243/128 2/1",
            ),
            (
                "Quarter-comma",
                "76.049 193.157 310.265 386.314 503.422 579.471 696.578 772.627 889.735 1006.843 1082.892 1200.",
            ),
            (
                "Werckmeister III",
                "90.225 192.180 294.135 390.225 498.045 588.270 696.090 792.180 888.270 996.090 1092.180 1200.",
            ),
        ] {
            if choice_row(ui, t(name), !self.remove && self.scale.name == name).clicked() {
                self.load(Tuning::default());
                self.scale.name = name.into();
                self.intervals = ratios.into();
                self.scale.reference_degree = 9;
                match self.parse() {
                    Ok(t) => self.scale = t,
                    Err(e) => self.error = Some(e),
                }
            }
        }
        if !custom.is_empty() {
            ui.separator();
            ui.weak(t("Custom"));
            for preset in custom.iter() {
                if choice_row(ui, &preset.name, !self.remove && self.scale == *preset).clicked() {
                    self.load(preset.clone());
                }
            }
        }
        ui.separator();
        if ui.button(t("Import...")).clicked() {
            ui.close();
            match super::files::choose(&self.scale) {
                Ok(Some(scale)) => self.load(super::files::remember(custom, scale)),
                Ok(None) => {}
                Err(error) => self.error = Some(error),
            }
        }
    }
    pub fn title(&self) -> &'static str {
        if self.custom {
            "Edit Scale"
        } else if self.scope == Scope::Project {
            "Project Tuning"
        } else {
            "Track Tuning"
        }
    }
    pub fn controls(&mut self, ui: &mut Ui, custom: &mut Vec<Tuning>) {
        if self.custom {
            ui.label(t("Scale Name"));
            controls::popup_field(ui, &mut self.scale.name);
            ui.collapsing(t("Equal Divisions"), |ui| {
                ui.label(t("Divisions"));
                crate::ui::slider::value(
                    ui,
                    "divisions",
                    &mut self.divisions,
                    1.,
                    1024.,
                    12,
                    1.,
                    "",
                );
                ui.label(t("Period"));
                crate::ui::slider::value(
                    ui,
                    "period",
                    &mut self.period,
                    1.,
                    24000.,
                    1200.,
                    0.1,
                    " ct",
                );
                if action_link(ui, t("Generate Intervals")).clicked() {
                    let scale = Tuning::equal(self.divisions, self.period);
                    self.load(scale);
                }
            });
            ui.label(t(
                "Intervals in decimal cents or ratios, ending with the period",
            ));
            ui.add(
                TextEdit::multiline(&mut self.intervals)
                    .desired_width(f32::INFINITY)
                    .desired_rows(4)
                    .background_color(BACKGROUND()),
            );
            ui.label(t("Degree Labels"));
            controls::popup_field(ui, &mut self.labels);
            ui.label(t("Highlighted Degrees (Starting at 0)"));
            controls::popup_field(ui, &mut self.highlight);
        } else {
            if matches!(self.scope, Scope::Project | Scope::Track) {
                ui.horizontal(|ui| {
                    ui.label(t("Scale"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if action_link(ui, t("Edit Scale...")).clicked() {
                            self.backup = Some((self.scale.clone(), self.remove));
                            self.custom = true;
                            self.error = None;
                        }
                    });
                });
                self.presets(ui, custom);
                if !self.remove {
                    ui.columns(2, |cols| {
                        cols[0].label(t("Reference Degree"));
                        if self.scale.mapping.is_none() {
                            cols[0].add(
                                DragValue::new(&mut self.scale.reference_degree)
                                    .range(-1000000..=1000000),
                            );
                        } else if action_link(&mut cols[0], t("Clear Mapping")).clicked() {
                            self.scale.mapping = None;
                        }
                        cols[1].label(t("Reference Pitch"));
                        cols[1].add(
                            DragValue::new(&mut self.scale.hz)
                                .range(1.0..=40000.)
                                .speed(0.1)
                                .suffix(" Hz"),
                        );
                    });
                }
            } else {
                ui.label(t(if self.scope == Scope::Inherit {
                    "Use project tuning on this track"
                } else {
                    "Bypass tuning on this track"
                }));
            }
            ui.label(t("Existing Notes"));
            let options = [
                (Retune::Preserve, "Preserve Sound"),
                (Retune::Snap, "Snap to Grid"),
                (Retune::Degrees, "Keep Degrees"),
            ];
            let label = options.iter().find(|(m, _)| *m == self.mode).unwrap().1;
            dropdown("retune")
                .width(ui.available_width())
                .selected_text(t(label))
                .show_ui(ui, |ui| {
                    for (mode, label) in options {
                        if choice_row(ui, t(label), self.mode == mode).clicked() {
                            self.mode = mode;
                        }
                    }
                });
            controls::checkbox(ui, &mut self.follow, t("Move Pitch Controls with Notes"));
        }
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, crate::i18n::message(error));
        }
    }
    pub fn custom(&self) -> bool {
        self.custom
    }
    pub fn cancel_edit(&mut self) -> bool {
        if !self.custom {
            return false;
        }
        if let Some((scale, remove)) = self.backup.take() {
            self.load(scale);
            self.remove = remove;
        }
        self.custom = false;
        self.error = None;
        true
    }
    pub fn submit(&mut self, app: &mut App) -> bool {
        if self.custom {
            match self.parse() {
                Ok(scale) => {
                    self.scale = scale;
                    self.backup = None;
                    self.custom = false;
                    self.remove = false;
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
            return false;
        }
        let value = if !self.remove && matches!(self.scope, Scope::Project | Scope::Track) {
            Some(self.scale.clone())
        } else {
            None
        };
        if let Err(e) = app
            .editor
            .change_tuning(self.scope, value, self.mode, self.follow)
        {
            self.error = Some(e);
            return false;
        }
        if let Some(s) = app.editor.tuning() {
            let height = (18. * s.size() as f64 * 100. / s.period()).clamp(18., 116.) as f32;
            let old = app.view.row_height;
            if height > old {
                let focus = app
                    .editor
                    .notes()
                    .iter()
                    .find(|n| app.editor.selected.contains(&n.id))
                    .map_or(app.view.top_pitch - 5., |n| n.base() as f32);
                app.view.row_height = height;
                app.view.top_pitch =
                    (focus + (app.view.top_pitch - focus) * old / height).clamp(0., 127.);
            }
        }

        true
    }
}
pub fn track(app: &mut App, ui: &mut Ui) {
    if !app.microtonality_enabled() {
        return;
    }
    let track = app.editor.current_track();
    let scope = if track.bypass_tuning {
        Scope::Bypass
    } else if track.tuning.is_some() {
        Scope::Track
    } else {
        Scope::Inherit
    };
    let label = match scope {
        Scope::Bypass => t("Bypass"),
        Scope::Track => &track.tuning.as_ref().unwrap().name,
        _ => t("Use Project Tuning"),
    };
    ui.label(t("Track Tuning"));
    let mut selected = None;
    dropdown("track-tuning")
        .width(ui.available_width())
        .selected_text(label)
        .truncate()
        .show_ui(ui, |ui| {
            for (value, label) in [
                (Scope::Inherit, "Use Project Tuning"),
                (Scope::Track, "Custom Tuning..."),
                (Scope::Bypass, "Bypass"),
            ] {
                if choice_row(ui, t(label), value == scope).clicked() {
                    selected = Some(value);
                }
            }
        });
    if let Some(value) = selected
        && (value != scope || value == Scope::Track)
    {
        let tuning = track
            .tuning
            .clone()
            .or_else(|| app.editor.project.tuning.clone())
            .unwrap_or_default();
        modify_dialogs::open_scale(app, value, tuning);
    }
}
