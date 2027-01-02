use crate::{
    app::App,
    i18n::t,
    model::scala::interval,
    ui::{choice_row, theme::dropdown},
};
use eframe::egui::Ui;

#[derive(Clone, Copy, PartialEq)]
pub enum Unit {
    Semitones,
    Degrees,
    Periods,
    Cents,
    Ratio,
    Frequency,
}
impl Unit {
    fn label(self) -> &'static str {
        match self {
            Self::Semitones => "Semitones",
            Self::Degrees => "Scale degrees",
            Self::Periods => "Periods",
            Self::Cents => "Cents",
            Self::Ratio => "Ratio",
            Self::Frequency => "Target frequency (Hz)",
        }
    }
    pub fn selector(&mut self, ui: &mut Ui, single: bool) -> bool {
        let old = *self;
        dropdown("transpose-unit")
            .width(ui.available_width())
            .selected_text(t(self.label()))
            .show_ui(ui, |ui| {
                for unit in [
                    Self::Semitones,
                    Self::Degrees,
                    Self::Periods,
                    Self::Cents,
                    Self::Ratio,
                    Self::Frequency,
                ] {
                    if unit == Self::Frequency && !single {
                        continue;
                    }
                    if choice_row(ui, t(unit.label()), unit == *self).clicked() {
                        *self = unit;
                    }
                }
            });
        old != *self
    }
    pub fn parse(self, app: &App, text: &str) -> Option<(i32, f64, bool)> {
        let text = text.trim();
        let value = || text.parse::<f64>().ok().filter(|v| v.is_finite());
        match self {
            Self::Semitones => Some((
                0,
                f64::from(
                    text.parse::<i32>()
                        .ok()
                        .filter(|v| v.unsigned_abs() <= 127)?,
                ) * 100.,
                false,
            )),
            Self::Degrees | Self::Periods => {
                let n = text
                    .parse::<i32>()
                    .ok()
                    .filter(|v| v.unsigned_abs() <= 1024)?;
                let steps = if self == Self::Periods {
                    app.editor.tuning().map_or(12, |s| s.size())
                } else {
                    1
                };
                Some((n * steps, 0., false))
            }
            Self::Ratio => Some((0, interval(text).ok()?, false)),
            Self::Cents => Some((0, value()?, false)),
            Self::Frequency => {
                let hz = value().filter(|v| *v > 0.)?;
                let note = app
                    .editor
                    .notes()
                    .iter()
                    .find(|n| app.editor.selected.contains(&n.id))?;
                let base = note.base() + f64::from(app.editor.active_ref()?.pitch_offset);
                Some((0, (69. + 12. * (hz / 440.).log2() - base) * 100., true))
            }
        }
    }
}
