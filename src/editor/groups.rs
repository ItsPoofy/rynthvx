use super::Editor;
use crate::model::*;

#[derive(Clone, Copy)]
pub enum GroupEdit {
    Move,
    Left,
    Right,
}

#[derive(Clone, Copy)]
struct ClipSpan {
    order: usize,
    start: i64,
    end: i64,
    offset: i64,
}

pub struct ClipMove {
    source: EntityId,
    primary: EntityId,
    spans: std::collections::BTreeMap<EntityId, ClipSpan>,
    instrument: bool,
    mixed: bool,
    destination: Option<EntityId>,
    shift: i64,
}

impl ClipMove {
    pub fn capture(editor: &Editor, source: EntityId, primary: EntityId) -> Self {
        let instrument = editor.current_track().is_instrument();
        let mut spans = std::collections::BTreeMap::new();
        let mut mixed = false;
        for track in &editor.project.tracks {
            for r in &track.groups {
                if (r.id == primary || editor.selected_groups.contains(&(track.id, r.id)))
                    && r.blick_absolute_end >= 0
                {
                    mixed |= track.is_instrument() != instrument;
                    spans.insert(
                        r.id,
                        ClipSpan {
                            order: spans.len(),
                            start: r.blick_absolute_begin,
                            end: r.blick_absolute_end,
                            offset: r.blick_offset,
                        },
                    );
                }
            }
        }
        Self { source, primary, spans, instrument, mixed, destination: None, shift: 0 }
    }

    pub fn update(&mut self, editor: &mut Editor, row: Option<EntityId>, delta: i64, minimum: i64) {
        let mut destination = self.destination;
        if let Some(id) = row
            && !self.mixed
            && (self.destination.is_some() || id != self.source)
            && editor
                .project
                .tracks
                .iter()
                .any(|t| t.id == id && !t.is_instrumental() && t.is_instrument() == self.instrument)
        {
            destination = Some(id);
        }
        let lower = self
            .spans
            .values()
            .map(|span| minimum.min(span.end.saturating_sub(span.start)).saturating_sub(span.end))
            .max()
            .unwrap_or(0);
        let shift = delta.max(lower);
        if destination == self.destination && shift == self.shift {
            return;
        }
        let crossing = destination != self.destination;
        let mut moved = Vec::new();
        for track in &mut editor.project.tracks {
            if let Some(previous) = self.destination
                && track.id != previous
            {
                continue;
            }
            for r in &mut track.groups {
                if let Some(span) = self.spans.get(&r.id) {
                    r.blick_absolute_begin = span.start.saturating_add(shift).max(0);
                    r.blick_absolute_end = span.end.saturating_add(shift);
                    r.blick_offset = span.offset.saturating_add(shift);
                }
            }
            if crossing && Some(track.id) != destination {
                moved.extend(track.groups.extract_if(.., |r| self.spans.contains_key(&r.id)));
            }
        }
        if crossing
            && let Some(id) = destination
            && let Some(track) = editor.project.tracks.iter_mut().find(|t| t.id == id)
        {
            editor.selected_groups.retain(|&(_, clip)| !self.spans.contains_key(&clip));
            editor.selected_groups.extend(self.spans.keys().map(|&clip| (id, clip)));
            moved.sort_unstable_by_key(|r| self.spans[&r.id].order);
            track.groups.append(&mut moved);
        }
        editor.track = destination.unwrap_or(self.source);
        editor.reference = Some(self.primary);
        self.destination = destination;
        self.shift = shift;
    }

    pub fn finish(self, editor: &mut Editor) {
        let Some(id) = self.destination else { return };
        let Some(track) = editor.project.tracks.iter_mut().find(|t| t.id == id) else { return };
        let spans = track
            .groups
            .iter()
            .filter(|r| self.spans.contains_key(&r.id))
            .map(|r| (r.blick_absolute_begin, r.blick_absolute_end))
            .collect::<Vec<_>>();
        for clip in &mut track.groups {
            if self.spans.contains_key(&clip.id) {
                continue;
            }
            let start = clip.blick_absolute_begin;
            let end = clip.blick_absolute_end;
            if let Some(edge) =
                spans.iter().filter_map(|&(a, b)| (start < a && a < end && end <= b).then_some(a)).min()
            {
                clip.blick_absolute_end = edge;
            }
        }
    }
}

impl Editor {
    pub(super) fn next_instrument_group_name(&self, track: &Track) -> String {
        let names: std::collections::BTreeSet<_> = track
            .visible_references()
            .filter_map(|r| self.project.group(&r.group_id))
            .map(|g| g.name.as_str())
            .collect();
        (1..).map(|i| crate::lformat!("Group {}", i)).find(|name| !names.contains(name.as_str())).unwrap()
    }

    pub fn insert_group(&mut self, track_id: EntityId, start: i64, duration: i64) -> EntityId {
        self.insert_group_with_origin(track_id, start, duration, start.max(0))
    }

    fn insert_group_with_origin(
        &mut self,
        track_id: EntityId,
        start: i64,
        duration: i64,
        origin: i64,
    ) -> EntityId {
        let track = self.project.tracks.iter().find(|t| t.id == track_id).expect("target track exists");
        let group = if track.is_instrument() {
            Group::new(&self.next_instrument_group_name(track))
        } else {
            Group::new(&track.name)
        };
        let mut reference = track.main_ref.clone();
        reference.renew_identity();
        reference.group_id = group.uuid.clone();
        reference.blick_absolute_begin = start.max(0);
        reference.blick_absolute_end = start.max(0).saturating_add(duration.max(1));
        reference.blick_offset = origin;
        reference.pitch_offset = 0;
        let id = reference.id;
        self.project.library.push(group);
        self.project.tracks.iter_mut().find(|t| t.id == track_id).unwrap().groups.push(reference);
        self.track = track_id;
        self.reference = Some(id);
        self.track_focus = false;
        self.track_anchor = track_id;
        self.selected.clear();
        id
    }
    fn eight_bars(&self, start: i64) -> i64 {
        let time = &self.project.time;
        let (bar, downbeat) = time.bar_at(start);
        time.bar_position(bar.saturating_add(8)).saturating_sub(downbeat).max(1)
    }

    pub fn add_group_at(&mut self, track: EntityId, at: i64) {
        let Some(owner) = self.project.tracks.iter().find(|t| t.id == track && !t.is_instrumental()) else {
            return;
        };
        let instrument = owner.is_instrument();
        let at = at.max(0);
        let (down, up) = self.beat_limits(at);
        let mut start = if instrument {
            at
        } else if at.abs_diff(down) <= up.abs_diff(at) {
            down
        } else {
            up
        };
        let mut end_limit = i64::MAX;
        for other in owner.visible_references() {
            if other.blick_absolute_end >= 0 && other.blick_absolute_end <= at {
                let edge = other.blick_absolute_end;
                start = start.max(if instrument { edge } else { self.beat_limits(edge).1 });
            } else if other.blick_absolute_begin > at {
                let edge = other.blick_absolute_begin;
                end_limit = end_limit.min(if instrument { edge } else { self.beat_limits(edge).0 });
            } else if instrument && other.contains(at) {
                return;
            }
        }
        let duration = if instrument { self.eight_bars(start) } else { 32 * QUARTER };
        let end = start.saturating_add(duration);
        let end = if instrument { end } else { self.beat_limits(end).1 }.min(end_limit);
        if end <= start {
            return;
        }
        self.begin("插入音符组");
        let origin = if instrument { 0 } else { start };
        self.insert_group_with_origin(track, start, end - start, origin);
        self.finish();
    }
    pub fn add_group(&mut self) {
        self.add_group_at(self.track, self.transport.position);
    }

    pub fn exportable_group_ref(&self) -> Option<&GroupRef> {
        let track = self.current_track();
        if track.is_instrumental() || track.is_instrument() {
            return None;
        }
        self.active_ref().filter(|r| {
            self.project
                .group(&r.group_id)
                .is_some_and(|group| group.notes.iter().any(|n| r.note_range(n).is_some()))
        })
    }

    pub fn group_at(&self, global: i64) -> Option<EntityId> {
        self.active_ref().filter(|r| r.contains(global)).map(|r| r.id).or_else(|| {
            self.current_track().visible_references().filter(|r| r.contains(global)).last().map(|r| r.id)
        })
    }

    pub(super) fn prepare_note_target(&mut self, global: i64, duration: i64) -> bool {
        if self.current_track().is_instrumental() {
            return false;
        }
        if let Some(id) = self.group_at(global) {
            if self.reference != Some(id) {
                self.reference = Some(id);
                self.selected.clear();
            }
            return true;
        }
        if self.current_track().visible_references().next().is_some() {
            return false;
        }
        let instrument = self.current_track().is_instrument();
        let start = if instrument { global / QUARTER * QUARTER } else { self.beat_limits(global).0 };
        let end = start.saturating_add(self.eight_bars(start)).max(global.saturating_add(duration.max(1)));
        let end = if instrument { end } else { self.beat_limits(end).1 };
        self.insert_group_with_origin(self.track, start, end.saturating_sub(start), 0);
        true
    }

    pub fn edit_group(
        &mut self,
        original: &GroupRef,
        destination: EntityId,
        kind: GroupEdit,
        delta: i64,
        minimum: i64,
    ) {
        let Some(source) =
            self.project.tracks.iter().position(|t| t.groups.iter().any(|r| r.id == original.id))
        else {
            return;
        };
        let Some(target) = self.project.tracks.iter().position(|t| t.id == destination) else {
            return;
        };
        if self.project.tracks[target].is_instrumental() {
            return;
        }
        let Some(index) = self.project.tracks[source].groups.iter().position(|r| r.id == original.id)
        else {
            return;
        };
        let mut updated = original.clone();
        match kind {
            GroupEdit::Move => {
                let delta = delta.max(-original.blick_absolute_begin);
                updated.blick_absolute_begin += delta;
                if updated.blick_absolute_end >= 0 {
                    updated.blick_absolute_end += delta;
                }
                updated.blick_offset += delta;
            }
            GroupEdit::Left => {
                updated.blick_absolute_begin = (original.blick_absolute_begin + delta)
                    .clamp(0, original.visible_end().saturating_sub(minimum).max(0))
            }
            GroupEdit::Right => {
                updated.blick_absolute_end = (original.visible_end().saturating_add(delta))
                    .max(original.blick_absolute_begin.saturating_add(minimum))
            }
        }
        if source == target {
            self.project.tracks[source].groups[index] = updated;
        } else {
            self.project.tracks[source].groups.remove(index);
            self.project.tracks[target].groups.push(updated);
            if self.selected_groups.remove(&(self.project.tracks[source].id, original.id)) {
                self.selected_groups.insert((destination, original.id));
            }
        }
        self.track = destination;
        self.reference = Some(original.id);
    }
    pub fn rename_group(&mut self, id: EntityId, name: String) {
        let group_id = self
            .project
            .tracks
            .iter()
            .flat_map(Track::references)
            .find(|r| r.id == id)
            .map(|r| r.group_id.clone());
        if let Some(group_id) = group_id {
            self.begin("重命名音符组");
            self.project.group_mut(&group_id).unwrap().name = name;
            self.finish();
        }
    }
    pub fn rename_track(&mut self, id: EntityId, name: String) {
        self.begin("重命名音轨");
        if let Some(track) = self.project.tracks.iter_mut().find(|t| t.id == id) {
            track.name = name;
        }
        self.finish();
    }
    pub fn reorder_track(&mut self, id: EntityId, delta: isize) {
        let Some(index) = self.project.tracks.iter().position(|t| t.id == id) else {
            return;
        };
        let target = (index as isize + delta).clamp(0, self.project.tracks.len() as isize - 1) as usize;
        if index == target {
            return;
        }
        self.begin("调整音轨顺序");
        let track = self.project.tracks.remove(index);
        self.project.tracks.insert(target, track);
        self.update_track_order();
        self.finish();
    }
    pub(super) fn update_track_order(&mut self) {
        for (index, track) in self.project.tracks.iter_mut().enumerate() {
            track.disp_order = index as i32;
        }
    }
    pub(super) fn remove_unreferenced_groups(&mut self, affected: &[String]) {
        let ids: std::collections::BTreeSet<_> =
            self.project.tracks.iter().flat_map(Track::references).map(|r| r.group_id.clone()).collect();
        self.project.library.retain(|g| !affected.contains(&g.uuid) || ids.contains(&g.uuid));
    }
}
