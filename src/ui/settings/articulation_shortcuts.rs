use super::Preferences;
use crate::{
    i18n::t,
    ui::{
        chrome::shortcut_text,
        instruments::{
            articulation,
            bindings::{Binding, Bindings},
        },
        shortcuts::{self, Command},
    },
};
use eframe::egui::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Target {
    Editor(Command),
    Articulation(&'static str),
}

impl Target {
    pub fn title(self, ix: bool) -> String {
        match self {
            Self::Editor(c) => c.label(ix).to_owned(),
            Self::Articulation(s) => articulation::title(s),
        }
    }

    pub fn shortcut(self, p: &Preferences, ix: bool) -> String {
        match self {
            Self::Editor(c) => c.shortcut(p, ix),
            Self::Articulation(s) => {
                p.instrument_shortcuts.get(s).map_or_else(String::new, |b| shortcut_text(&b.label()))
            }
        }
    }

    pub fn can_change(self, ix: bool) -> bool {
        match self {
            Self::Editor(c) => c.assignable(ix),
            Self::Articulation(_) => true,
        }
    }

    pub fn edited(self, p: &Preferences) -> bool {
        match self {
            Self::Editor(c) => p.editor_shortcuts.contains_key(c.id()),
            Self::Articulation(s) => p.instrument_shortcuts.0.contains_key(s),
        }
    }

    fn conflict(self, p: &Preferences, b: &Binding) -> Option<String> {
        match self {
            Self::Editor(c) => shortcuts::conflict(p, Some(c), None, b),
            Self::Articulation(s) => shortcuts::conflict(p, None, Some(s), b),
        }
    }

    fn set(self, p: &mut Preferences, b: Option<Binding>) {
        match self {
            Self::Editor(c) => {
                p.editor_shortcuts.insert(c.id().into(), b);
            }
            Self::Articulation(s) => {
                p.instrument_shortcuts.0.insert(s.into(), b);
            }
        }
    }

    fn reset(self, p: &mut Preferences) -> Option<String> {
        match self {
            Self::Editor(c) => {
                for b in c.default_bindings() {
                    if let Some(owner) = self.conflict(p, &b) {
                        return Some(owner);
                    }
                }
                p.editor_shortcuts.remove(c.id());
            }
            Self::Articulation(s) => {
                if let Some(b) = Bindings::default().get(s)
                    && let Some(owner) = self.conflict(p, &b)
                {
                    return Some(owner);
                }
                p.instrument_shortcuts.0.remove(s);
            }
        }
        None
    }
}

#[derive(Clone, Default)]
pub(super) struct Capture {
    pub action: Option<Target>,
    pub error: Option<String>,
}

pub(super) fn id() -> Id {
    Id::new("shortcut-capture")
}

pub(super) fn cancel(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<Capture>(id()));
}

fn occupied(owner: &str) -> String {
    crate::lformat!("This key combination is already assigned to \"{owner}\"")
}

impl Capture {
    pub fn receive(&mut self, ctx: &Context, prefs: &mut Preferences) {
        let Some(target) = self.action else { return };
        let Some((key, binding)) = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Key { key, modifiers, pressed: true, repeat: false, .. } = e {
                    Binding::from_event(*key, *modifiers).map(|b| (*key, b))
                } else {
                    None
                }
            })
        }) else {
            return;
        };
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e,Event::Key{key:k,..} if *k==key)));
        self.error = None;
        if key == Key::Escape {
            self.action = None;
        } else if matches!(key, Key::Backspace | Key::Delete) {
            target.set(prefs, None);
            self.action = None;
        } else if key == Key::Tab || key == Key::Enter || (binding.alt && key == Key::F4) {
            self.error = Some(t("Reserved shortcut").into());
        } else if let Some(owner) = target.conflict(prefs, &binding) {
            self.error = Some(occupied(&owner));
        } else {
            target.set(prefs, Some(binding));
            self.action = None;
        }
    }

    pub fn reset(&mut self, target: Target, prefs: &mut Preferences) {
        self.error = target.reset(prefs).map(|s| occupied(&s));
        self.action = self.error.as_ref().map(|_| target);
    }
}
