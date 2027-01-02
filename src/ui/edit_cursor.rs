use eframe::egui::{Context, CursorIcon, CustomCursorImage, Id, SizeHint};

#[derive(Clone, Copy, Debug, Hash)]
pub(super) enum Tool {
    Pencil,
    Eraser,
}

impl Tool {
    pub(super) fn show(self, ctx: &Context) {
        let (source, size, tip): (&[u8], f32, [f32; 2]) = match self {
            Self::Pencil => (include_bytes!("../../assets/icons/instrument-pencil-cursor.svg"), 24., [9., 16.]),
            Self::Eraser => (include_bytes!("../../assets/icons/instrument-eraser-cursor.svg"), 22., [5., 15.]),
        };
        let scale = ctx.pixels_per_point();
        let side = (scale * size).round().clamp(12., 128.) as u16;
        let key = Id::new(("editing-cursor", self, side));
        let image = ctx.data(|data| data.get_temp::<CustomCursorImage>(key)).or_else(|| {
            let icon = egui_extras::image::load_svg_bytes_with_size(
                source,
                SizeHint::Width(side.into()),
                &Default::default(),
            )
            .ok()?;
            let cursor = CustomCursorImage {
                size: [side, side],
                hotspot: tip.map(|p| (p * f32::from(side) / size).round() as u16),
                rgba: icon.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect(),
            };
            ctx.data_mut(|data| data.insert_temp(key, cursor.clone()));
            Some(cursor)
        });
        ctx.set_cursor_icon(CursorIcon::Crosshair);
        ctx.set_cursor_image(image);
    }
}
