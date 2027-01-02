use super::{Editor, clipboard::curves::shift_control, tracks::renew_group};
use crate::model::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

struct Clip<'a> {
    reference: &'a GroupRef,
    source: &'a Group,
    start: i64,
    end: i64,
}

impl<'a> Clip<'a> {
    fn read(project: &'a Project, reference: &'a GroupRef) -> Option<Self> {
        let source = project.group(&reference.group_id)?;
        let start = reference.blick_absolute_begin;
        let end = if reference.blick_absolute_end < 0 {
            source
                .notes
                .iter()
                .filter_map(|n| reference.note_range(n))
                .map(|(_, end)| end)
                .max()?
        } else {
            reference.blick_absolute_end
        };
        (end > start).then_some(Self {
            reference,
            source,
            start,
            end,
        })
    }

    fn with_origin(&self, start: i64, end: i64, transpose: bool) -> Option<(GroupRef, Group)> {
        let mut reference = self.reference.clone();
        let mut group = self.source.clone();
        let shift = reference.blick_offset.checked_sub(start)?;
        let semitones = if transpose { reference.pitch_offset } else { 0 };
        for note in &mut group.notes {
            note.onset = note.onset.checked_add(shift)?;
            note.pitch = note.pitch.checked_add(semitones)?;
            if !(0..=127).contains(&note.pitch) {
                return None;
            }
        }
        for curve in group
            .parameters
            .values_mut()
            .chain(group.vocal_modes.values_mut())
        {
            translate_curve(curve, shift)?;
        }
        if let Some(curve) = &mut reference.system_pitch_delta {
            translate_curve(Arc::make_mut(curve), shift)?;
        }
        if shift != 0 || semitones != 0 {
            for control in &mut group.pitch_controls {
                shift_control(control, shift, semitones, false).ok()?;
            }
        }
        reference.blick_offset = start;
        reference.blick_absolute_begin = start;
        reference.blick_absolute_end = end;
        reference.pitch_offset -= semitones;
        Some((reference, group))
    }
}

fn translate_curve(curve: &mut Automation, shift: i64) -> Option<()> {
    for (time, _) in &mut curve.points {
        *time = time.checked_add(shift)?;
    }
    Some(())
}

fn merge_reference_fields(result: &mut Extra, other: &Extra) -> Option<()> {
    let stable = |key: &str| !matches!(key, "timestampLMR" | "timestampLRSR");
    if result
        .iter()
        .filter(|(key, _)| stable(key))
        .ne(other.iter().filter(|(key, _)| stable(key)))
    {
        return None;
    }
    for key in ["timestampLMR", "timestampLRSR"] {
        let Some(next) = other.get(key) else {
            continue;
        };
        if let Some(previous) = result.get(key) {
            if previous == next || previous.as_u64()? >= next.as_u64()? {
                continue;
            }
        }
        result.insert(key.into(), next.clone());
    }
    Some(())
}

fn trim_instrument_preroll(group: &mut Group) {
    let Some(start) = group.notes.iter().map(|n| n.onset).min() else {
        return;
    };
    for lane in ["vibratoEnv", "loudness", "breathiness"] {
        if let Some(curve) = group.parameters.get_mut(lane) {
            curve.points.retain(|point| point.0 >= start);
        }
    }
}

fn combine_curves(
    existing: &mut BTreeMap<String, Automation>,
    incoming: BTreeMap<String, Automation>,
) -> Option<()> {
    for (key, mut addition) in incoming {
        let Some(curve) = existing.get_mut(&key) else {
            existing.insert(key, addition);
            continue;
        };
        if curve.mode != addition.mode || curve.extra != addition.extra {
            return None;
        }
        curve.points.append(&mut addition.points);
        curve.points.sort_by_key(|point| point.0);
        if curve
            .points
            .windows(2)
            .any(|pair| pair[0].0 == pair[1].0 && pair[0].1 != pair[1].1)
        {
            return None;
        }
        curve.points.dedup();
    }
    Some(())
}

impl Editor {
    pub fn reference_by_id(&self, id: EntityId) -> Option<(&Track, &GroupRef)> {
        self.project.tracks.iter().find_map(|track| {
            Some((
                track,
                track.references().find(|reference| reference.id == id)?,
            ))
        })
    }

    pub fn is_editable_group(&self, id: EntityId) -> bool {
        self.reference_by_id(id).is_some_and(|(track, r)| {
            !track.is_instrumental()
                && track.visible_references().any(|item| item.id == id)
                && self.project.group(&r.group_id).is_some()
        })
    }

    pub fn group_targets(&self, track: EntityId, id: EntityId) -> Vec<EntityId> {
        match self.selected_groups.contains(&(track, id)) {
            true => self.selected_groups.iter().map(|entry| entry.1).collect(),
            false => vec![id],
        }
    }

    pub(super) fn beat_limits(&self, at: i64) -> (i64, i64) {
        let time = &self.project.time;
        let (bar, downbeat) = time.bar_at(at);
        let width = (4 * QUARTER / i64::from(time.meter_at(bar).denominator.max(1))).max(1);
        let offset = at.saturating_sub(downbeat).rem_euclid(width);
        let floor = at.saturating_sub(offset);
        (
            floor,
            if offset == 0 {
                at
            } else {
                floor.saturating_add(width)
            },
        )
    }

    fn clip_envelope(&self, track: &Track, clips: &[Clip<'_>]) -> Option<(i64, i64)> {
        let first = clips.first()?;
        let last = clips.last()?;
        let (begin, end) = if track.is_instrument() {
            (first.start, last.end)
        } else {
            (
                self.beat_limits(first.start).0,
                self.beat_limits(last.end).1,
            )
        };
        for other in track.visible_references() {
            if clips.iter().any(|c| c.reference.id == other.id) {
                continue;
            }
            if let Some(other) = Clip::read(&self.project, other) {
                if other.start < end && other.end > begin {
                    return None;
                }
            }
        }
        Some((begin, end))
    }

    fn split_location(&self, id: EntityId, at: i64) -> Option<(i64, i64, i64)> {
        let (track, reference) = self.reference_by_id(id)?;
        if !self.is_editable_group(id) {
            return None;
        }
        let clip = Clip::read(&self.project, reference)?;
        if at <= clip.start || at >= clip.end {
            return None;
        }
        let (begin, end) = self.clip_envelope(track, std::slice::from_ref(&clip))?;
        if track.is_instrument() {
            return Some((begin, at, end));
        }
        let mut expanded = reference.clone();
        expanded.blick_absolute_begin = begin;
        expanded.blick_absolute_end = end;
        if clip
            .source
            .notes
            .iter()
            .any(|n| expanded.note_range(n) != reference.note_range(n))
        {
            return None;
        }
        let mut ranges: Vec<_> = clip
            .source
            .notes
            .iter()
            .filter_map(|n| reference.note_range(n))
            .collect();
        if ranges.is_empty() {
            return Some((begin, at, end));
        }
        ranges.sort_unstable();
        let mut gaps = Vec::new();
        let mut occupied_until = None;
        for (onset, release) in ranges {
            if let Some(previous) = occupied_until {
                if onset >= previous {
                    gaps.push((previous, onset));
                }
            }
            occupied_until = Some(occupied_until.unwrap_or(release).max(release));
        }
        let nearest = gaps
            .into_iter()
            .filter_map(|(lo, hi)| {
                let first = self.beat_limits(lo).1;
                let last = self.beat_limits(hi).0;
                if first > last {
                    return None;
                }
                let (down, up) = self.beat_limits(at.clamp(first, last));
                [down, up]
                    .into_iter()
                    .filter(|&tick| tick >= first && tick <= last)
                    .min_by_key(|tick| (tick.abs_diff(at), *tick))
            })
            .min_by_key(|tick| (tick.abs_diff(at), *tick))?;
        Some((begin, nearest, end))
    }

    pub fn can_split_group(&self, id: EntityId, at: i64) -> bool {
        self.split_location(id, at).is_some()
    }

    pub fn selected_note_split(&self) -> Option<(EntityId, i64)> {
        let reference = self.active_ref()?;
        let group = self.group()?;
        let first_selected = group
            .notes
            .iter()
            .filter(|n| self.selected.contains(&n.id))
            .filter_map(|n| reference.note_range(n))
            .map(|span| span.0)
            .min()?;
        let (_, beat, _) = self.split_location(reference.id, first_selected)?;
        if beat > first_selected
            || group
                .notes
                .iter()
                .filter_map(|n| reference.note_range(n))
                .any(|(start, end)| start < first_selected && end > beat)
        {
            return None;
        }
        Some((reference.id, beat))
    }

    pub fn split_group(&mut self, id: EntityId, at: i64) {
        let Some((begin, cut, end)) = self.split_location(id, at) else {
            return;
        };
        let Some((track, source)) = self.reference_by_id(id) else {
            return;
        };
        let track_id = track.id;
        let Some(clip) = Clip::read(&self.project, source) else {
            return;
        };
        let instrument = track.is_instrument();
        let mut right_origin = cut;
        let mut curve_boundary = cut;
        if instrument {
            let mut crossing = None::<i64>;
            let mut next = None::<i64>;
            for n in &clip.source.notes {
                if source.note_range(n).is_none() {
                    continue;
                }
                let start = source.blick_offset.saturating_add(n.onset);
                let end = start.saturating_add(n.duration);
                if start >= cut {
                    next = Some(next.map_or(start, |old| old.min(start)));
                } else if end > cut {
                    crossing = Some(crossing.map_or(start, |old| old.min(start)));
                    curve_boundary = curve_boundary.max(end);
                }
            }
            right_origin = crossing.or(next).unwrap_or(cut);
            curve_boundary = next.unwrap_or(curve_boundary);
        }
        let mut pieces = Vec::new();
        for (left, right) in [(begin, cut), (cut, end)] {
            let origin = match (instrument, left == begin) {
                (true, true) => source.blick_offset,
                (true, false) => right_origin,
                _ => left,
            };
            let Some((mut r, mut g)) = clip.with_origin(origin, right, false) else {
                return;
            };
            r.blick_absolute_begin = left;
            let Some(local_cut) = cut.checked_sub(origin) else {
                return;
            };
            let outside = g
                .notes
                .iter()
                .filter(|n| (n.onset < local_cut) != (left == begin))
                .map(|n| n.id)
                .collect();
            super::note_links::delete(&mut g.notes, &outside);
            if instrument {
                let Some(local_boundary) = curve_boundary.checked_sub(origin) else {
                    return;
                };
                for curve in g.parameters.values_mut().chain(g.vocal_modes.values_mut()) {
                    curve
                        .points
                        .retain(|(time, _)| (*time < local_boundary) == (left == begin));
                }
            }
            if left == cut {
                if instrument {
                    let base = g
                        .name
                        .rsplit_once(' ')
                        .and_then(|(stem, n)| n.parse::<usize>().ok().map(|i| (stem, i)))
                        .unwrap_or((&g.name, 1));
                    let occupied: BTreeSet<_> = track
                        .visible_references()
                        .filter_map(|r| self.project.group(&r.group_id))
                        .map(|group| group.name.as_str())
                        .collect();
                    g.name = (base.1.checked_add(1).unwrap_or(2)..)
                        .map(|i| format!("{} {}", base.0, i))
                        .find(|name| !occupied.contains(name.as_str()))
                        .unwrap();
                } else {
                    g.name.push_str("_R");
                }
            }
            pieces.push((r, g));
        }
        self.replace_clips(track_id, &[id], pieces, instrument, "Split Group");
    }

    fn merged_clip(&self) -> Option<(EntityId, Vec<EntityId>, GroupRef, Group)> {
        let &(track_id, _) = self.selected_groups.first()?;
        if self.selected_groups.len() < 2
            || self.selected_groups.iter().any(|(t, _)| *t != track_id)
        {
            return None;
        }
        let track = self
            .project
            .tracks
            .iter()
            .find(|t| t.id == track_id && !t.is_instrumental())?;
        let mut clips = Vec::new();
        for (_, id) in &self.selected_groups {
            let r = track.visible_references().find(|r| r.id == *id)?;
            clips.push(Clip::read(&self.project, r)?);
        }
        clips.sort_by_key(|item| item.start);
        if clips.windows(2).any(|pair| pair[1].start < pair[0].end) {
            return None;
        }
        let (begin, end) = self.clip_envelope(track, &clips)?;
        let first = &clips[0];
        let origin = if track.is_instrument() {
            first.reference.blick_offset
        } else {
            begin
        };
        let (mut result, mut merged) = first.with_origin(origin, end, true)?;
        result.blick_absolute_begin = begin;
        let ids = clips.iter().map(|clip| clip.reference.id).collect();
        for clip in &clips {
            let reference = clip.reference;
            merge_reference_fields(&mut result.extra, &reference.extra)?;
            if reference.database != result.database
                || reference.mute != result.mute
                || clip.source.extra != merged.extra
                || reference
                    .system_pitch_delta
                    .as_ref()
                    .is_some_and(|c| !c.points.is_empty())
            {
                return None;
            }
            for note in &clip.source.notes {
                let start = reference.blick_offset.checked_add(note.onset)?;
                let stop = start.checked_add(note.duration)?;
                let visible = reference.note_range(note)?;
                if start < begin || stop > end {
                    return None;
                }
                if visible != (start, stop)
                    && clips
                        .iter()
                        .filter(|c| c.reference.id != reference.id)
                        .any(|other| {
                            other.source.notes.iter().any(|n| {
                                let at =
                                    i128::from(other.reference.blick_offset) + i128::from(n.onset);
                                at < i128::from(stop)
                                    && i128::from(start) < at + i128::from(n.duration)
                            })
                        })
                {
                    return None;
                }
            }
        }
        if track.is_instrument() {
            trim_instrument_preroll(&mut merged);
        }
        for clip in clips.iter().skip(1) {
            let (_, mut next) = clip.with_origin(origin, end, true)?;
            if track.is_instrument() {
                trim_instrument_preroll(&mut next);
            }
            merged.notes.append(&mut next.notes);
            combine_curves(&mut merged.parameters, next.parameters)?;
            combine_curves(&mut merged.vocal_modes, next.vocal_modes)?;
            for control in next.pitch_controls {
                if !merged.pitch_controls.contains(&control) {
                    merged.pitch_controls.push(control)
                }
            }
        }
        merged.notes.sort_by_key(|n| (n.onset, n.pitch));

        result.blick_absolute_end = end;
        Some((track_id, ids, result, merged))
    }

    pub fn can_merge_groups(&self) -> bool {
        self.merged_clip().is_some()
    }

    pub fn merge_selected_groups(&mut self) {
        if let Some((track, ids, clip, mut data)) = self.merged_clip() {
            data.name = crate::i18n::t("Merged Group").into();
            self.replace_clips(track, &ids, vec![(clip, data)], false, "Merge Groups");
        }
    }

    fn replace_clips(
        &mut self,
        track_id: EntityId,
        removed: &[EntityId],
        pieces: Vec<(GroupRef, Group)>,
        keep_left: bool,
        label: &str,
    ) {
        let Some(index) = self.project.tracks.iter().position(|t| t.id == track_id) else {
            return;
        };
        let remove: BTreeSet<_> = removed.iter().copied().collect();
        let previous = self.project.tracks[index]
            .references()
            .filter(|r| remove.contains(&r.id))
            .map(|r| r.group_id.clone())
            .collect::<Vec<_>>();
        let existing_left = pieces.first().filter(|_| keep_left).and_then(|(first, _)| {
            let shared = self
                .project
                .tracks
                .iter()
                .flat_map(Track::references)
                .any(|r| r.id != first.id && r.group_id == first.group_id);
            if shared {
                None
            } else {
                self.project
                    .library
                    .iter()
                    .position(|g| g.uuid == first.group_id)
            }
        });
        self.begin(label);
        let track = &mut self.project.tracks[index];
        if remove.contains(&track.main_ref.id) {
            let empty = Group::new("main");
            let mut replacement = GroupRef::new(&empty, -1);
            replacement.database = track.main_ref.database.clone();
            replacement.extra = track.main_ref.extra.clone();
            replacement
                .extra
                .insert("takes".into(), TakeSet::default().to_value());
            track.main_ref = replacement;
            self.project
                .library
                .push(std::mem::replace(&mut track.main_group, empty));
        }
        let insertion = track
            .groups
            .iter()
            .position(|r| remove.contains(&r.id))
            .unwrap_or(track.groups.len());
        track.groups.retain(|r| !remove.contains(&r.id));
        let mut references = Vec::new();
        for (i, (mut reference, mut group)) in pieces.into_iter().enumerate() {
            if i == 0
                && let Some(index) = existing_left
            {
                self.project.library[index] = group;
            } else {
                renew_group(&mut group);
                reference.group_id.clone_from(&group.uuid);
                if i != 0 || !keep_left {
                    reference.renew_identity();
                }
                self.project.library.push(group);
            }
            references.push(reference);
        }
        self.reference = references.first().map(|r| r.id);
        self.selected_groups = self
            .reference
            .map(|id| (track_id, id))
            .into_iter()
            .collect();
        track.groups.splice(insertion..insertion, references);
        self.remove_unreferenced_groups(&previous);
        self.selected.clear();
        self.track = track_id;
        self.group_focus = true;
        self.finish();
    }

    pub fn groups_muted(&self, ids: &[EntityId]) -> bool {
        !ids.is_empty()
            && ids
                .iter()
                .all(|&id| matches!(self.reference_by_id(id),Some((_,r)) if r.mute))
    }

    pub fn toggle_group_mute(&mut self, ids: &[EntityId]) {
        let selected: BTreeSet<_> = ids.iter().copied().collect();
        let mute = {
            let mut states = self
                .project
                .tracks
                .iter()
                .flat_map(|t| t.references())
                .filter(|r| selected.contains(&r.id))
                .map(|r| r.mute);
            let Some(first) = states.next() else { return };
            !(first && states.all(|state| state))
        };
        self.begin(if mute { "Mute Group" } else { "Unmute Group" });
        for t in &mut self.project.tracks {
            for r in std::iter::once(&mut t.main_ref).chain(t.groups.iter_mut()) {
                if selected.contains(&r.id) {
                    r.mute = mute
                }
            }
        }
        self.finish();
    }
}

use crate::synthesis::voice::{VoiceFamily, VoiceRevision};
pub const VOICE_PRESET_KEYS: [&str; 3] = ["voice", "voicePresetName", "rynthvExperiments"];
pub type VoicePreset = serde_json::Map<String, serde_json::Value>;

impl Editor {
    fn locate_reference(&self, id: EntityId) -> Option<(usize, Option<usize>)> {
        self.project
            .tracks
            .iter()
            .enumerate()
            .find_map(|(t, track)| {
                if track.main_ref.id == id {
                    return Some((t, None));
                }
                track
                    .groups
                    .iter()
                    .position(|r| r.id == id)
                    .map(|g| (t, Some(g)))
            })
    }
    fn reference_mut(&mut self, id: EntityId) -> Option<&mut GroupRef> {
        let (t, g) = self.locate_reference(id)?;
        let track = &mut self.project.tracks[t];
        Some(match g {
            Some(g) => &mut track.groups[g],
            None => &mut track.main_ref,
        })
    }
    /// Note clips, including visible track-owned content, support group commands.
    pub fn is_group_linked(&self, id: EntityId) -> bool {
        let Some((_, reference)) = self.reference_by_id(id) else {
            return false;
        };
        self.project
            .tracks
            .iter()
            .flat_map(Track::references)
            .filter(|r| r.group_id == reference.group_id)
            .count()
            > 1
    }
    /// Group ids shared by the currently selected groups' linked references.
    /// Used to mark every linked group while any one of them is selected.
    pub fn selected_group_link_ids(&self) -> BTreeSet<String> {
        if (self.group_focus && self.selected_groups.is_empty())
            || (!self.group_focus && self.reference.is_none())
        {
            return BTreeSet::new();
        }
        let mut counts = BTreeMap::<&str, usize>::new();
        let mut selected = BTreeSet::new();
        for track in &self.project.tracks {
            for reference in track.references() {
                *counts.entry(&reference.group_id).or_default() += 1;
                let active = if self.group_focus {
                    self.selected_groups.contains(&(track.id, reference.id))
                } else {
                    self.reference == Some(reference.id)
                };
                if active {
                    selected.insert(reference.group_id.as_str());
                }
            }
        }
        selected
            .into_iter()
            .filter(|id| counts[id] > 1)
            .map(str::to_owned)
            .collect()
    }
    /// References a group command applies to: the whole group selection when the
    /// clicked group is part of it, otherwise only the clicked group.
    pub(crate) fn reference_end(&self, reference: &GroupRef) -> i64 {
        if reference.blick_absolute_end >= 0 {
            return reference.blick_absolute_end;
        }
        self.project
            .group(&reference.group_id)
            .and_then(|g| {
                g.notes
                    .iter()
                    .filter_map(|n| reference.note_range(n).map(|r| r.1))
                    .max()
            })
            .unwrap_or(reference.blick_absolute_begin)
    }
    pub fn unlink_groups(&mut self, ids: &[EntityId]) {
        let ids: Vec<_> = ids
            .iter()
            .copied()
            .filter(|id| self.is_editable_group(*id) && self.is_group_linked(*id))
            .collect();
        if ids.is_empty() {
            return;
        }
        self.begin("Unlink Group");
        for id in ids {
            self.prepare_group_edit(id);
            if !self.is_group_linked(id) {
                continue;
            }
            let group_id = self.reference_by_id(id).unwrap().1.group_id.clone();
            let Some(mut group) = self.project.group(&group_id).cloned() else {
                continue;
            };
            let old_ids: Vec<_> = group.notes.iter().map(|note| note.id).collect();
            renew_group(&mut group);
            if self.reference == Some(id) {
                self.selected = old_ids
                    .iter()
                    .zip(&group.notes)
                    .filter(|(old_id, _)| self.selected.contains(old_id))
                    .map(|(_, note)| note.id)
                    .collect();
            }
            let uuid = group.uuid.clone();
            self.project.library.push(group);
            let reference = self.reference_mut(id).unwrap();
            reference.group_id = uuid;
            reference.system_pitch_delta = None;
        }
        self.finish();
    }

    /// Mutes the references, or unmutes them when all of them are already muted.
    pub fn set_group_voice(
        &mut self,
        ids: &[EntityId],
        singer: Option<(&str, &str, VoiceRevision, VoiceFamily)>,
    ) {
        self.begin("Set Voice");
        for id in ids {
            self.prepare_group_edit(*id);
            let Some(reference) = self.reference_mut(*id) else {
                continue;
            };
            match singer {
                Some(_) => super::voice::write_singer(&mut reference.database, singer),
                None => reference.database = serde_json::json!({}),
            }
        }
        self.finish();
    }

    pub fn copy_voice_preset(&self, id: EntityId) -> Option<VoicePreset> {
        let (_, reference) = self.reference_by_id(id)?;
        Some(
            VOICE_PRESET_KEYS
                .iter()
                .filter_map(|k| {
                    reference
                        .extra
                        .get(*k)
                        .map(|v| ((*k).to_owned(), v.clone()))
                })
                .collect(),
        )
    }
    pub fn paste_voice_preset(&mut self, ids: &[EntityId], preset: &VoicePreset) {
        self.begin("Paste Voice Preset");
        for id in ids {
            self.prepare_group_edit(*id);
            if let Some(reference) = self.reference_mut(*id) {
                for key in VOICE_PRESET_KEYS {
                    match preset.get(key) {
                        Some(value) => reference.extra.insert(key.into(), value.clone()),
                        None => reference.extra.remove(key),
                    };
                }
            }
        }
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_empty_linked_group_does_not_crash() {
        let mut project = Project::default();
        let empty = Group::new("empty");
        let mut first = GroupRef::new(&empty, 0);
        first.blick_absolute_begin = 0;
        first.blick_absolute_end = QUARTER * 4;
        first
            .extra
            .insert("voice".into(), serde_json::json!({ "choirNumStems": 6 }));
        let first_id = first.id;

        let mut second = GroupRef::new(&empty, 0);
        second.blick_absolute_begin = QUARTER * 8;
        second.blick_absolute_end = QUARTER * 12;

        project.tracks[0].groups = vec![first, second];
        project.library.push(empty);
        let mut editor = Editor::new(project);

        editor.split_group(first_id, QUARTER * 2);
        assert_eq!(editor.project.tracks[0].groups.len(), 3);
        let left_ref = &editor.project.tracks[0].groups[0];
        let right_ref = &editor.project.tracks[0].groups[1];
        assert_ne!(left_ref.group_id, right_ref.group_id);
        assert_eq!(
            left_ref
                .extra
                .get("voice")
                .and_then(|v| v.get("choirNumStems"))
                .and_then(serde_json::Value::as_i64),
            Some(6)
        );
        assert_eq!(
            right_ref
                .extra
                .get("voice")
                .and_then(|v| v.get("choirNumStems"))
                .and_then(serde_json::Value::as_i64),
            Some(6)
        );
    }
}
