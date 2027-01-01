use super::theme::{CANVAS, TEXT};
use crate::model::{Track, TrackColor};
use eframe::egui::*;

#[derive(Clone, Copy)]
pub struct TrackColors {
    pub accent: Color32,
    pub note: Color32,
    pub inactive: Color32,
    pub highlight: Color32,
}

impl TrackColors {
    pub fn new(track: &Track) -> Self {
        let accent = color32(track.disp_color);
        Self {
            accent,
            note: accent.lerp_to_gamma(Color32::BLACK, 0.30),
            inactive: accent.lerp_to_gamma(CANVAS(), 0.60),
            highlight: accent.lerp_to_gamma(Color32::WHITE, 0.40),
        }
    }
}

fn color32(color: TrackColor) -> Color32 {
    let [r, g, b, a] = color.rgba();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub fn foreground(color: Color32) -> Color32 {
    let linear = |value: u8| {
        let value = value as f32 / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance =
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b());
    if luminance > 0.20 {
        CANVAS()
    } else {
        Color32::from_gray(240)
    }
}

mod picker;
pub(super) use picker::picker;
