# 1.6.0

## Changes

- Added experimental microtonal editing with project and track tunings, custom temperaments, Scala and MIDI tuning imports, a tuning-aware piano roll, and per-note fine tuning.
- Added microtonal MIDI and MPE import/export, MusicXML pitch support, and tuning support in the VST3 and ARA plugins.
- Added experimental OpenUtau pitch editing for SV1 Manual notes, based on OpenUtau's pitch-bend and vibrato controls, with per-note switches and a default for new notes.
- Added custom character images for voices, including SV2 voicebanks.
- Added note joining, note alignment, adjustable short-gap closing, and linked-note articulation handling.
- Added automation selection for time ranges and selected notes, with commands to select or delete the related parameters.
- Added adaptive grids and separate default paste settings for voice and instrument tracks.
- Expanded shortcuts for note navigation, resource selection, editing, and parameter selection.
- Added phoneme-data selection for individual voice revisions and target-dictionary configuration for pronunciation models.
- Improved pronunciation of unfamiliar words and cross-language phoneme handling, including Italian consonant linking.
- Updated Product Manager filters, resource version selection, and startup diagnostics.
- Updated note audition sounds, instrument controls, track meters and knobs, contextual help, and settings. Unified instrument and voice card headers and refined scrollbars and toolbar docking.

## Fixes

- Preserved consonant attacks after short gaps in SV1 synthesis.
- Kept vocal automation synchronized when replaying cached audio.
- Paused playback when the selected audio output device disconnects, allowing a replacement to be selected.

[Full changelog](https://github.com/ItsPoofy/rynthvx/compare/v1.5.0...v1.6.0)
