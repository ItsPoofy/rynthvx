use crate::synthesis::{audio::RenderedAudio, rendered::Waveform};
use crate::{app::App, model::beats, ui::timeline};
use eframe::egui::*;
use std::{
    hash::{Hash, Hasher},
    sync::Arc,
};

#[derive(Clone, Copy)]
struct AudioPart<'a>(&'a Arc<RenderedAudio>);

impl Hash for AudioPart<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(self.0).hash(state);
    }
}

struct CachedWave {
    _audio: Arc<RenderedAudio>,
    peaks: Waveform,
}

#[derive(Default)]
struct WavePeaks;
impl eframe::egui::cache::ComputerMut<AudioPart<'_>, Arc<CachedWave>> for WavePeaks {
    fn compute(&mut self, part: AudioPart<'_>) -> Arc<CachedWave> {
        Arc::new(CachedWave { _audio: part.0.clone(), peaks: Waveform::new(part.0) })
    }
}
mod pitch;
fn x(app: &App, r: Rect, seconds: f64) -> f32 {
    timeline::x_at(r, &app.view.piano, beats(app.editor.project.time.position_at(seconds)))
}
pub(in crate::ui) fn show(
    app: &App,
    ui: &Ui,
    r: Rect,
    reference: &crate::model::GroupRef,
    windows: &crate::ui::group_geometry::PitchWindows,
) {
    let Some(output) = app.synthesis.instruments.outputs.get(&reference.id) else { return };
    let clip = r.intersect(ui.clip_rect());
    if !clip.is_positive() {
        return;
    }
    let seconds_at = |px| {
        app.editor.project.time.seconds_at(crate::model::ticks(timeline::beat_at(r, &app.view.piano, px)))
    };
    let mut selected = Vec::new();
    if Some(reference.id) == app.editor.reference
        && !app.piano_tool.is_pitch()
        && !app.editor.selected.is_empty()
    {
        for note in app.editor.notes().iter().filter(|note| app.editor.selected.contains(&note.id)) {
            if let Some(rect) = crate::ui::group_geometry::visible_note_rect(
                note,
                reference,
                r,
                &app.view.piano,
                app.view.top_pitch,
                app.view.row_height,
            ) {
                let ink = rect.shrink(1.0);
                if ink.is_positive() {
                    selected.push(ink);
                }
            }
        }
    }
    for voice in &output.voices {
        for span in windows.for_player(&voice.notes, seconds_at(clip.left()), seconds_at(clip.right())) {
            let bounds = Rect::from_min_max(
                pos2(x(app, r, span.start), clip.top()),
                pos2(x(app, r, span.end), clip.bottom()),
            );
            let painter = ui.painter().with_clip_rect(clip.intersect(bounds));
            pitch::draw(app, &painter, r, output.origin, &voice.players, &selected);
        }
    }
}

pub fn waveform_lane(app: &App, ui: &Ui) {
    let r = ui.max_rect();
    let canvas = Rect::from_min_max(r.min + vec2(crate::ui::timeline::GUTTER, 0.0), r.max);
    ui.painter().rect_filled(r, 0, crate::ui::theme::PANEL());
    timeline::grid(ui, canvas, &app.view.piano, &app.editor.project.time, app.view.step());
    let p = ui.painter().with_clip_rect(canvas.intersect(ui.clip_rect()));
    crate::ui::group_geometry::instrument_outline(
        app,
        &p,
        canvas,
        app.view.instrument_lanes.active.is_none(),
    );
    if let Some(output) = app.synthesis.instruments.mixer.tracks.get(&app.editor.track) {
        let color = crate::ui::track_color::TrackColors::new(app.editor.current_track()).accent.gamma_multiply(0.55);
        let seconds = |pos| {
            app.editor.project.time.seconds_at(crate::model::ticks(timeline::beat_at(
                canvas,
                &app.view.piano,
                pos,
            )))
        };
        let from = seconds(canvas.left());
        let until = seconds(canvas.right());
        let first = output.parts.partition_point(|part| part.end_seconds() <= from);
        let mut mesh = Mesh::default();
        let center_y = canvas.center().y;
        for audio in output.parts[first..].iter().take_while(|part| part.start_seconds() < until) {
            let waveform = ui.memory_mut(|m| {
                m.caches
                    .cache::<eframe::egui::cache::FrameCache<Arc<CachedWave>, WavePeaks>>()
                    .get(AudioPart(audio))
                    .clone()
            });
            let mut left = x(app, canvas, audio.start_seconds()).max(canvas.left());
            let end = x(app, canvas, audio.end_seconds()).min(canvas.right());
            let mut begin_time = seconds(left);
            p.hline(left..=end, center_y, Stroke::new(0.5, color));
            while left < end {
                let right = (left + 1.0).min(end);
                let end_time = seconds(right);
                if let Some((low, high)) = waveform.peaks.peak_range(begin_time, end_time) {
                    let half_height = canvas.height() * 0.5;
                    let top = center_y - high.clamp(0.0, 1.0) * half_height;
                    let bottom = center_y - low.clamp(-1.0, 0.0) * half_height;
                    if bottom > top {
                        mesh.add_colored_rect(Rect::from_min_max(pos2(left, top), pos2(right, bottom)), color);
                    }
                }
                left = right;
                begin_time = end_time;
            }
        }
        if !mesh.is_empty() {
            p.add(Shape::mesh(mesh));
        }
    }
    timeline::playhead_line(ui, canvas, &app.view.piano, app.editor.transport.position);
}
