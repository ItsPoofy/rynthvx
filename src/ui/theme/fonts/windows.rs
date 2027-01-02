use eframe::egui::FontDefinitions;
use std::path::PathBuf;

pub(super) fn script_fallbacks(fonts: &mut FontDefinitions) -> Vec<String> {
    let Some(root) = std::env::var_os("WINDIR") else {
        return Vec::new();
    };
    let directory = PathBuf::from(root).join("Fonts");
    let mut names = Vec::new();
    for (name, file) in [
        ("JapaneseFallback", "meiryo.ttc"),
        ("KoreanFallback", "malgun.ttf"),
    ] {
        if let Ok(font) = super::read_font(&directory.join(file), 0) {
            fonts.font_data.insert(name.into(), font.into());
            names.push(name.to_owned());
        }
    }
    names
}
