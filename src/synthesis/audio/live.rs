mod conversion;

use super::{AudioError, AudioLayer};
use std::sync::{Arc, RwLock, RwLockReadGuard};

pub const LIVE_SAMPLE_RATE: u32 = 48_000;
pub const LIVE_BLOCK_FRAMES: usize = 24_000;
pub const LIVE_CHANNELS: usize = 2;

#[derive(Debug)]
pub(crate) enum LiveBlock {
    Pending,
    Silence,
    Pcm(Arc<[f32]>, MeterSource),
}

#[derive(Debug)]
pub(crate) enum MeterSource {
    Unassigned,
    Track(u64),
    Layers(Vec<AudioLayer>),
}

#[derive(Debug)]
pub struct LiveAudio {
    total_frames: usize,
    blocks: Vec<RwLock<LiveBlock>>,
}

impl LiveAudio {
    pub fn new(total_frames: usize) -> Self {
        let count = total_frames.div_ceil(LIVE_BLOCK_FRAMES);
        Self {
            total_frames,
            blocks: (0..count)
                .map(|_| RwLock::new(LiveBlock::Pending))
                .collect(),
        }
    }

    pub fn total_frames(&self) -> usize {
        self.total_frames
    }

    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    pub fn block_frames(&self, index: usize) -> Option<usize> {
        self.blocks.get(index).map(|_| {
            self.total_frames
                .saturating_sub(index * LIVE_BLOCK_FRAMES)
                .min(LIVE_BLOCK_FRAMES)
        })
    }

    pub fn publish(&self, index: usize, samples: Arc<[f32]>) -> Result<(), AudioError> {
        self.publish_mix(index, samples, MeterSource::Unassigned)
    }

    pub(crate) fn publish_mix(&self, index: usize, samples: Arc<[f32]>, meters: MeterSource) -> Result<(), AudioError> {
        let frames = self.block_frames(index).ok_or_else(|| {
            AudioError::InvalidPcm(format!("Live PCM block {index} is outside the timeline"))
        })?;
        if samples.len() != frames * LIVE_CHANNELS {
            return Err(AudioError::InvalidPcm(format!(
                "Live PCM block {index} requires {} stereo samples, got {}",
                frames * LIVE_CHANNELS,
                samples.len()
            )));
        }
        if samples.iter().any(|sample| !sample.is_finite()) {
            return Err(AudioError::InvalidPcm(format!(
                "Live PCM block {index} contains a nonfinite sample"
            )));
        }
        self.set(index, LiveBlock::Pcm(samples, meters))
    }

    pub(crate) fn add_to_meter(&self, track: u64, start: usize, window: &mut [[f32; 2]]) {
        let end = self.total_frames.min(start.saturating_add(window.len()));
        for index in start / LIVE_BLOCK_FRAMES..end.div_ceil(LIVE_BLOCK_FRAMES) {
            let Some(block) = self.block(index) else { continue };
            let LiveBlock::Pcm(samples, source) = &*block else { continue };
            let base = index * LIVE_BLOCK_FRAMES;
            let from = base.max(start);
            let until = end.min(base + samples.len() / LIVE_CHANNELS);
            if until <= from { continue; }
            let dest = &mut window[from-start..until-start];
            match source {
                MeterSource::Track(id) if *id == track => {
                    for (row, pair) in dest.iter_mut().zip(samples[(from-base)*LIVE_CHANNELS..].chunks_exact(LIVE_CHANNELS)) {
                        row[0] += pair[0];
                        row[1] += pair[1];
                    }
                }
                MeterSource::Layers(parts) => {
                    for part in parts.iter().filter(|s| s.track_id == track) {
                        part.add_to_meter(from, dest);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn silence(&self, index: usize) -> Result<(), AudioError> {
        self.set(index, LiveBlock::Silence)
    }

    pub(crate) fn block(&self, index: usize) -> Option<RwLockReadGuard<'_, LiveBlock>> {
        self.blocks.get(index)?.try_read().ok()
    }

    fn set(&self, index: usize, block: LiveBlock) -> Result<(), AudioError> {
        let slot = self.blocks.get(index).ok_or_else(|| {
            AudioError::InvalidPcm(format!("Live PCM block {index} is outside the timeline"))
        })?;
        let previous = {
            let mut guard = slot.write().map_err(|_| {
                AudioError::InvalidPcm(format!(
                    "Live PCM block {index} publication lock is poisoned"
                ))
            })?;
            std::mem::replace(&mut *guard, block)
        };

        drop(previous);
        Ok(())
    }
}
