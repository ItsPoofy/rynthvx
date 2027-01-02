use super::theme::*;
use eframe::egui::*;
mod details;
mod instrument;
mod native;
mod vocal;

#[derive(Clone, Copy)]
pub enum Icon {
    Detail(details::Detail),
    ViewCompact,
    ViewDetailed,
    SmartArticulation,
    DynamicMicrophone,
    Product,
    Resources,
    CurvePoint,
    CurvePencil,
    CurveLine,
    InterpolationLinear,
    InterpolationCosine,
    InterpolationCubic,
    Swap,
    Folder,
    FollowPlayhead,
    Palette,
    Experiments,
    Diagnostics,
    FilterLowShelf,
    ChevronDown,
    ChevronRight,
    ChevronLeft,
    Plus,
    ArrangementAdd,
    TrackGain,
    Close,
    Link,
    Play,
    Pause,
    Stop,
    Record,
    Rewind,
    Forward,
    Loop,
    Metronome,
    Return,
    Undo,
    Redo,
    Pointer,
    Pencil,
    Eraser,
    Visibility,
    Magnifier,
    MoreVertical,
    Microphone,
    TrackVoice,
    Warning,
    Notes,
    Dictionary,
    Render,
    Script,
    Cloud,
    Settings,
    NoteSelect,
    NoteDraw,
    PitchAnchor,
    PitchDraw,
    Pitch,
    Waveform,
    Retake,
    Scale,
    Magnet,
    TempoTracks,
    Pan,
    Curve,
    Phonemes,
    LanePhonemes,
    Brand,
    Instrument,
    MicMixer,
    Effects,
    Dynamics,
    InstrumentAutomation,
    Staccato,
    Tenuto,
    Accent,
    Slur,
    Portamento,
    Tremolo,
    Breath,
    Harmonics,
    Scoop,
    Doit,
    Fall,
    Stopped,
    Trill,
    Reset,
}
impl Icon {
    pub fn image(self) -> Image<'static> {
        match self {
            Self::ViewCompact => Image::new(include_image!("../../assets/icons/view-compact.svg")),
            Self::ViewDetailed => {
                Image::new(include_image!("../../assets/icons/view-detailed.svg"))
            }
            Self::SmartArticulation => {
                Image::new(include_image!("../../assets/icons/rinstx/auto.svg"))
            }
            Self::DynamicMicrophone => {
                Image::new(include_image!("../../assets/icons/microphone-dynamic.svg"))
            }
            Self::Product => Image::new(include_image!("../../assets/icons/product.svg")),
            Self::Resources => Image::new(include_image!("../../assets/icons/resources.svg")),
            Self::CurvePoint => Image::new(include_image!("../../assets/icons/curve-point.svg")),
            Self::CurvePencil => Image::new(include_image!("../../assets/icons/curve-pencil.svg")),
            Self::CurveLine => Image::new(include_image!("../../assets/icons/curve-line.svg")),
            Self::InterpolationLinear => Image::new(include_image!(
                "../../assets/icons/interpolation-linear.svg"
            )),
            Self::InterpolationCosine => Image::new(include_image!(
                "../../assets/icons/interpolation-cosine.svg"
            )),
            Self::InterpolationCubic => {
                Image::new(include_image!("../../assets/icons/interpolation-cubic.svg"))
            }
            Self::Swap => Image::new(include_image!("../../assets/icons/swap.svg")),
            Self::Folder => Image::new(include_image!("../../assets/icons/folder.svg")),
            Self::FollowPlayhead => {
                Image::new(include_image!("../../assets/icons/follow-playhead.svg"))
            }
            Self::Palette => Image::new(include_image!("../../assets/icons/palette.svg")),
            Self::Experiments => Image::new(include_image!("../../assets/icons/experiments.svg")),
            Self::Diagnostics => Image::new(include_image!("../../assets/icons/diagnostics.svg")),
            Self::FilterLowShelf => {
                Image::new(include_image!("../../assets/icons/filter-low-shelf.svg"))
            }
            Self::Detail(mark) => mark.glyph().0,
            Self::ArrangementAdd => Self::Plus.image(),
            Self::TrackGain => {
                Image::new(include_image!("../../assets/icons/shared/track-gain.svg"))
            }
            Self::TrackVoice => Self::Microphone.image(),
            Self::LanePhonemes => Self::Phonemes.image(),
            Self::Undo => Image::new(include_image!("../../assets/icons/shared/undo.svg")),
            Self::Redo => Image::new(include_image!("../../assets/icons/shared/redo.svg")),
            Self::Pointer => Image::new(include_image!("../../assets/icons/shared/pointer.svg")),
            Self::Pencil => Image::new(include_image!("../../assets/icons/shared/pencil.svg")),
            Self::Eraser => Image::new(include_image!("../../assets/icons/eraser.svg")),
            Self::Visibility => {
                Image::new(include_image!("../../assets/icons/shared/visibility.svg"))
            }
            Self::Magnifier => {
                Image::new(include_image!("../../assets/icons/shared/magnifier.png"))
            }
            Self::MoreVertical => Image::new(include_image!(
                "../../assets/icons/shared/more-vertical.png"
            )),
            Self::Staccato => Image::new(include_image!("../../assets/icons/rinstx/staccato.svg")),
            Self::Tenuto => Image::new(include_image!("../../assets/icons/rinstx/tenuto.svg")),
            Self::Accent => Image::new(include_image!("../../assets/icons/rinstx/accent.svg")),
            Self::Slur => Image::new(include_image!("../../assets/icons/rinstx/legato.svg")),
            Self::Portamento => {
                Image::new(include_image!("../../assets/icons/rinstx/portamento.svg"))
            }
            Self::Scoop => Image::new(include_image!("../../assets/icons/rinstx/scoop.svg")),
            Self::Doit => Image::new(include_image!("../../assets/icons/rinstx/doit.svg")),
            Self::Stopped => Image::new(include_image!("../../assets/icons/rinstx/stopped.svg")),
            Self::Tremolo => Image::new(include_image!("../../assets/icons/rinstx/tremolo.svg")),
            Self::Breath => Image::new(include_image!("../../assets/icons/rinstx/breath.svg")),
            Self::Harmonics => Image::new(include_image!("../../assets/icons/rinstx/harmonic.svg")),
            Self::Fall => Image::new(include_image!("../../assets/icons/rinstx/fall.svg")),
            Self::Trill => Image::new(include_image!("../../assets/icons/rinstx/trill.svg")),
            Self::Reset => Image::new(include_image!("../../assets/icons/rinstx/reset.svg")),
            Self::Instrument => {
                Image::new(include_image!("../../assets/icons/rinstx/instrument.svg"))
            }
            Self::MicMixer => Image::new(include_image!("../../assets/icons/rinstx/mixer.svg")),
            Self::Effects => Image::new(include_image!("../../assets/icons/rinstx/effects.svg")),
            Self::Dynamics => Image::new(include_image!("../../assets/icons/rinstx/dynamics.svg")),
            Self::InstrumentAutomation => {
                Image::new(include_image!("../../assets/icons/rinstx/automation.svg"))
            }
            Self::ChevronDown => {
                Image::new(include_image!("../../assets/icons/shared/chevron-down.svg"))
            }
            Self::ChevronRight => Image::new(include_image!(
                "../../assets/icons/shared/chevron-right.svg"
            )),
            Self::ChevronLeft => Image::new(include_image!(
                "../../assets/icons/shared/chevron-right.svg"
            ))
            .rotate(std::f32::consts::PI, vec2(0.5, 0.5)),
            Self::Plus => Image::new(include_image!("../../assets/icons/shared/plus.svg")),
            Self::Close => Image::new(include_image!("../../assets/icons/shared/close.svg")),
            Self::Link => Image::new(include_image!("../../assets/icons/shared/link.svg")),
            Self::Play => Image::new(include_image!("../../assets/icons/shared/play.svg")),
            Self::Pause => Image::new(include_image!("../../assets/icons/shared/pause.svg")),
            Self::Stop => Image::new(include_image!("../../assets/icons/shared/stop.svg")),
            Self::Record => Image::new(include_image!("../../assets/icons/shared/record.svg")),
            Self::Rewind => Image::new(include_image!("../../assets/icons/shared/rewind.svg")),
            Self::Forward => Image::new(include_image!("../../assets/icons/shared/forward.svg")),
            Self::Loop => Image::new(include_image!("../../assets/icons/shared/loop.svg")),
            Self::Metronome => {
                Image::new(include_image!("../../assets/icons/shared/metronome.svg"))
            }
            Self::Return => Image::new(include_image!("../../assets/icons/shared/return.svg")),
            Self::Microphone => {
                Image::new(include_image!("../../assets/icons/shared/microphone.svg"))
            }
            Self::Warning => Image::new(include_image!("../../assets/icons/shared/warning.svg")),
            Self::Notes => Image::new(include_image!("../../assets/icons/shared/notes.svg")),
            Self::Dictionary => Image::new(include_image!("../../assets/icons/dictionary.svg")),
            Self::Render => Image::new(include_image!("../../assets/icons/shared/render.svg")),
            Self::Script => Image::new(include_image!("../../assets/icons/shared/script.svg")),
            Self::Cloud => Image::new(include_image!("../../assets/icons/shared/cloud.svg")),
            Self::Settings => Image::new(include_image!("../../assets/icons/settings.svg")),
            Self::NoteSelect => {
                Image::new(include_image!("../../assets/icons/shared/note-select.svg"))
            }
            Self::NoteDraw => Image::new(include_image!("../../assets/icons/shared/note-draw.svg")),
            Self::PitchAnchor => {
                Image::new(include_image!("../../assets/icons/shared/pitch-anchor.svg"))
            }
            Self::PitchDraw => {
                Image::new(include_image!("../../assets/icons/shared/pitch-draw.svg"))
            }
            Self::Pitch => Image::new(include_image!("../../assets/icons/shared/pitch.svg")),
            Self::Waveform => Image::new(include_image!("../../assets/icons/shared/waveform.svg")),
            Self::Retake => Image::new(include_image!("../../assets/icons/shared/retake.svg")),
            Self::Scale => Image::new(include_image!("../../assets/icons/shared/scale.svg")),
            Self::Magnet => Image::new(include_image!("../../assets/icons/shared/magnet.svg")),
            Self::TempoTracks => Image::new(include_image!(
                "../../assets/icons/shared/tempo-tracks-basic.svg"
            )),
            Self::Pan => Image::new(include_image!("../../assets/icons/shared/pan.svg")),
            Self::Curve => Image::new(include_image!("../../assets/icons/shared/curve.svg")),
            Self::Phonemes => Image::new(include_image!("../../assets/icons/phonemes.svg")),
            Self::Brand => Image::new(include_image!("../../assets/icons/brand.svg")),
        }
    }
    pub fn paint(self, ui: &Ui, rect: Rect, tint: Color32) {
        self.paint_selected(ui, rect, tint, false);
    }
    pub fn paint_selected(self, ui: &Ui, rect: Rect, tint: Color32, selected: bool) {
        if let Some((image, ratio)) = native::glyph(self, selected) {
            let size = ratio * rect.width().min(rect.height());
            image
                .tint(tint)
                .paint_at(ui, Rect::from_center_size(rect.center(), size));
            return;
        }
        let image = self.image().tint(tint).fit_to_exact_size(rect.size());
        let size = image
            .load_and_calc_size(ui, rect.size())
            .unwrap_or(rect.size());
        image.paint_at(ui, Rect::from_center_size(rect.center(), size));
    }
    pub fn paint_clipped(self, ui: &mut Ui, clip: Rect, rect: Rect, tint: Color32) {
        let mut child = ui.new_child(UiBuilder::new().max_rect(clip));
        child.set_clip_rect(clip.intersect(ui.clip_rect()));
        self.paint(&child, rect, tint);
    }
}

pub struct IconButton {
    icon: Icon,
    label: &'static str,
    size: Vec2,
    icon_size: f32,
    selected: bool,
    framed: bool,
    shared_background: bool,
    background: Option<Color32>,
    tint: Option<Color32>,
    hint: Option<super::control_hints::Hint>,
}
impl IconButton {
    pub fn new(icon: Icon, label: &'static str) -> Self {
        Self {
            icon,
            label,
            size: vec2(28.0, 24.0),
            icon_size: 18.0,
            selected: false,
            framed: false,
            shared_background: false,
            background: None,
            tint: None,
            hint: None,
        }
    }
    pub fn size(mut self, size: Vec2) -> Self {
        self.size = size;
        self
    }
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = size;
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    pub fn framed(mut self) -> Self {
        self.framed = true;
        self
    }
    pub fn grouped(mut self) -> Self {
        self.framed = true;
        self.shared_background = true;
        self
    }
    pub fn background(mut self, color: Color32) -> Self {
        self.background = Some(color);
        self
    }
    pub fn tint(mut self, color: Color32) -> Self {
        self.tint = Some(color);
        self
    }
    pub(crate) fn control_hint(mut self, hint: super::control_hints::Hint) -> Self {
        self.hint = Some(hint);
        self
    }
}
impl Widget for IconButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let enabled = ui.is_enabled();
        let (rect, response) = ui.allocate_exact_size(
            self.size,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, self.label));
        let hovered = response.hovered() && enabled;
        if (self.framed && !self.shared_background) || self.selected || hovered {
            let fill = if self.selected || response.is_pointer_button_down_on() {
                self.background.unwrap_or(BUTTON_ACTIVE())
            } else if hovered {
                BUTTON_HOVER()
            } else {
                self.background.unwrap_or(BUTTON())
            };
            ui.painter().rect_filled(rect, CONTROL_RADIUS, fill);
        }
        if self.selected
            && let Some(color) = self.tint
        {
            ui.painter().rect_stroke(
                rect,
                CONTROL_RADIUS,
                Stroke::new(1.0, color),
                StrokeKind::Inside,
            );
        }
        let tint = self.tint.unwrap_or_else(|| {
            if self.selected {
                TEXT()
            } else if self.framed {
                ICON_TOOL()
            } else {
                MUTED()
            }
        });
        let tint = if enabled {
            tint
        } else {
            tint.gamma_multiply(0.85)
        };
        self.icon.paint_selected(
            ui,
            Rect::from_center_size(rect.center(), Vec2::splat(self.icon_size)),
            tint,
            self.selected,
        );
        if let Some(hint) = self.hint {
            super::control_hints::register(ui, &response, hint);
            response
        } else {
            response
                .on_hover_text(self.label)
                .on_disabled_hover_text(self.label)
        }
    }
}
