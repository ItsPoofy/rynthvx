use super::widgets::{row, section, toggle};
use crate::i18n::t;
use eframe::egui::{ComboBox, Modifiers, Ui};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Wheel {
    Plain,
    Shift,
    Command,
}

impl Wheel {
    fn label(self) -> &'static str {
        match self {
            Self::Plain => t("Mouse Wheel"),
            Self::Shift => t("Shift+滚轮"),
            Self::Command if cfg!(target_os = "macos") => t("⌘ + Mouse Wheel"),
            Self::Command => t("Ctrl+滚轮"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Navigation {
    pub follow_playback: bool,
    pub snap_playhead: bool,
    wheel: [Wheel; 3],
    reversed: [bool; 3],
    pub diagonal: bool,
}

impl Default for Navigation {
    fn default() -> Self {
        Self {
            follow_playback: true,
            snap_playhead: true,
            wheel: [Wheel::Shift, Wheel::Command, Wheel::Plain],
            reversed: [false; 3],
            diagonal: true,
        }
    }
}

pub(crate) enum Motion {
    Horizontal,
    Zoom,
    Vertical,
}

impl Navigation {
    pub(super) fn validate(&mut self) {
        let [x, z, y] = self.wheel;
        if x == z || x == y || y == z {
            self.wheel = Self::default().wheel;
        }
    }

    pub(crate) fn motion(&self, m: Modifiers) -> Motion {
        let event = if m.command || m.ctrl {
            Wheel::Command
        } else if m.shift {
            Wheel::Shift
        } else {
            Wheel::Plain
        };
        if event == self.wheel[0] {
            Motion::Horizontal
        } else if event == self.wheel[1] {
            Motion::Zoom
        } else {
            Motion::Vertical
        }
    }

    pub(crate) fn wheel_labels(&self) -> [&'static str; 3] {
        self.wheel.map(|wheel| match wheel {
            Wheel::Plain => "Mouse Wheel",
            Wheel::Shift => "Shift + Mouse Wheel",
            Wheel::Command if cfg!(target_os = "macos") => "⌘ + Mouse Wheel",
            Wheel::Command => "Ctrl + Mouse Wheel",
        })
    }

    pub(crate) fn signed(&self, action: Motion, delta: f32) -> f32 {
        if self.reversed[action as usize] { -delta } else { delta }
    }

    pub(super) fn settings(&mut self, ui: &mut Ui) {
        section(ui, t("Transport"));
        toggle(ui, t("Auto-scroll during playback"), &mut self.follow_playback);
        toggle(ui, t("Snap playhead to grid"), &mut self.snap_playhead);
        section(ui, t("Zoom and Scroll"));
        let labels = [t("Scroll horizontally"), t("Zoom horizontally"), t("Scroll vertically")];
        for (i, label) in labels.into_iter().enumerate() {
            ui.push_id(("wheel", i), |ui| {
                row(ui, label, |ui| {
                    ComboBox::from_id_salt("gesture")
                        .icon(crate::ui::panels::controls::chevron)
                        .width(ui.available_width())
                        .selected_text(self.wheel[i].label())
                        .show_ui(ui, |ui| {
                            for value in [Wheel::Plain, Wheel::Shift, Wheel::Command] {
                                if crate::ui::choice_row(ui, value.label(), self.wheel[i] == value)
                                    .clicked()
                                    && let Some(j) = self.wheel.iter().position(|w| *w == value)
                                {
                                    self.wheel.swap(i, j);
                                }
                            }
                        });
                });
                toggle(ui, t("Reverse direction"), &mut self.reversed[i]);
            });
        }
        toggle(ui, t("Allow diagonal scrolling"), &mut self.diagonal);
    }
}
