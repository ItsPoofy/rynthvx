use super::{Runtime, mixer};
use crate::{model::Project, synthesis::audio::PlaybackSource};
use std::sync::Arc;

impl Runtime {
    pub fn track_meter(&self, track: u64, position: f64) -> [f32; 2] {
        if !self.desired_playing || self.recording_error.is_some() || !position.is_finite() || position <= 0.0 {
            return [0.0; 2];
        }
        const WINDOW: usize = 512;
        let end = (position * 48_000.0).round() as usize;
        let start = end.saturating_sub(WINDOW);
        let mut buffer = [[0.0; 2]; WINDOW];
        let window = &mut buffer[..end-start];
        if let Some(layer) = self.morph_meter_layer(track).or_else(|| self.effects.meter_layer(track)) {
            layer.add_to_meter(start, window);
        } else if self.instruments.mixer.tracks.contains_key(&track) {
            let layers = &self.recordings.layers;
            let first = layers.partition_point(|layer| !self.instruments.mixer.tracks.contains_key(&layer.track_id)
                || layer.track_id < track || layer.track_id == track && layer.end_frame() <= start);
            for layer in layers[first..].iter().take_while(|l| l.track_id == track && l.start_frame < end as i64) {
                layer.add_to_meter(start, window);
            }
        } else {
            for source in self.voices.values().filter_map(|v| v.live.as_deref()) {
                source.add_to_meter(track, start, window);
            }
            for layer in self.recordings.layers.iter()
                .take_while(|l| !self.instruments.mixer.tracks.contains_key(&l.track_id))
                .filter(|l| l.track_id == track) {
                layer.add_to_meter(start, window);
            }
        }
        window.iter().fold([0.0_f32; 2], |p, v| [p[0].max(v[0].abs()), p[1].max(v[1].abs())])
    }

    pub(super) fn prepare_recordings(&mut self, project: &Project) {
        match mixer::recordings(project, &self.instrumentals, &self.solo_tracks) {
            Ok(mut mix) => {
                if let Err(error)=mixer::append_instruments(&mut mix,project,&self.instruments,&self.solo_tracks){self.recording_error=Some(error);return;}
                self.recordings = mix;
                self.recording_error = None;
            }
            Err(error) => {
                self.recordings = mixer::RecordingMix::default();
                self.recording_error = Some(error);
            }
        }
    }

    pub(super) fn refresh_playback(&self) {
        let mut pending = self.recordings.pending.clone();
        let mut end = self.recordings.end;
        let plan = self.planner.plan();
        for (id, request) in &plan.requests {
            let coverage = request.coverage;
            let start = (coverage.sample_start.0.max(0) as f64 * 48_000.0
                / coverage.sample_rate as f64)
                .ceil() as usize;
            let last = (coverage.sample_end.0.max(0) as f64 * 48_000.0
                / coverage.sample_rate as f64)
                .ceil() as usize;
            end = end.max(last);
            let voice = self.routes.get(&id.reference()).and_then(|key| self.voices.get(key));
            if plan.output_controls[id].rocoflex || self.effects.contains(plan.output_controls[id].track_id) || voice.is_some_and(|v| v.live.is_some()) {
                continue;
            }

            if !self.routes.contains_key(&id.reference())
                && !self.binding_errors.contains_key(&id.reference())
                && !self.pending_voices.contains(&id.reference())
            {
                continue;
            }
            let output = &plan.output_controls[id];
            let mute = output
                .mixer
                .get("mute")
                .and_then(serde_json::Value::as_bool)
                == Some(true);
            if !mute
                && !output.reference_muted
                && (self.solo_tracks.is_empty() || self.solo_tracks.contains(&output.track_id))
            {
                pending.push(start..last);
            }
        }
        if (end == 0 && !self.metronome_enabled() && self.loop_range.is_none())
            || self.recording_error.is_some()
        {
            self.playback.clear();
        } else {
            let source = PlaybackSource::new(
                self.voices
                    .values()
                    .filter_map(|v| v.live.clone())
                    .collect(),
                self.recordings.layers.clone(),
                pending,
                end.max(self.metronome.end_frames),
            )
            .with_morphs(self.morph_playback().into_iter().chain(self.effects.playback()).collect())
            .with_metronome(Arc::clone(&self.metronome.track));
            self.playback
                .load_source(Arc::new(source), self.desired_seconds, self.desired_playing);
        }
    }
}
