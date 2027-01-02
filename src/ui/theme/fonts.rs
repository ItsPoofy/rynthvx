use eframe::egui::{Context, FontData, FontDefinitions, FontFamily, epaint::text::VariationCoords};

#[cfg(windows)]
mod windows;

const FACES: &[(&str, &[u8])] = &[
    (
        "NotoSans",
        include_bytes!("../../../assets/fonts/NotoSans.ttf"),
    ),
    (
        "NotoSansCJK",
        include_bytes!("../../../assets/fonts/NotoSansCJKjp-Regular.otf"),
    ),
    (
        "NotoSansDevanagari",
        include_bytes!("../../../assets/fonts/NotoSansDevanagari.ttf"),
    ),
    (
        "NotoSansTamil",
        include_bytes!("../../../assets/fonts/NotoSansTamil.ttf"),
    ),
    (
        "NotoSansThai",
        include_bytes!("../../../assets/fonts/NotoSansThai.ttf"),
    ),
    (
        "NotoSansArabic",
        include_bytes!("../../../assets/fonts/NotoSansArabic.ttf"),
    ),
    (
        "NotoSansSymbols",
        include_bytes!("../../../assets/fonts/NotoSansSymbols.ttf"),
    ),
    (
        "NotoSansSymbols2",
        include_bytes!("../../../assets/fonts/NotoSansSymbols2.ttf"),
    ),
];

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();
    let mut faces: Vec<_> = FACES
        .iter()
        .map(|&(name, data)| {
            fonts
                .font_data
                .insert(name.into(), FontData::from_static(data).into());
            name.into()
        })
        .collect();
    #[cfg(windows)]
    faces.extend(windows::script_fallbacks(&mut fonts));
    fonts
        .families
        .insert(FontFamily::Proportional, faces.clone());
    for name in ["Settings", "Instrument", "Shortcut"] {
        fonts
            .families
            .insert(FontFamily::Name(name.into()), faces.clone());
    }
    let mut heading = (*fonts.font_data["NotoSans"]).clone();
    heading.tweak.coords = VariationCoords::new([(b"wght", 600.0)]);
    fonts
        .font_data
        .insert("NotoSansSemibold".into(), heading.into());
    let mut headings = faces.clone();
    headings[0] = "NotoSansSemibold".into();
    for name in ["SectionTitle", "Transport"] {
        fonts
            .families
            .insert(FontFamily::Name(name.into()), headings.clone());
    }
    fonts.font_data.insert(
        "NotoSansMono".into(),
        FontData::from_static(include_bytes!("../../../assets/fonts/NotoSansMono.ttf")).into(),
    );
    faces.insert(0, "NotoSansMono".into());
    fonts.families.insert(FontFamily::Monospace, faces);
    ctx.set_fonts(fonts);
}

#[cfg(windows)]
pub(super) fn read_font(path: &std::path::Path, index: u32) -> Result<FontData, String> {
    let bytes = std::fs::read(path)
        .map_err(|error| format!("Cannot load UI font {}: {error}", path.display()))?;
    Ok(FontData {
        index,
        ..FontData::from_owned(bytes)
    })
}
