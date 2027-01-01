use super::Editor;
use crate::model::{EntityId, Group, Track, new_id};
use std::collections::{BTreeMap, BTreeSet};

impl Editor {
    pub fn add_instrument_track(&mut self) {
        self.begin("添加乐器音轨");
        let mut track = Track::new(self.project.tracks.len());
        track.name = format!(
            "{} {}",
            crate::i18n::t("乐器音轨"),
            self.project.tracks.iter().filter(|t| t.is_instrument()).count() + 1
        );
        track.disp_color = crate::model::TrackColor::from_rgb(72, 156, 229);
        track.instrument = Some(Default::default());
        self.track = track.id;
        self.reference = None;
        self.selected.clear();
        self.selected_tracks = BTreeSet::from([track.id]);
        self.track_anchor = track.id;
        self.track_focus = false;
        self.project.tracks.push(track);
        self.finish();
    }
    pub fn select_instrument(&mut self, entry: &crate::synthesis::instruments::Entry) {
        let id = self.track;
        if !self.current_track().is_instrument() {
            return;
        }
        self.begin("选择乐器");
        if let Some(track) = self.project.tracks.iter_mut().find(|t| t.id == id) {
            let config = track.instrument.as_mut().unwrap();
            config.selection = Some(entry.selection.clone());
            track.main_ref.database = serde_json::json!({"id":entry.selection.database_id,"version":entry.selection.revision,"name":entry.name,"backendType":"W"});
        }
        self.finish();
    }
    pub fn select_track_header(&mut self, id: EntityId, toggle: bool, range: bool) {
        let Some(index) = self.project.tracks.iter().position(|t| t.id == id) else {
            return;
        };
        self.finish();
        if range {
            let anchor =
                self.project.tracks.iter().position(|t| t.id == self.track_anchor).unwrap_or(index);
            if !toggle {
                self.selected_tracks.clear();
            }
            self.selected_tracks
                .extend(self.project.tracks[anchor.min(index)..=anchor.max(index)].iter().map(|t| t.id));
        } else if toggle {
            if !self.selected_tracks.remove(&id) {
                self.selected_tracks.insert(id);
            }
        } else {
            self.selected_tracks = BTreeSet::from([id]);
        }
        if !range {
            self.track_anchor = id;
        }
        if !(range || toggle) || !self.selected_tracks.contains(&self.track) {
            self.track = if self.selected_tracks.contains(&id) {
                id
            } else {
                self.project
                    .tracks
                    .iter()
                    .find(|t| self.selected_tracks.contains(&t.id))
                    .map_or(id, |t| t.id)
            };
            self.reference = self
                .active_ref()
                .or_else(|| self.current_track().visible_references().next())
                .map(|r| r.id);
        }
        self.selected.clear();
        self.selected_groups.clear();
        if let Some(clip) = self.reference
            && self.selected_tracks.contains(&self.track)
        {
            self.selected_groups.insert((self.track, clip));
        }
        self.group_focus = !self.selected_groups.is_empty();
        self.track_focus = true;
    }

    pub fn duplicate_tracks(&mut self, unlinked: bool) {
        let Some(last) = self.project.tracks.iter().rposition(|t| self.selected_tracks.contains(&t.id))
        else {
            return;
        };
        self.begin(if unlinked { "Duplicate Track (Unlinked)" } else { "Duplicate Track" });
        let mut copies = Vec::with_capacity(self.selected_tracks.len());
        let mut new_groups = Vec::new();
        let mut names: BTreeSet<String> = self.project.tracks.iter().map(|t| t.name.clone()).collect();
        for source in self.project.tracks.iter().filter(|t| self.selected_tracks.contains(&t.id)) {
            let mut copy = source.clone();
            copy.id = new_id();
            let base = format!("{} - {}", source.name, crate::i18n::t("复制"));
            copy.name.clone_from(&base);
            let mut suffix = 1;
            while !names.insert(copy.name.clone()) {
                copy.name = format!("{base} {suffix}");
                suffix += 1;
            }
            renew_group(&mut copy.main_group);
            copy.main_ref.renew_identity();
            copy.main_ref.group_id = copy.main_group.uuid.clone();
            let mut remap = BTreeMap::new();
            for reference in &mut copy.groups {
                reference.renew_identity();
                if !unlinked {
                    continue;
                }
                if reference.group_id == source.main_group.uuid {
                    reference.group_id.clone_from(&copy.main_group.uuid);
                    continue;
                }
                if let Some(original) = self.project.group(&reference.group_id) {
                    let replacement = remap.entry(original.uuid.as_str()).or_insert_with(|| {
                        let mut group = original.clone();
                        renew_group(&mut group);
                        let id = group.uuid.clone();
                        new_groups.push(group);
                        id
                    });
                    reference.group_id.clone_from(replacement);
                }
            }
            copies.push(copy);
        }
        self.track = copies[0].id;
        self.reference = copies[0].visible_references().next().map(|r| r.id);
        self.selected_tracks = copies.iter().map(|t| t.id).collect();
        self.project.library.extend(new_groups);
        self.project.tracks.splice(last + 1..last + 1, copies);
        self.track_anchor = self.track;
        self.selected.clear();
        self.selected_groups.clear();
        self.group_focus = false;
        self.track_focus = true;
        self.update_track_order();
        self.finish();
    }

    pub fn can_delete_tracks(&self) -> bool {
        !self.selected_tracks.is_empty()
            && self.project.tracks.iter().any(|t| !self.selected_tracks.contains(&t.id))
    }

    pub fn delete_tracks(&mut self) {
        if !self.can_delete_tracks() {
            return;
        }
        let Some(first) = self.project.tracks.iter().position(|t| self.selected_tracks.contains(&t.id))
        else {
            return;
        };
        self.begin("删除音轨");
        let mut keep = Vec::with_capacity(self.project.tracks.len());
        let mut removed = Vec::new();
        for track in self.project.tracks.drain(..) {
            if self.selected_tracks.contains(&track.id) {
                removed.push(track.main_group);
            } else {
                keep.push(track);
            }
        }
        self.project.tracks = keep;
        for group in removed {
            if self.project.tracks.iter().flat_map(Track::references).any(|r| r.group_id == group.uuid) {
                self.project.library.push(group);
            }
        }
        let next = &self.project.tracks[first.min(self.project.tracks.len() - 1)];
        self.track = next.id;
        self.reference = next.visible_references().next().map(|r| r.id);
        self.selected_tracks = BTreeSet::from([self.track]);
        self.selected.clear();
        self.selected_groups.clear();
        self.group_focus = false;
        self.track_focus = true;
        self.track_anchor = self.track;
        self.update_track_order();
        self.finish();
    }
}

pub(super) fn renew_group(group: &mut Group) {
    group.uuid = uuid::Uuid::new_v4().to_string();
    super::note_links::renew(&mut group.notes);
}
