use super::Icon;
use eframe::egui::{Image, Vec2, include_image, vec2};

macro_rules! marks {
    ($($mark:ident => ($asset:literal, $width:literal, $height:literal)),* $(,)?) => {
        #[derive(Clone, Copy)]
        pub enum Detail { $($mark),* }
        impl Detail {
            pub(super) fn glyph(self) -> (Image<'static>, Vec2) {
                match self {
                    $(Self::$mark => (Image::new(include_image!($asset)), vec2($width, $height))),*
                }
            }
        }
        #[allow(non_upper_case_globals)]
        impl Icon { $(pub const $mark: Self = Self::Detail(Detail::$mark);)* }
    };
}

marks! {
    TabAdd => ("../../../assets/icons/rynthv/tab-add.svg", 0.71429, 0.71429),
    ArrangementFold => ("../../../assets/icons/rynthv/arrangement-fold.png", 0.58333, 0.37500),
    DockGrip => ("../../../assets/icons/rinstx/tool-grip.png", 0.5, 0.75),
    DockSmart => ("../../../assets/icons/rinstx/auto.svg", 0.99955, 0.99955),
    SettingsTitle => ("../../../assets/icons/rynthv/settings.svg", 0.77754, 0.77754),
    SettingsGeneral => ("../../../assets/icons/shared/settings-general.png", 1.05556, 0.83333),
    SettingsAudio => ("../../../assets/icons/shared/settings-audio.png", 0.66667, 0.88889),
    SettingsEditing => ("../../../assets/icons/shared/settings-editing.png", 0.66667, 0.88889),
    SettingsRecording => ("../../../assets/icons/shared/settings-recording.png", 0.91667, 0.88889),
    SettingsRendering => ("../../../assets/icons/rynthv/render.svg", 0.88766, 0.94369),
    SettingsShortcuts => ("../../../assets/icons/shared/settings-shortcuts.png", 1.00000, 0.66667),
    CheckMark => ("../../../assets/icons/shared/check-mark.png", 0.78125, 0.53125),
    ComboDown => ("../../../assets/icons/shared/combo-down.svg", 0.83168, 0.49901),
    RenderFolder => ("../../../assets/icons/shared/render-folder.svg", 0.74990, 0.65616),
    RoomMicrophone => ("../../../assets/icons/rinstx/room-microphone.png", 0.48148, 1.0),
    RetakeAll => ("../../../assets/icons/rynthv/retake-all.svg", 0.78535, 0.68718),
    RetakeTiming => ("../../../assets/icons/rynthv/retake-timing.svg", 0.78542, 0.54734),
    RetakePitch => ("../../../assets/icons/rynthv/retake-pitch.svg", 0.78576, 0.78576),
    RetakeTimbre => ("../../../assets/icons/rynthv/retake-timbre.svg", 0.78635, 0.52341),
    InspectorPrevious => ("../../../assets/icons/shared/inspector-previous.svg", 0.41181, 0.74034),
    InspectorNext => ("../../../assets/icons/shared/inspector-next.svg", 0.41220, 0.74104),
    VoiceTakeDown => ("../../../assets/icons/rynthv/voice-take-down.png", 0.58333, 0.37500),
    TakeCheck => ("../../../assets/icons/shared/take-check.png", 0.71429, 0.53571),
    InstrumentTakeDown => ("../../../assets/icons/rinstx/instrument-take-down.png", 0.75000, 0.41667),
    InstrumentTakePrevious => ("../../../assets/icons/rinstx/instrument-take-previous.png", 0.37500, 0.75000),
    InstrumentTakeNext => ("../../../assets/icons/rinstx/instrument-take-next.png", 0.37500, 0.75000),
    ArticulationList => ("../../../assets/icons/rinstx/articulation-list.svg", 0.89457, 0.74920),
    ArticulationSmart => ("../../../assets/icons/rinstx/articulation-smart.svg", 0.93701, 0.93701),
    ArticulationGrid => ("../../../assets/icons/rinstx/articulation-grid.svg", 0.66650, 0.66650),
    MenuCheck => ("../../../assets/icons/shared/menu-check.png", 0.71429, 0.78571),
    ClearSearch => ("../../../assets/icons/shared/clear-search.png", 0.91667, 0.83333),
    SortChevron => ("../../../assets/icons/shared/sort-chevron.png", 1.03571, 0.57143),
    ManagerFilter => ("../../../assets/icons/shared/manager-filter.png", 1.00000, 0.50000),
    OwnedTick => ("../../../assets/icons/shared/owned-tick.png", 0.93750, 0.62500),
    GraphSwap => ("../../../assets/icons/shared/graph-swap.png", 1.00000, 0.57143),
    GraphPoint => ("../../../assets/icons/rynthv/pitch-anchor.svg", 1.21526, 0.82030),
    GraphPencil => ("../../../assets/icons/shared/graph-pencil.svg", 0.91388, 0.91388),
    GraphLine => ("../../../assets/icons/shared/graph-line.png", 1.00000, 1.00000),
    GraphLinear => ("../../../assets/icons/shared/graph-linear.png", 0.92857, 0.78571),
    GraphCosine => ("../../../assets/icons/shared/graph-cosine.png", 0.78571, 1.00000),
    GraphCubic => ("../../../assets/icons/shared/graph-cubic.png", 1.07143, 0.82143),
}
