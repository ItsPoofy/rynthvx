use super::Editor;
use crate::model::EntityId;

impl Editor {
    pub fn switch_track_type(&mut self, track_id: EntityId) -> Result<(), String> {
        self.finish();
        let index = self
            .project
            .tracks
            .iter()
            .position(|track| track.id == track_id)
            .ok_or("Track no longer exists")?;
        if self.project.tracks[index].is_instrumental() {
            return Err("Audio tracks cannot be switched to voice or instrument tracks".into());
        }
        let targets = self.track_edit_targets(track_id);
        let to_instrument = !self.project.tracks[index].is_instrument();
        let label = if !to_instrument {
            "Switch to Voice Track"
        } else {
            "Switch to Instrument Track"
        };
        let mut updates = Vec::new();
        for (index, track) in self.project.tracks.iter().enumerate() {
            if targets.contains(&track.id)
                && !track.is_instrumental()
                && track.is_instrument() != to_instrument
            {
                let mut next = track.clone();
                next.switch_note_track_type()?;
                updates.push((index, next));
            }
        }
        self.begin(label);
        for (index, track) in updates {
            self.project.tracks[index] = track;
        }
        self.finish();
        Ok(())
    }
}
