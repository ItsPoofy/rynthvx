use super::Editor;
use crate::model::EntityId;
use std::collections::BTreeMap;
use unicode_segmentation::UnicodeSegmentation;

pub struct LyricSelection {
    group: String,
    notes: Vec<EntityId>,
    forward_notes: Vec<EntityId>,
}

pub(super) fn replace_lyric(note: &mut crate::model::Note, text: String) {
    if note.lyrics != text {
        note.lyrics = text;
        if let Some(serde_json::Value::String(accent)) = note.extra.get_mut("accent") {
            accent.clear();
        }
    }
}

impl Editor {
    pub fn has_selected_vocal_notes(&self) -> bool {
        !self.current_track().is_instrument() && self.has_selected_notes()
    }

    pub fn has_selected_notes(&self) -> bool {
        if self.track_focus || self.group_focus || self.is_editing() || self.selected.is_empty()
            || self.current_track().is_instrumental() {
            return false;
        }
        self.active_ref().is_some_and(|r| self.notes().iter().any(|n|
            self.selected.contains(&n.id) && r.note_range(n).is_some()))
    }

    pub fn can_shift_lyrics(&self, _right: bool) -> bool { self.has_selected_vocal_notes() }

    pub fn shift_lyrics_with_neighbor(&mut self, right: bool) {
        if !self.has_selected_vocal_notes() { return; }
        let reference = self.active_ref().unwrap();
        let mut order: Vec<_> = self.notes().iter().enumerate()
            .filter(|(_, note)| reference.note_range(note).is_some())
            .map(|(i, note)| (note.onset, note.id, i)).collect();
        order.sort_unstable();
        if !right { order.reverse(); }
        let Some(edge) = order.iter().rposition(|&(_, id, _)| self.selected.contains(&id)) else { return; };
        if let Some(&(_, id, _)) = order.get(edge + 1) {
            self.selected.insert(id);
        }
        order.retain(|&(_, id, _)| self.selected.contains(&id));
        self.begin(if right { "Shift Lyrics Right" } else { "Shift Lyrics Left" });
        if let Some(group) = self.group_mut() {
            let mut lyric = String::from("-");
            for (_, _, index) in order {
                std::mem::swap(&mut group.notes[index].lyrics, &mut lyric);
            }
        }
        self.finish();
    }

    pub fn lyric_selection(&self) -> Option<(LyricSelection, String)> {
        let reference = self.active_ref()?;
        let mut group_notes: Vec<_> = self
            .notes()
            .iter()
            .filter(|n| reference.note_range(n).is_some())
            .collect();
        group_notes.sort_by_key(|n| (n.onset, n.id));
        let notes: Vec<_> = group_notes
            .iter()
            .copied()
            .filter(|n| self.selected.contains(&n.id))
            .collect();
        if notes.is_empty() {
            return None;
        }
        let forward_notes = if notes.len() == 1 {
            let start = group_notes
                .iter()
                .position(|n| n.id == notes[0].id)
                .unwrap_or(0);
            group_notes[start..].iter().map(|n| n.id).collect()
        } else {
            notes.iter().map(|n| n.id).collect()
        };
        let text = notes
            .iter()
            .map(|n| n.lyrics.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        Some((
            LyricSelection {
                group: reference.group_id.clone(),
                notes: notes.iter().map(|n| n.id).collect(),
                forward_notes,
            },
            text,
        ))
    }

    pub fn fill_lyrics(
        &mut self,
        selection: &LyricSelection,
        words: &[String],
        repeat: bool,
    ) -> usize {
        if words.is_empty() {
            return 0;
        }
        // When a single note is selected and multiple words are entered without Repeat,
        // flow the extra words across following notes in the same group.
        let target_notes = if selection.notes.len() == 1 && !repeat && words.len() > 1 {
            &selection.forward_notes
        } else {
            &selection.notes
        };
        let count = if repeat {
            target_notes.len()
        } else {
            target_notes.len().min(words.len())
        };
        let lyrics: BTreeMap<_, _> = target_notes
            .iter()
            .take(count)
            .zip(words.iter().cycle())
            .map(|(&id, word)| (id, word))
            .collect();
        self.begin("Insert Lyrics");
        let mut changed = 0;
        if let Some(group) = self.project.group_mut(&selection.group) {
            for note in &mut group.notes {
                if let Some(word) = lyrics.get(&note.id)
                    && note.lyrics != **word
                {
                    replace_lyric(note, (*word).clone());
                    changed += 1;
                }
            }
        }
        self.finish();
        changed
    }
}

pub fn split_lyrics(text: &str, by_character: bool) -> Vec<String> {
    let mut result = Vec::new();
    for word in text.split_whitespace() {
        if !by_character {
            result.push(word.to_owned());
            continue;
        }
        let mut letters = String::new();
        let first = result.len();
        for grapheme in word.graphemes(true) {
            let ch = grapheme.chars().next().expect("nonempty grapheme");
            if matches!(ch,
                '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' |
                '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{323af}' |
                '\u{3041}'..='\u{3096}' | '\u{30a1}'..='\u{30fa}' |
                '\u{30fc}' | '\u{ff66}'..='\u{ff9d}' |
                '\u{1100}'..='\u{11ff}' | '\u{ac00}'..='\u{d7a3}'
            ) {
                if !letters.is_empty() {
                    result.push(std::mem::take(&mut letters));
                }

                let previous_kana = result.len() > first
                    && result.last().is_some_and(|s| {
                        s.ends_with(|c| matches!(c, '\u{3041}'..='\u{3096}' | '\u{30a1}'..='\u{30fa}' | '\u{ff66}'..='\u{ff9d}'))
                    });
                if previous_kana && "ぁぃぅぇぉゃゅょゎァィゥェォャュョヮｧｨｩｪｫｬｭｮ".contains(ch)
                {
                    result.last_mut().unwrap().push_str(grapheme);
                } else {
                    result.push(grapheme.to_owned());
                }
            } else {
                letters.push_str(grapheme);
            }
        }
        if !letters.is_empty() {
            result.push(letters);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::split_lyrics;
    use crate::editor::Editor;
    use crate::model::{Note, Project, QUARTER};
    use std::collections::BTreeSet;

    #[test]
    fn fill_lyrics_single_selection_flows_forward_without_repeat() {
        let mut project = Project::default();
        let n1 = Note::new(0, QUARTER, 60);
        let n2 = Note::new(QUARTER, QUARTER, 62);
        let n3 = Note::new(QUARTER * 2, QUARTER, 64);
        let id1 = n1.id;
        let id2 = n2.id;
        project.tracks[0].main_group.notes = vec![n1, n2, n3];

        let mut editor = Editor::new(project);
        editor.selected = BTreeSet::from([id1]);
        let (sel, _) = editor.lyric_selection().unwrap();
        let words = split_lyrics("hel lo world extra", false);
        assert_eq!(editor.fill_lyrics(&sel, &words, false), 3);

        let lyrics: Vec<&str> = editor.notes().iter().map(|n| n.lyrics.as_str()).collect();
        assert_eq!(lyrics, vec!["hel", "lo", "world"]);

        // Selecting multiple notes keeps fill_lyrics scoped to the selected notes only.
        editor.selected = BTreeSet::from([id1, id2]);
        let (multi_sel, _) = editor.lyric_selection().unwrap();
        let multi_words = split_lyrics("a b c", false);
        assert_eq!(editor.fill_lyrics(&multi_sel, &multi_words, false), 2);
        let lyrics: Vec<&str> = editor.notes().iter().map(|n| n.lyrics.as_str()).collect();
        assert_eq!(lyrics, vec!["a", "b", "world"]);
    }
}
