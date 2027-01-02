use super::Editor;
use crate::model::{Group, Note, tuning::Tuning, pitch::PitchControl};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq)]
pub enum Retune {
    Preserve,
    Snap,
    Degrees,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Scope {
    Project,
    Track,
    Inherit,
    Bypass,
}

impl Editor {
    pub fn tuning(&self) -> Option<&Tuning> {
        self.project.tuning_for(self.current_track())
    }
    pub fn change_tuning(
        &mut self,
        scope: Scope,
        value: Option<Tuning>,
        mode: Retune,
        follow: bool,
    ) -> Result<(), String> {
        if let Some(t) = &value {
            t.validate()?
        }
        let mut next = self.project.clone();
        if scope == Scope::Project {
            next.tuning = value
        } else {
            let track = next
                .tracks
                .iter_mut()
                .find(|t| t.id == self.track)
                .ok_or("Select a track")?;
            track.bypass_tuning = scope == Scope::Bypass;
            track.tuning = if scope == Scope::Track { value } else { None };
        }
        let mut changes = BTreeMap::new();
        for (before, after) in self.project.tracks.iter().zip(&next.tracks) {
            let old = self.project.tuning_for(before);
            let new = next.tuning_for(after);
            for r in after.references() {
                if let Some((_, other)) = changes.insert(r.group_id.clone(), (old, new))
                    && other != new
                {
                    return Err("Linked groups need the same tuning. Unlink the group before changing this track.".into());
                }
            }
        }
        let plan: Vec<_> = changes
            .into_iter()
            .filter(|(_, (a, b))| a != b)
            .map(|(id, (a, b))| (id, a, b.cloned()))
            .collect();
        for (id, old, new) in plan {
            let group = next.group_mut(&id).ok_or("Missing note group")?;
            adjust(group, follow, |n| {
                let p = n.sounding();
                if !(0.0..=127.).contains(&p) {
                    return Err("Note outside supported pitch range".into());
                }
                let d = if mode == Retune::Degrees {
                    old.map_or(n.pitch - 69, |s| n.degree(s))
                } else {
                    new.as_ref().map_or(p.round() as i32 - 69, |s| s.nearest(p))
                };
                let target = new.as_ref().map_or(f64::from(d) + 69., |s| s.pitch(d));
                let fine = match mode {
                    Retune::Preserve => (p - target) * 100.,
                    Retune::Snap => 0.,
                    Retune::Degrees => n.fine(),
                };
                n.tune(new.as_ref(), d, fine);
                Ok(())
            })?;
        }
        for t in &next.tracks {
            for r in t.visible_references() {
                if let Some(g) = next.group(&r.group_id)
                    && g.notes.iter().any(|n| {
                        !(0.0..=127.).contains(&(n.sounding() + f64::from(r.pitch_offset)))
                    })
                {
                    return Err(
                        "A transposed group would be outside the supported pitch range".into(),
                    );
                }
            }
        }
        self.begin("Change tuning");
        self.project = next;
        self.finish();
        Ok(())
    }
    pub fn tune_selection(
        &mut self,
        steps: i32,
        cents: f64,
        absolute: bool,
        follow: bool,
    ) -> Result<(), String> {
        self.tune_notes(self.selected.clone(), steps, cents, absolute, follow)
    }
    pub(crate) fn tune_notes(
        &mut self,
        selected: std::collections::BTreeSet<crate::model::EntityId>,
        steps: i32,
        cents: f64,
        absolute: bool,
        follow: bool,
    ) -> Result<(), String> {
        if !cents.is_finite() {
            return Err("Invalid cents".into());
        }
        if selected.is_empty() {
            return Err("Select notes first".into());
        }
        let tuning = self.tuning();
        let mut group = self.group().ok_or("Select a note group")?.clone();
        adjust(&mut group, follow, |n| {
            if selected.contains(&n.id) {
                if steps != 0 {
                    if let Some(s) = tuning {
                        n.tune(Some(s), n.degree(s).saturating_add(steps), n.fine())
                    } else {
                        n.pitch = n.pitch.saturating_add(steps)
                    }
                }
                n.set_fine(if absolute { cents } else { n.fine() + cents });
            }
            Ok(())
        })?;
        for reference in self
            .project
            .tracks
            .iter()
            .flat_map(|t| t.references())
            .filter(|r| r.group_id == group.uuid)
        {
            if group.notes.iter().any(|n| {
                selected.contains(&n.id)
                    && !(0.0..=127.).contains(&n.transposed(reference.pitch_offset))
            }) {
                return Err("Tuned note outside the range of a linked group".into());
            }
        }
        self.begin("Tune notes");
        *self.group_mut().unwrap() = group;
        self.finish();
        Ok(())
    }
}
fn adjust(
    group: &mut Group,
    follow: bool,
    mut edit: impl FnMut(&mut Note) -> Result<(), String>,
) -> Result<(), String> {
    let mut moves = Vec::new();
    for n in &mut group.notes {
        let before = n.sounding();
        edit(n)?;
        if !(0.0..=127.).contains(&n.sounding())
            || !(0..=127).contains(&n.pitch)
            || !(0.0..=127.).contains(&n.base())
        {
            return Err("Tuning would put a note outside the supported pitch range".into());
        }
        if follow {
            moves.push((
                n.onset,
                n.onset.saturating_add(n.duration),
                before,
                n.sounding() - before,
            ))
        }
    }
    if follow {
        moves.sort_by_key(|n| n.0);
        let longest = moves
            .iter()
            .map(|n| n.1.saturating_sub(n.0))
            .max()
            .unwrap_or(0);
        let shift = |pos: i64, value: f64| -> Result<f64, String> {
            let start = moves.partition_point(|n| n.0 <= pos.saturating_sub(longest));
            let end = moves.partition_point(|n| n.0 <= pos);
            let delta = moves[start..end]
                .iter()
                .filter(|n| n.1 > pos)
                .min_by(|a, b| (a.2 - value).abs().total_cmp(&(b.2 - value).abs()))
                .map_or(0., |n| n.3);
            if delta != 0. && !(0.0..=127.).contains(&(value + delta)) {
                return Err("Pitch control outside supported range".into());
            }
            Ok(delta)
        };
        for control in &mut group.pitch_controls {
            match control {
                PitchControl::Point(p) => p.pitch += shift(p.pos, p.pitch)?,
                PitchControl::Curve(c) => {
                    let base = shift(c.pos, c.pitch)?;
                    for (dt, v) in &mut c.points {
                        *v += shift(c.pos.saturating_add(*dt), c.pitch + *v)? - base;
                    }
                    c.pitch += base;
                }
                _ => {}
            }
        }
    }
    Ok(())
}
