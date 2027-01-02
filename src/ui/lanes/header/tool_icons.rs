//! SVG glyphs centered independently of the parameter toolbar's button bounds.

use crate::ui::{icons::Icon, state::CurveTool};
use eframe::egui::*;

/// Painted size of every parameter toolbar glyph, so their 1.5-unit strokes render at one width.
pub(super) const ICON_SIZE: f32 = 20.0;

pub(super) fn tool(ui: &Ui, button: Rect, color: Color32, tool: CurveTool) {
    let icon = match tool {
        CurveTool::Point => Icon::GraphPoint,
        CurveTool::Pencil => Icon::GraphPencil,
        CurveTool::Line => Icon::GraphLine,
    };
    icon.paint(
        ui,
        Rect::from_center_size(button.center(), Vec2::splat(ICON_SIZE)),
        color,
    );
}

pub(super) fn interpolation(ui: &Ui, button: Rect, color: Color32, mode: &str) {
    let icon = match mode {
        "linear" => Icon::GraphLinear,
        "cosine" => Icon::GraphCosine,
        _ => Icon::GraphCubic,
    };
    icon.paint(
        ui,
        Rect::from_center_size(button.center(), Vec2::splat(ICON_SIZE)),
        color,
    );
}
