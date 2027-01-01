use super::Editor;
use crate::model::Language;

impl Editor {
    pub fn set_note_phoneme_alphabet(
        &mut self,
        xsampa: bool,
        catalog: &crate::model::PhonemeCatalog,
        inherited: Language,
    ) -> Result<(), String> {
        let replacements = self
            .notes()
            .iter()
            .filter(|note| self.selected.contains(&note.id))
            .map(|note| {
                let language = note
                    .attributes
                    .get("languageOverride")
                    .and_then(serde_json::Value::as_str)
                    .filter(|value| !value.is_empty())
                    .map_or(Ok(inherited), |value| {
                        Language::parse(value).ok_or_else(|| format!("不支持语言：{value}"))
                    })?;
                let old =
                    note.attributes.get("phoneset").and_then(serde_json::Value::as_str) == Some("xsampa");
                let text = if old == xsampa || note.phonemes.trim().is_empty() {
                    note.phonemes.clone()
                } else {
                    catalog.convert(language, &note.phonemes, xsampa)?
                };
                Ok((note.id, text))
            })
            .collect::<Result<Vec<_>, String>>()?;
        self.edit_selected_notes("切换音素符号", |note| {
            if let Some((_, text)) = replacements.iter().find(|(id, _)| *id == note.id) {
                note.phonemes.clone_from(text);
                note.attributes.remove("advancedDictionaryPhones");
                if xsampa {
                    note.attributes.insert("phoneset".into(), "xsampa".into());
                } else {
                    note.attributes.remove("phoneset");
                }
                note.attributes.remove("phonemes");
            }
        });
        Ok(())
    }
    pub fn reset_selected_phonemes(&mut self) {
        if self.current_track().is_instrument() {
            return;
        }
        self.reset_selected_notes("Reset Phonemes", |note| {
            note.phonemes.clear();
            note.attributes.remove("advancedDictionaryPhones");
        });
    }

    pub fn reset_selected_phoneme_timing(&mut self) {
        if self.current_track().is_instrument() {
            return;
        }
        self.reset_selected_notes("Reset Phoneme Timing and Strength", |note| {
            note.attributes.remove("phonemes");
        });
    }

    pub fn reset_selected_pitch(&mut self) {
        use crate::model::{Parameter, PitchControl, QUARTER};
        if !self.has_selected_notes() {
            return;
        }
        let instrument = self.current_track().is_instrument();
        let ranges = self.selected_automation_ranges();
        if ranges.is_empty() {
            return;
        }
        let reference = self.active_ref().unwrap();
        let mut notes: Vec<_> = self
            .notes()
            .iter()
            .filter_map(|note| {
                let (a, b) = reference.note_range(note)?;
                Some((
                    a.saturating_sub(reference.blick_offset),
                    b.saturating_sub(reference.blick_offset),
                    note.id,
                    self.selected.contains(&note.id),
                ))
            })
            .collect();
        notes.sort_by_key(|n| n.0);
        let mut furthest = i64::MIN;
        let ends: Vec<_> = notes
            .iter()
            .map(|&(_, end, ..)| {
                furthest = furthest.max(end);
                furthest
            })
            .collect();
        let mut reset_vibrato: std::collections::BTreeSet<_> = notes
            .iter()
            .filter_map(|&(_, _, id, selected)| (instrument && selected).then_some(id))
            .collect();
        self.begin("Reset Pitch");
        let group = self.group_mut().unwrap();
        if let Some(curve) = group.parameters.get_mut(Parameter::Pitch.key()) {
            for &(begin, end) in &ranges {
                curve.points.retain(|p| p.0 < begin || p.0 >= end);
                if instrument {
                    continue;
                }
                let after = curve.points.last().is_some_and(|p| p.0 >= end);
                if !after && curve.points.last().is_none_or(|p| p.1 == 0.0) {
                    continue;
                }
                let inset = (QUARTER / 32).min(end.saturating_sub(begin) / 2);
                curve.insert(begin.saturating_add(inset), 0.0);
                if after {
                    curve.insert(end.saturating_sub(inset), 0.0);
                }
            }
        }
        group.pitch_controls.retain(|control| match control {
            PitchControl::Point(point) => !ranges.iter().any(|&(a, b)| (a..=b).contains(&point.pos)),
            PitchControl::Curve(curve) => {
                let Some((left, right)) = curve.range() else {
                    return true;
                };
                let mut longest = 0;
                let mut owner = None;
                let begin = ends.partition_point(|&end| end <= left);
                for &(a, b, id, chosen) in &notes[begin..] {
                    if a >= right {
                        break;
                    }
                    let overlap = right.min(b).saturating_sub(left.max(a));
                    if overlap > longest {
                        longest = overlap;
                        owner = Some((id, chosen));
                    }
                }
                if let Some((id, chosen)) = owner {
                    if chosen {
                        reset_vibrato.remove(&id);
                    }
                    !chosen
                } else {
                    !ranges.iter().any(|&(a, b)| a <= left && right <= b)
                }
            }
            _ => true,
        });
        if !reset_vibrato.is_empty() {
            for note in &mut group.notes {
                if reset_vibrato.contains(&note.id) {
                    for key in ["dF0VbrMod", "fF0Vbr", "fF0VbrMod", "pF0Vbr"] {
                        note.attributes.remove(key);
                    }
                }
            }
        }
        self.finish();
    }

    pub fn reset_selected_fine_tuning(&mut self) {
        self.reset_selected_notes("Reset Note Fine Tuning", |note| {
            if note.extra.get("detune").and_then(serde_json::Value::as_f64).is_some_and(|v| v != 0.0) {
                note.extra.insert("detune".into(), 0.into());
            }
        });
    }

    fn reset_selected_notes(&mut self, label: &str, mut edit: impl FnMut(&mut crate::model::Note)) {
        if !self.has_selected_notes() {
            return;
        }
        let reference = self.active_ref().unwrap();
        let selected: std::collections::BTreeSet<_> = self
            .notes()
            .iter()
            .filter(|n| self.selected.contains(&n.id) && reference.note_range(n).is_some())
            .map(|n| n.id)
            .collect();
        self.begin(label);
        if let Some(group) = self.group_mut() {
            for note in group.notes.iter_mut().filter(|n| selected.contains(&n.id)) {
                edit(note);
            }
        }
        self.finish();
    }

    pub fn set_note_language(&mut self, language: Option<Language>) {
        self.set_note_language_choice(language, None);
    }

    pub fn set_note_advanced_language(&mut self, model: &str) {
        self.set_note_language_choice(None, Some(model));
    }

    fn set_note_language_choice(&mut self, language: Option<Language>, model: Option<&str>) {
        self.edit_selected_notes("切换音符语言", |note| {
            let current_language = note.attributes.get("languageOverride").cloned();
            let current_alphabet = note.attributes.get("phoneset").cloned();
            let old_model = note.attributes.remove("advancedDictionary");
            if let Some(id) = model {
                note.attributes.insert("advancedDictionary".into(), id.into());
            }
            if let Some(language) = language {
                note.attributes.insert("languageOverride".into(), language.id().into());
                note.attributes.remove("phoneset");
            } else {
                note.attributes.remove("languageOverride");
                note.attributes.remove("phoneset");
            }
            if old_model.as_ref() != note.attributes.get("advancedDictionary")
                || current_language.as_ref() != note.attributes.get("languageOverride")
                || current_alphabet.as_ref() != note.attributes.get("phoneset")
            {
                note.phonemes.clear();
                note.attributes.remove("advancedDictionaryPhones");
                note.attributes.remove("phonemes");
            }
        });
    }

    pub fn set_even_syllables(&mut self, even: bool) {
        self.edit_selected_notes("调整音节分配", |note| {
            note.attributes.insert("evenSyllableDuration".into(), even.into());
        });
    }

    fn edit_selected_notes(&mut self, label: &str, mut edit: impl FnMut(&mut crate::model::Note)) {
        if self.selected.is_empty() {
            return;
        }
        self.begin(label);
        let selected = self.selected.clone();
        if let Some(group) = self.group_mut() {
            for note in &mut group.notes {
                if selected.contains(&note.id) {
                    edit(note);
                }
            }
        }
        self.finish();
    }
}
