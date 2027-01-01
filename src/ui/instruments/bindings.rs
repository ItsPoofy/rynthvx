use eframe::egui::{Key, Modifiers};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const ACTIONS: &[(&str, Option<(Key, bool)>)] = &[
    ("Staccato", Some((Key::S, false))),
    ("Tenuto", Some((Key::T, false))),
    ("Accent", Some((Key::A, false))),
    ("Slur", Some((Key::S, true))),
    ("Portamento", Some((Key::P, false))),
    ("Tremolo", Some((Key::M, false))),
    ("Breath", Some((Key::B, false))),
    ("Harmonics", Some((Key::H, false))),
    ("Scoop", Some((Key::C, false))),
    ("Doit", Some((Key::D, false))),
    ("Fall", Some((Key::F, false))),
    ("Stopped", Some((Key::G, false))),
    ("Trill", Some((Key::R, false))),
    ("Clear", None),
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub key: String,
    pub command: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Binding {
    pub fn from_event(key: Key, modifiers: Modifiers) -> Option<Self> {
        if matches!(
            key,
            Key::ShiftLeft
                | Key::ShiftRight
                | Key::ControlLeft
                | Key::ControlRight
                | Key::AltLeft
                | Key::AltRight
                | Key::SuperLeft
                | Key::SuperRight
        ) {
            return None;
        }
        Some(Self {
            key: key.name().into(),
            command: modifiers.command || modifiers.ctrl,
            alt: modifiers.alt,
            shift: modifiers.shift,
        })
    }

    pub fn matches(&self, key: Key, modifiers: Modifiers) -> bool {
        self.key == key.name()
            && self.command == (modifiers.command || modifiers.ctrl)
            && self.alt == modifiers.alt && self.shift == modifiers.shift
    }

    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        if self.command {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        parts.push(&self.key);
        parts.join("+")
    }
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Bindings(pub BTreeMap<String, Option<Binding>>);

impl Bindings {
    pub fn get(&self, action: &str) -> Option<Binding> {
        if let Some(binding) = self.0.get(action) {
            return binding.clone();
        }
        ACTIONS
            .iter()
            .find(|(name, _)| *name == action)?
            .1
            .map(|(key, shift)| Binding {
                key: key.name().into(),
                command: false,
                alt: false,
                shift,
            })
    }

}
