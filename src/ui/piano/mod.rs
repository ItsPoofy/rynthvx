mod background;
mod background_notes;
mod canvas;
mod gestures;
mod keyboard;
mod lyrics;
mod phonemes;
mod pitch_anchor;
mod pitch_edit;
mod portrait;
mod rendered;
mod retakes;
mod scale_guide;
mod scene;
mod toolbar;
mod instrument_toolbar;
pub use instrument_toolbar::{RollTool, instrument_mode, instrument_tool};
use crate::model::*;
pub use canvas::show;
pub(crate) use canvas::reveal_reference;
use eframe::egui::Pos2;
pub use keyboard::{KeyboardAudition, begin_keyboard_frame, cancel_audition, end_keyboard_frame};
pub use pitch_anchor::{
    AnchorSelection, anchor_delete, anchor_keyboard, anchor_select_all, end_anchor_frame,
};
pub use pitch_anchor::{
    anchor_clear, anchor_copy, anchor_cut, anchor_duplicate, anchor_has_selection,
    anchor_paste_content, anchor_shift_octave,
};
pub use pitch_edit::end_pitch_frame;
pub(crate) use pitch_anchor::trace_selection;
use std::collections::BTreeSet;
pub use toolbar::toolbar;
pub fn toolbar_height(instrument: bool) -> f32 {
    if instrument { 44.0 } else { 36.0 }
}

fn header_height(instrument: bool) -> f32 {
    if instrument { 16.0 } else { 20.0 }
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    NoteSelect,
    NoteDraw,
    NoteErase,
    PitchAnchor,
    PitchDraw,
    PitchErase,
}
impl Tool {
    pub fn is_pitch(self) -> bool {
        matches!(self, Self::PitchAnchor | Self::PitchDraw | Self::PitchErase)
    }
}
pub(crate) fn set_tool(app: &mut crate::app::App, tool: Tool) {
    app.commit_lyric();
    if (app.piano_tool != tool && !app.piano_tool.is_pitch() && !tool.is_pitch())
        || (tool == Tool::PitchAnchor && !app.editor.current_track().is_instrument())
    {
        app.editor.selected.clear();
    }
    app.piano_tool = tool;
    if tool.is_pitch() {
        app.show_pitch = true;
    }
    app.status.clear();
}

pub struct LyricEdit {
    pub id: EntityId,
    pub text: String,
    pub original: String,
    pub focus: bool,
    pub phonemes: bool,
    donors: Vec<Option<crate::model::DonorPhone>>,
    original_donors: Vec<Option<crate::model::DonorPhone>>,
}

impl LyricEdit {
    pub fn new(id: EntityId, text: String, phonemes: bool, donors: Vec<Option<crate::model::DonorPhone>>) -> Self {
        Self { id, original:text.clone(), text, focus:true, phonemes, original_donors:donors.clone(), donors }
    }

    pub fn commit(self, editor: &mut crate::editor::Editor) {
        if self.text == self.original && self.donors == self.original_donors {return;}
        if self.phonemes { editor.set_phonemes(self.id, self.text, self.donors); }
        else { editor.set_lyric(self.id,self.text); }
    }
}
#[derive(Clone, Copy)]
pub enum NoteDrag {
    Move,
    Left,
    Right,
}
pub enum Gesture {
    Rap(Box<crate::ui::lanes::RapGesture>),
    Phoneme(Box<crate::ui::phonemes::PhonemeGesture>),
    Curve(Box<crate::ui::lanes::CurveGesture>),
    Anchor(Box<pitch_anchor::AnchorGesture>),
    Pitch(Box<pitch_edit::PitchGesture>),
    Notes {
        origin: Pos2,
        notes: Vec<Note>,
        indices: Vec<usize>,
        pressed_pitch: i32,
        limits: crate::editor::note_overlap::MoveLimits,
        neighbors: Vec<crate::editor::note_overlap::Neighbor>,
        kind: NoteDrag,
        anchor: i64,
        movement: Option<Box<crate::editor::note_movement::NoteMovement>>,
    },
    Create {
        origin: Pos2,
        id: EntityId,
        onset: i64,
        neighbors: Vec<crate::editor::note_overlap::Neighbor>,
    },
    Select {
        origin: Pos2,
        initial: BTreeSet<EntityId>,
    },
    Parameter { lane: u64 },
}
