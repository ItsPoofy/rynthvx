use crate::synthesis::audio::RenderedAudio;
use eframe::egui::*;
use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use std::sync::{Arc, OnceLock};

const N: usize = 1024;

struct Window {
    time: f64,
    mono: [f32; N],
    detector: [f32; N],
    bins: OnceLock<Vec<f32>>,
}
const RATE: f64 = 48_000.;
impl Window {
    fn bins(&self) -> &[f32] {
        self.bins.get_or_init(|| {
            static PLAN: OnceLock<Arc<dyn Fft<f32>>> = OnceLock::new();
            static HANN: OnceLock<[f32; N]> = OnceLock::new();
            let w = HANN.get_or_init(|| {
                std::array::from_fn(|i| {
                    0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (N - 1) as f32).cos()
                })
            });
            let mut wave = std::array::from_fn::<_, N, _>(|i| Complex32::new(self.mono[i] * w[i], 0.));
            PLAN.get_or_init(|| FftPlanner::<f32>::new().plan_fft_forward(N)).process(&mut wave);
            wave[1..N / 2]
                .iter()
                .map(|s| {
                    let amp = s.norm() * 4. / N as f32;
                    ((20. * amp.max(0.0001).log10() + 80.) / 80.).clamp(0., 1.)
                })
                .collect()
        })
    }
}

fn add(audio: &RenderedAudio, frame_start: f64, start: f64, end: f64, window: &mut [[f32; 2]; N]) {
    let lo = start.max(audio.start_seconds()).max(frame_start);
    let hi = end.min(audio.end_seconds());
    if hi <= lo {
        return;
    }
    let from = ((lo - frame_start) * RATE).round().clamp(0., N as f64) as usize;
    let to = ((hi - frame_start) * RATE).round().clamp(0., N as f64) as usize;
    let channels = audio.layout().channels();
    let rate = f64::from(audio.sample_rate());
    let first = (frame_start - audio.start_seconds()) * rate;
    for (j, out) in window[from..to].iter_mut().enumerate() {
        let pos = (first + (from + j) as f64 * rate / RATE).max(0.);
        let i = pos.floor() as usize;
        if i >= audio.frames() {
            break;
        }
        let next = (i + 1).min(audio.frames() - 1);
        let w = (pos - i as f64) as f32;
        let samples = audio.samples();
        for c in 0..2 {
            let ch = c.min(channels - 1);
            let v = samples[i * channels + ch];
            out[c] += v + (samples[next * channels + ch] - v) * w;
        }
    }
}

fn window(ui: &Ui, app: &crate::app::App, time: f64) -> Arc<Window> {
    let track = app.editor.current_track();
    let id = Id::new(("effect-inspection-signal", track.id));
    if let Some(old) = ui.data(|d| d.get_temp::<Arc<Window>>(id))
        && time >= old.time
        && time - old.time < 1. / 30.
    {
        return old;
    }
    let start = time - N as f64 / RATE;
    let mut stereo = [[0.; 2]; N];
    let marked = |t: &crate::model::Track, key: &str| {
        t.mixer.get(key).and_then(serde_json::Value::as_bool) == Some(true)
    };
    let audible = !marked(track, "mute")
        && (marked(track, "solo") || !app.editor.project.tracks.iter().any(|t| marked(t, "solo")));
    if audible && track.is_instrument() {
        if let Some(mix) = app.synthesis.instruments.mixer.tracks.get(&track.id) {
            let first = mix.parts.partition_point(|p| p.end_seconds() <= start);
            for part in mix.parts[first..].iter().take_while(|p| p.start_seconds() < time) {
                add(part, start, start, time, &mut stereo);
            }
        }
    } else if audible && app.synthesis.morph_enabled(track.id) {
        for wave in app.synthesis.morph_waveforms_in(track.id, start..time) {
            add(wave.audio(), start, start, time, &mut stereo);
        }
    } else if audible {
        let tempo = &app.editor.project.time;
        let left = tempo.position_at(start);
        let right = tempo.position_at(time);
        for reference in std::iter::once(&track.main_ref).chain(&track.groups).filter(|r| !r.mute) {
            for timeline in app.synthesis.visuals(crate::synthesis::plan::OwnerId::new(reference.id)) {
                let pieces = timeline.pieces();
                let first = pieces.partition_point(|p| p.range.end <= left);
                for part in pieces[first..].iter().take_while(|p| p.range.start < right) {
                    let lo = tempo.seconds_at(part.range.start).max(start);
                    let hi = tempo.seconds_at(part.range.end).min(time);
                    add(part.snapshot.data.waveform.audio(), start, lo, hi, &mut stereo);
                }
            }
        }
    }
    let samples = Arc::new(Window {
        time,
        mono: stereo.map(|s| (s[0] + s[1]) * 0.5),
        detector: stereo.map(|s| s[0].abs().max(s[1].abs())),
        bins: OnceLock::new(),
    });
    ui.data_mut(|d| d.insert_temp(id, samples.clone()));
    samples
}
use crate::synthesis::effects::compressor::{Compressor, Parameters};
use std::sync::Mutex;
struct Detector {
    processor: Compressor,
    time: Option<f64>,
    previous: [f32; 2],
}
pub(super) fn dynamics(ui: &Ui, app: &crate::app::App, time: f64, parameters: Parameters) -> [f32; 2] {
    let signal = window(ui, app, time);
    let id = Id::new(("effects-display-compressor", app.editor.track));
    let meter = ui.data_mut(|d| {
        d.get_temp_mut_or_insert_with(id, || {
            Arc::new(Mutex::new(Detector {
                processor: Compressor::new(parameters, RATE as u32),
                time: None,
                previous: [-70., 0.],
            }))
        })
        .clone()
    });
    let Ok(mut state) = meter.try_lock() else {
        return [-70., 0.];
    };
    let elapsed = state.time.map_or(N as f64 / RATE, |last| signal.time - last);
    if elapsed == 0. {
        return state.previous;
    }
    if !(0. ..=0.25).contains(&elapsed) {
        state.processor = Compressor::new(parameters, RATE as u32);
    }
    state.processor.set_parameters(parameters);
    let frames = if elapsed <= 0. { N } else { (elapsed * RATE).round().clamp(1., N as f64) as usize };
    let mut input = signal.detector.map(|amp| [amp, 0., 0., 0.]);
    state.processor.process(&mut input[N - frames..]);
    let reduction = signal.detector[N - frames..]
        .iter()
        .zip(&input[N - frames..])
        .rev()
        .find_map(|(&x, out)| (x > 1e-6).then(|| 20. * (out[0] / x).clamp(1e-6, 1.).log10()))
        .unwrap_or(0.);
    state.time = Some(signal.time);
    state.previous = [state.processor.input_level().max(-70.), reduction];
    state.previous
}

pub(super) fn paint(
    ui: &Ui,
    painter: &Painter,
    rect: Rect,
    app: &crate::app::App,
    time: f64,
    ink: Color32,
) {
    let s = window(ui, app, time);
    {
        let range = (19_000_f32 / 24.).ln();
        let area = rect.shrink2(vec2(7., 0.));
        let points = s
            .bins()
            .iter()
            .enumerate()
            .map_while(|(i, level)| {
                let frequency = (i + 1) as f32 * RATE as f32 / N as f32;
                (frequency <= 19_000.).then(|| {
                    pos2(
                        lerp(area.x_range(), ((frequency / 24.).ln() / range).clamp(0., 1.)),
                        rect.bottom() - rect.height() * level,
                    )
                })
            })
            .collect::<Vec<_>>();
        super::graphs::fill_curve(painter, &points, rect.bottom(), ink);
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
}
