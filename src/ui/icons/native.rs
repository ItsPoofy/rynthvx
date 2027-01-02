use super::{Icon, instrument, vocal};
use eframe::egui::{Image, Vec2};
fn custom(icon: Icon) -> Option<Image<'static>> {
    match icon {
        Icon::ViewCompact => Some(icon.image()),
        Icon::ViewDetailed => Some(icon.image()),
        Icon::Folder => Some(icon.image()),
        Icon::Staccato => Some(icon.image()),
        Icon::Tenuto => Some(icon.image()),
        Icon::Accent => Some(icon.image()),
        Icon::Slur => Some(icon.image()),
        Icon::Tremolo => Some(icon.image()),
        Icon::Breath => Some(icon.image()),
        Icon::Harmonics => Some(icon.image()),
        Icon::Fall => Some(icon.image()),
        Icon::Portamento => Some(icon.image()),
        Icon::Scoop => Some(icon.image()),
        Icon::Doit => Some(icon.image()),
        Icon::Stopped => Some(icon.image()),
        Icon::Trill => Some(icon.image()),
        Icon::Reset => Some(icon.image()),
        Icon::SmartArticulation => Some(icon.image()),
        Icon::Instrument => Some(icon.image()),
        Icon::MicMixer => Some(icon.image()),
        Icon::Effects => Some(icon.image()),
        Icon::FollowPlayhead => Some(icon.image()),
        Icon::DynamicMicrophone => Some(icon.image()),
        Icon::Dictionary => Some(icon.image()),
        Icon::Product => Some(icon.image()),
        Icon::Settings => Some(icon.image()),
        Icon::Palette => Some(icon.image()),
        Icon::Resources => Some(icon.image()),
        Icon::Experiments => Some(icon.image()),
        Icon::Diagnostics => Some(icon.image()),
        Icon::FilterLowShelf => Some(icon.image()),
        Icon::CurvePoint => Some(icon.image()),
        Icon::Eraser => Some(icon.image()),
        Icon::CurvePencil => Some(icon.image()),
        Icon::CurveLine => Some(icon.image()),
        Icon::InterpolationLinear => Some(icon.image()),
        Icon::InterpolationCosine => Some(icon.image()),
        Icon::InterpolationCubic => Some(icon.image()),
        Icon::Swap => Some(icon.image()),
        Icon::Phonemes => Some(icon.image()),
        Icon::Brand => Some(icon.image()),
        Icon::Cloud => Some(Icon::Product.image()),
        Icon::LanePhonemes => Some(Icon::Phonemes.image()),
        _ => None,
    }
}

pub(super) fn glyph(icon: Icon, selected: bool) -> Option<(Image<'static>, Vec2)> {
    if let Some(image) = custom(icon) {
        return Some((image, Vec2::splat(1.0)));
    }
    if let Icon::Detail(mark) = icon {
        return Some(mark.glyph());
    }
    if matches!(
        icon,
        Icon::Undo
            | Icon::Redo
            | Icon::Pointer
            | Icon::Pencil
            | Icon::Eraser
            | Icon::Visibility
            | Icon::Magnifier
            | Icon::MoreVertical
    ) {
        return instrument::glyph(icon, selected);
    }
    vocal::glyph(icon)
}
