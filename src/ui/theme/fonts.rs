use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};

const FACES: &[(&str, &[u8])] = &[
    ("NotoSansCJK", include_bytes!("../../../assets/fonts/NotoSansCJKjp-Regular.otf")),
    ("NotoSans", include_bytes!("../../../assets/fonts/NotoSans.ttf")),
    ("NotoSansDevanagari", include_bytes!("../../../assets/fonts/NotoSansDevanagari.ttf")),
    ("NotoSansTamil", include_bytes!("../../../assets/fonts/NotoSansTamil.ttf")),
    ("NotoSansThai", include_bytes!("../../../assets/fonts/NotoSansThai.ttf")),
    ("NotoSansArabic", include_bytes!("../../../assets/fonts/NotoSansArabic.ttf")),
    ("NotoSansSymbols", include_bytes!("../../../assets/fonts/NotoSansSymbols.ttf")),
    ("NotoSansSymbols2", include_bytes!("../../../assets/fonts/NotoSansSymbols2.ttf")),
];

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();
    let faces: Vec<_> = FACES.iter().map(|&(name, data)| {
        fonts.font_data.insert(name.into(), FontData::from_static(data).into());
        name.into()
    }).collect();
    fonts.families.insert(FontFamily::Proportional, faces.clone());
    fonts.font_data.insert(
        "NotoSansMono".into(),
        FontData::from_static(include_bytes!("../../../assets/fonts/NotoSansMono.ttf")).into(),
    );
    let mut mono = faces.clone();
    mono.insert(0, "NotoSansMono".into());
    fonts.families.insert(FontFamily::Monospace, mono);
    for name in ["SectionTitle", "Instrument", "Shortcut", "Transport"] {
        fonts.families.insert(FontFamily::Name(name.into()), faces.clone());
    }
    ctx.set_fonts(fonts);
}
