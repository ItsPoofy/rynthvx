use eframe::egui::Context;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: crate::i18n::Language,
    pub recent_projects: Vec<std::path::PathBuf>,
    pub zoom: f32,
    pub window_size: Option<[f32;2]>,
    pub maximized: bool,
    pub default_instrument_track: bool,
    pub agent_bridge: bool,
    pub show_status_bar: bool,
    pub control_hints: bool,
    pub navigation: super::Navigation,
    voice_paste: super::paste::PasteOptions,
    instrument_paste: super::paste::PasteOptions,
    pub new_lyric: String,
    pub new_pitch_mode: crate::model::NoteMode,
    pub audition_dragged_notes: bool,
    pub space_advances_lyric: bool,
    pub snap_graph_points: bool,
    pub auto_pronunciation_adjustments: bool,
    pub instrument_shortcuts:crate::ui::instruments::bindings::Bindings,
    pub editor_shortcuts:std::collections::BTreeMap<String,Option<crate::ui::instruments::bindings::Binding>>,
    pub show_other_tracks:bool,
    pub lane_note_automation_paste:bool,
    pub graph_coordinate_entry: bool,
    pub hover_track_mixer: bool,
    pub scroll_vocal_modes: bool,
    pub palette: crate::ui::theme::palette::Palette,
    pub palette_name: String,
    pub user_palettes: std::collections::BTreeMap<String, crate::ui::theme::palette::Palette>,
    pub voice_accent: [u8; 3],
    pub instrument_accent: [u8; 3],
    pub display_background_image: bool,
    pub background_transparency: f32,
    pub midi_input: String,
    pub recording_quantization: crate::midi::recording::Quantization,
    pub recording_overwrite: bool,
    pub metronome: bool,
    pub return_on_pause: bool,
    pub looping: bool,
    pub sync_note_parameters: bool,
    pub prevent_note_overlap_drag: bool,
    pub prevent_note_overlap_resize: bool,
    pub quantize_simplicity:f32,
    pub short_gap_power:u8,
    pub repeat_lyrics:bool,
    pub split_lyric_characters:bool,
    pub alignment: rynthv::audio_analysis::alignment::Settings,
    pub audio_score_model: Option<std::path::PathBuf>,
    pub ornament_model:Option<std::path::PathBuf>,
    pub ornament_front:f64,
    pub ornament_back:f64,
    pub rocoflex: crate::synthesis::rocoflex::Settings,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: Default::default(),
            recent_projects: Vec::new(),
            zoom: 1.0,
            window_size: None,
            maximized: true,
            default_instrument_track: false,
            agent_bridge: false,
            show_status_bar: true,
            control_hints: false,
            navigation: Default::default(),
            voice_paste: super::paste::PasteOptions::voice(),
            instrument_paste: Default::default(),
            new_lyric: "la".into(),
            new_pitch_mode: crate::model::NoteMode::Singing,
            audition_dragged_notes: true,
            space_advances_lyric: true,
            snap_graph_points: false,
            auto_pronunciation_adjustments: false,
            instrument_shortcuts:Default::default(),
            editor_shortcuts:Default::default(),
            show_other_tracks:true,
            lane_note_automation_paste:false,
            graph_coordinate_entry: false,
            hover_track_mixer: true,
            scroll_vocal_modes: true,
            palette: Default::default(),
            palette_name: crate::ui::theme::library::DEFAULT_PRESET.into(),
            user_palettes: Default::default(),
            voice_accent: [125, 178, 53],
            instrument_accent: [72, 156, 229],
            display_background_image: true,
            background_transparency: 0.5,
            midi_input: String::new(),
            recording_quantization: Default::default(),
            recording_overwrite: false,
            metronome: false,
            return_on_pause: true,
            looping: false,
            sync_note_parameters: false,
            prevent_note_overlap_drag: true,
            prevent_note_overlap_resize: true,
            quantize_simplicity:0.,
            short_gap_power:4,
            repeat_lyrics:false,
            split_lyric_characters:false,
            alignment:Default::default(), audio_score_model:None,
            ornament_model:None,ornament_front:0.8,ornament_back:0.8,
            rocoflex: Default::default(),
        }
    }
}

impl Preferences {
    pub(crate) fn paste_options(&mut self, instrument:bool) -> &mut super::paste::PasteOptions {
        if instrument { &mut self.instrument_paste } else { &mut self.voice_paste }
    }

    pub fn remember_project(&mut self, path: &Path) {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        self.recent_projects.retain(|p| *p != path);
        self.recent_projects.insert(0, path);
        self.recent_projects.truncate(20);
    }

    pub fn load() -> Result<Self, String> {
        let path=rynthv::platform::config_directory()?.join("preferences.json");
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(crate::lformat!("无法读取界面设置：{error}")),
        };
        let mut value: Self =
            serde_json::from_slice(&bytes).map_err(|e| crate::lformat!("无法读取界面设置：{e}"))?;
        value.navigation.validate();
        if !value.zoom.is_finite() || !(0.25..=2.0).contains(&value.zoom) {
            return Err(crate::i18n::t("界面缩放必须为 25% 至 200%").into());
        }
        if !value.background_transparency.is_finite() || !(0.0..=1.0).contains(&value.background_transparency) {
            return Err(crate::i18n::t("图像透明度必须为 0% 至 100%").into());
        }
        if !value.quantize_simplicity.is_finite()||!(-5.0..=5.0).contains(&value.quantize_simplicity)
            ||[value.ornament_front,value.ornament_back].iter().any(|v|!v.is_finite()||!(0.5..=1.5).contains(v)) {
            return Err("Invalid note processing preferences".into());
        }
        Ok(value)
    }

    pub fn remember_window(&mut self,ctx:&Context) {
        let zoom=ctx.zoom_factor();
        ctx.input(|input| {
            let window=input.viewport();
            if window.minimized==Some(true) || window.fullscreen==Some(true) {return;}
            if let Some(maximized)=window.maximized {
                self.maximized=maximized;
                if !maximized && let Some(rect)=window.inner_rect {
                    let size=rect.size()*zoom;
                    if size.x>=640. && size.y>=400. && size.is_finite() {
                        self.window_size=Some([size.x.round(),size.y.round()]);
                    }
                }
            }
        });
    }

    pub fn apply(&self, ctx: &Context) {
        crate::i18n::set_language(self.language);
        crate::ui::theme::set_palette(ctx,self.palette,self.default_instrument_track);
        ctx.set_zoom_factor(self.zoom);
    }
}
