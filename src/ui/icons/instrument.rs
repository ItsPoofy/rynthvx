use super::Icon;
use eframe::egui::{Image, Vec2, include_image, vec2};

pub(super) fn glyph(icon: Icon, selected: bool) -> Option<(Image<'static>, Vec2)> {
    macro_rules! glyph {
        ($file:literal, $width:literal, $height:literal) => {
            (Image::new(include_image!($file)), vec2($width, $height))
        };
    }
    Some(match icon {
        Icon::Render if !selected => glyph!("../../../assets/icons/rinstx/render-idle.svg", 0.69648, 0.79597),
        Icon::Pause => glyph!("../../../assets/icons/rinstx/play-selected.svg", 0.54148, 0.58341),
        Icon::Play if selected => glyph!("../../../assets/icons/rinstx/play-selected.svg", 0.54148, 0.58341),
        Icon::MicMixer if selected => {
            glyph!("../../../assets/icons/rinstx/mic-mixer-selected.svg", 0.74955, 0.79952)
        }
        Icon::Notes if selected => glyph!("../../../assets/icons/rinstx/notes-selected.svg", 0.74803, 0.74803),
        Icon::Instrument if selected => {
            glyph!("../../../assets/icons/rinstx/instrument-selected.svg", 1.07792, 0.88255)
        }
        Icon::Play => glyph!("../../../assets/icons/rinstx/play.svg", 0.54149, 0.58342),
        Icon::Stop => glyph!("../../../assets/icons/rinstx/stop.svg", 0.58399, 0.58399),
        Icon::Record => glyph!("../../../assets/icons/rinstx/record.svg", 0.66664, 0.66664),
        Icon::Rewind => glyph!("../../../assets/icons/rinstx/rewind.svg", 0.66653, 0.58321),
        Icon::Forward => glyph!("../../../assets/icons/rinstx/forward.svg", 0.66626, 0.58298),
        Icon::Loop => glyph!("../../../assets/icons/rinstx/loop.svg", 0.66616, 0.70821),
        Icon::Metronome => glyph!("../../../assets/icons/rinstx/metronome.svg", 0.66618, 0.66618),
        Icon::Return => glyph!("../../../assets/icons/rinstx/return.svg", 0.70046, 0.52535),
        Icon::Undo => glyph!("../../../assets/icons/shared/undo.svg", 0.70830, 0.70830),
        Icon::Redo => glyph!("../../../assets/icons/shared/redo.svg", 0.70837, 0.70837),
        Icon::TempoTracks => glyph!("../../../assets/icons/shared/tempo-tracks.svg", 0.80637, 0.70557),
        Icon::ArrangementAdd => glyph!("../../../assets/icons/shared/arrangement-add.svg", 0.64586, 0.64586),
        Icon::Pointer | Icon::NoteSelect => {
            glyph!("../../../assets/icons/shared/pointer.svg", 0.47256, 0.65748)
        }
        Icon::Pencil | Icon::NoteDraw => glyph!("../../../assets/icons/shared/pencil.svg", 0.66437, 0.66437),
        Icon::Eraser => glyph!("../../../assets/icons/shared/eraser.svg", 0.75558, 0.66585),
        Icon::Magnet => glyph!("../../../assets/icons/rinstx/magnet.svg", 0.72249, 0.77323),
        Icon::Visibility => glyph!("../../../assets/icons/shared/visibility.svg", 0.85700, 0.66685),
        Icon::Instrument => glyph!("../../../assets/icons/rinstx/instrument.svg", 1.07942, 0.88378),
        Icon::Notes => glyph!("../../../assets/icons/rinstx/notes.svg", 0.74963, 0.74963),
        Icon::MicMixer => glyph!("../../../assets/icons/rinstx/mixer.svg", 0.74945, 0.79941),
        Icon::Effects => glyph!("../../../assets/icons/rinstx/effects.svg", 0.87461, 0.87461),
        Icon::Render if selected => glyph!("../../../assets/icons/rinstx/render.svg", 0.69528, 0.79460),
        Icon::Script => glyph!("../../../assets/icons/rinstx/script.svg", 1.00000, 0.80000),
        Icon::Cloud => glyph!("../../../assets/icons/rinstx/cloud.svg", 0.89958, 0.69999),
        Icon::Settings => glyph!("../../../assets/icons/rinstx/settings.svg", 0.84981, 0.84981),
        Icon::Dynamics => glyph!("../../../assets/icons/rinstx/dynamics.svg", 0.99874, 0.99874),
        Icon::InstrumentAutomation => {
            glyph!("../../../assets/icons/rinstx/automation.svg", 0.99930, 0.99930)
        }
        Icon::Reset => glyph!("../../../assets/icons/rinstx/reset.svg", 0.99978, 0.99978),
        Icon::Staccato => glyph!("../../../assets/icons/rinstx/staccato-toolbar.svg", 0.99678, 0.99678),
        Icon::Tenuto => glyph!("../../../assets/icons/rinstx/tenuto.svg", 0.99815, 0.99815),
        Icon::Accent => glyph!("../../../assets/icons/rinstx/accent.svg", 0.99905, 0.99905),
        Icon::Slur => glyph!("../../../assets/icons/rinstx/legato.svg", 0.99798, 0.99798),
        Icon::Tremolo => glyph!("../../../assets/icons/rinstx/tremolo.svg", 0.99902, 0.99902),
        Icon::Breath => glyph!("../../../assets/icons/rinstx/breath.svg", 0.99896, 0.99896),
        Icon::Harmonics => glyph!("../../../assets/icons/rinstx/harmonics.svg", 1.00360, 1.00360),
        Icon::Fall => glyph!("../../../assets/icons/rinstx/fall.svg", 0.99785, 0.99785),
        Icon::Trill => glyph!("../../../assets/icons/rinstx/trill.svg", 0.99788, 0.99788),
        Icon::Close => glyph!("../../../assets/icons/rinstx/close.svg", 0.55905, 0.55905),
        Icon::Link => glyph!("../../../assets/icons/rinstx/link.svg", 0.87472, 0.65604),
        Icon::Magnifier => glyph!("../../../assets/icons/shared/magnifier.png", 1.06250, 1.00000),
        Icon::MoreVertical => glyph!("../../../assets/icons/shared/more-vertical.png", 0.25000, 0.87500),
        Icon::ChevronLeft => glyph!("../../../assets/icons/rinstx/navigate-previous.png", 0.33333, 0.66667),
        Icon::ChevronRight => glyph!("../../../assets/icons/rinstx/navigate-next.png", 0.33333, 0.66667),
        _ => return None,
    })
}
