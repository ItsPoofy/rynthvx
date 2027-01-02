use super::SelectionState;
use crate::model::{EntityId, Project};
use std::collections::BTreeSet;

struct PartialRepeat {
    reference: EntityId,
    visible: BTreeSet<EntityId>,
    notes: BTreeSet<EntityId>,
}

enum NoteSelection {
    Restore,
    ClearOnRedo,
    Preserve,
}
struct Entry {
    project: Project,
    selection: SelectionState,
    state: u64,
    label: String,
    note_selection: NoteSelection,
    repeat: Option<Box<PartialRepeat>>,
    retake: Option<(String, Box<[EntityId]>)>,
}
impl Entry {
    fn exchange(
        &mut self,
        project: &mut Project,
        selection: SelectionState,
        state: &mut u64,
    ) -> SelectionState {
        std::mem::swap(project, &mut self.project);
        std::mem::swap(state, &mut self.state);
        let mut previous = std::mem::replace(&mut self.selection, selection);
        if matches!(self.note_selection, NoteSelection::Preserve)
            && previous.track == self.selection.track
            && previous.reference == self.selection.reference
            && !self.selection.group_focus
            && !self.selection.track_focus
        {
            previous.notes.clone_from(&self.selection.notes);
        }
        previous
    }
}

#[derive(Default)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    pending: Option<Entry>,
    state: u64,
    saved: u64,
    imported_unsaved: bool,
    next: u64,
}
impl History {
    pub fn is_editing(&self) -> bool {
        self.pending.is_some()
    }
    pub(super) fn pending_project(&self) -> Option<&Project> {
        self.pending.as_ref().map(|entry| &entry.project)
    }
    pub fn begin(&mut self, project: &Project, selection: SelectionState, label: &str) {
        if self.pending.is_none() {
            self.pending = Some(Entry {
                project: project.clone(),
                selection,
                state: self.state,
                label: label.into(),
                note_selection: NoteSelection::Restore,
                repeat: None,
                retake: None,
            });
        }
    }
    pub(super) fn mark_retake(&mut self, group: &str, notes: impl Iterator<Item = EntityId>) {
        if let Some(entry) = &mut self.pending {
            entry.retake = Some((group.to_owned(), notes.collect()));
        }
    }
    pub(super) fn auditioning(&self, group: &str, notes: impl Iterator<Item = EntityId>) -> bool {
        self.undo
            .last()
            .and_then(|entry| entry.retake.as_ref())
            .is_some_and(|(id, created)| id == group && notes.eq(created.iter().copied()))
    }
    pub(super) fn mark_repeat(
        &mut self,
        reference: EntityId,
        visible: &BTreeSet<EntityId>,
        notes: BTreeSet<EntityId>,
    ) {
        if let Some(entry) = self.undo.last_mut() {
            entry.repeat = Some(Box::new(PartialRepeat { reference, visible: visible.clone(), notes }));
        }
    }
    pub(super) fn repeat_selection<'a>(
        &'a self,
        reference: Option<EntityId>,
        visible: &'a BTreeSet<EntityId>,
    ) -> &'a BTreeSet<EntityId> {
        self.undo
            .last()
            .and_then(|e| e.repeat.as_ref())
            .filter(|r| Some(r.reference) == reference && &r.visible == visible)
            .map_or(visible, |r| &r.notes)
    }
    pub(super) fn clear_redo_notes(&mut self) {
        if let Some(entry) = &mut self.pending {
            entry.note_selection = NoteSelection::ClearOnRedo;
        }
    }
    pub(super) fn keep_selected_notes(&mut self) {
        if let Some(entry) = &mut self.pending {
            entry.note_selection = NoteSelection::Preserve;
        }
    }
    pub(super) fn advance(&mut self) {
        self.redo.clear();
        self.next += 1;
        self.state = self.next;
    }
    pub fn finish(&mut self, project: &mut Project) -> bool {
        if let Some(entry) = &self.pending {
            project.preserve_track_order(&entry.project);
        }
        self.finish_ordered(project)
    }
    pub(super) fn finish_ordered(&mut self, project: &Project) -> bool {
        let Some(entry) = self.pending.take() else {
            return false;
        };
        if entry.project == *project {
            return false;
        }
        self.undo.push(entry);
        self.advance();
        if self.undo.len() > 128 {
            self.undo.remove(0);
        }
        true
    }
    pub fn cancel(&mut self, project: &mut Project) -> Option<SelectionState> {
        let entry = self.pending.take()?;
        *project = entry.project;
        Some(entry.selection)
    }
    pub fn coalesce_previous(&mut self) {
        if self.undo.len() < 2 {
            return;
        }
        let last = self.undo.last().unwrap();
        if last.state == self.saved {
            return;
        }
        self.undo.pop();
    }
    pub fn dirty(&self, project: &Project) -> bool {
        self.imported_unsaved
            || self.state != self.saved
            || self.pending.as_ref().is_some_and(|e| e.project != *project)
    }
    pub fn mark_saved(&mut self) {
        self.saved = self.state;
        self.imported_unsaved = false;
    }
    pub fn mark_unsaved(&mut self) {
        self.imported_unsaved = true;
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo_label(&self) -> &str {
        self.undo.last().map_or("", |e| e.label.as_str())
    }
    pub fn undo(&mut self, project: &mut Project, selection: SelectionState) -> Option<SelectionState> {
        self.finish(project);
        let mut entry = self.undo.pop()?;
        let mut selection = selection;
        if matches!(entry.note_selection, NoteSelection::ClearOnRedo) {
            selection.notes.clear();
        }
        let restored = entry.exchange(project, selection, &mut self.state);
        self.redo.push(entry);
        Some(restored)
    }
    pub fn redo(&mut self, project: &mut Project, selection: SelectionState) -> Option<SelectionState> {
        let mut entry = self.redo.pop()?;
        let restored = entry.exchange(project, selection, &mut self.state);
        self.undo.push(entry);
        Some(restored)
    }
}
