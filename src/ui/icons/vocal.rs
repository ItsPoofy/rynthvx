use super::Icon;
use eframe::egui::{Image, Vec2, include_image, vec2};

pub(super) fn glyph(icon: Icon) -> Option<(Image<'static>, Vec2)> {
    macro_rules! glyph {
        ($name:literal, $w:literal, $h:literal) => {
            (Image::new(include_image!($name)), vec2($w, $h))
        };
    }
    Some(match icon {
        Icon::Play => glyph!("../../../assets/icons/rynthv/play.svg", 0.68528, 0.80033),
        Icon::Record => glyph!("../../../assets/icons/rynthv/record.svg", 0.76139, 0.76139),
        Icon::Rewind => glyph!("../../../assets/icons/rynthv/rewind.svg", 1.00253, 0.75190),
        Icon::Forward => glyph!("../../../assets/icons/rynthv/forward.svg", 1.00225, 0.75169),
        Icon::Loop => glyph!("../../../assets/icons/rynthv/loop.svg", 0.93927, 0.84828),
        Icon::Metronome => glyph!("../../../assets/icons/rynthv/metronome.svg", 0.67779, 0.76102),
        Icon::Return => glyph!("../../../assets/icons/rynthv/return.svg", 0.98701, 0.79886),
        Icon::TempoTracks => glyph!("../../../assets/icons/shared/tempo-tracks.svg", 0.80640, 0.70560),
        Icon::ArrangementAdd => glyph!("../../../assets/icons/shared/arrangement-add.svg", 0.64538, 0.64538),
        Icon::Microphone => glyph!("../../../assets/icons/rynthv/microphone.svg", 0.79983, 0.79983),
        Icon::TrackVoice => glyph!("../../../assets/icons/rynthv/track-voice.svg", 0.83311, 0.99848),
        Icon::NoteSelect => glyph!("../../../assets/icons/rynthv/note-select.svg", 1.22541, 0.65866),
        Icon::NoteDraw => glyph!("../../../assets/icons/rynthv/note-draw.svg", 1.30353, 0.72102),
        Icon::Retake => glyph!("../../../assets/icons/rynthv/retake.svg", 0.76170, 0.66648),
        Icon::Scale => glyph!("../../../assets/icons/rynthv/scale.svg", 0.78417, 0.66654),
        Icon::Magnet => glyph!("../../../assets/icons/rynthv/magnet.svg", 0.61082, 0.61082),
        Icon::Notes => glyph!("../../../assets/icons/rynthv/notes.svg", 0.79983, 0.79983),
        Icon::Dictionary => glyph!("../../../assets/icons/rynthv/dictionary.svg", 0.69948, 0.79940),
        Icon::Effects => glyph!("../../../assets/icons/rynthv/effects.svg", 0.97150, 0.97150),
        Icon::Render => glyph!("../../../assets/icons/rynthv/render.svg", 0.79798, 0.84835),
        Icon::Script => glyph!("../../../assets/icons/rynthv/script.svg", 0.95432, 0.84696),
        Icon::Cloud => glyph!("../../../assets/icons/rynthv/cloud.svg", 1.00001, 0.70001),
        Icon::Settings => glyph!("../../../assets/icons/rynthv/settings.svg", 0.79994, 0.79994),
        Icon::Phonemes => glyph!("../../../assets/icons/rynthv/phonemes.svg", 0.90890, 0.62487),
        Icon::LanePhonemes => glyph!("../../../assets/icons/rynthv/phonemes.svg", 0.80791, 0.55544),
        Icon::Curve => glyph!("../../../assets/icons/rynthv/curve.svg", 0.89285, 0.62499),
        Icon::Pause => glyph!("../../../assets/icons/rynthv/pause.svg", 0.76190, 0.76190),
        Icon::Pan => glyph!("../../../assets/icons/rynthv/pan.svg", 0.84615, 0.46154),
        Icon::TrackGain => glyph!("../../../assets/icons/shared/track-gain.svg", 0.84615, 0.46154),
        Icon::Waveform => glyph!("../../../assets/icons/rynthv/waveform.svg", 0.88889, 0.66667),
        Icon::PitchAnchor => glyph!("../../../assets/icons/rynthv/pitch-anchor.svg", 0.94444, 0.63889),
        Icon::PitchDraw => glyph!("../../../assets/icons/rynthv/pitch-draw.png", 1.38889, 0.83333),
        Icon::Pitch => glyph!("../../../assets/icons/rynthv/pitch.png", 0.94444, 0.72222),
        _ => return None,
    })
}
