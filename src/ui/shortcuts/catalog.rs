use super::Binding;
use eframe::egui::Key;

pub(crate) struct Shortcut {
    pub id: &'static str,
    pub category: &'static str,
    pub label: &'static str,
    pub default: Option<Binding>,
}

macro_rules! shortcut {
    ($id:literal, $category:literal, $label:literal, $key:ident, $command:literal, $shift:literal, $alt:literal) => {
        shortcut!($id, $category, $label, Key::$key, $command, $shift, $alt)
    };
    ($id:literal, $category:literal, $label:literal, $key:expr, $command:literal, $shift:literal, $alt:literal) => {
        Shortcut {
            id: $id,
            category: $category,
            label: $label,
            default: Some(Binding::new($key, $command, $shift, $alt)),
        }
    };
}

/// Mac keyboards label Backspace as "delete" and have no standalone Delete key.
pub(crate) const fn delete_key() -> Key {
    if cfg!(target_os = "macos") {
        Key::Backspace
    } else {
        Key::Delete
    }
}

macro_rules! unassigned {
    ($id:literal, $category:literal, $label:literal) => {
        Shortcut {
            id: $id,
            category: $category,
            label: $label,
            default: None,
        }
    };
}

pub(crate) const ALL: &[Shortcut] = &[
    unassigned!("previous-note", "Navigation", "Previous Note"),
    unassigned!("next-note", "Navigation", "Next Note"),
    unassigned!("select-resource", "Project", "Select Voice or Instrument"),
    unassigned!("import-tracks", "File", "Import as Tracks..."),
    unassigned!("recovery", "File", "Open Recovery Folder"),
    unassigned!("split-unison", "Edit", "Split Unison into Tracks"),
    unassigned!("extract-notes", "Project", "Extract Notes from Audio"),
    unassigned!("analyze-tempo", "Project", "Analyze Audio Tempo"),
    unassigned!("align-grid", "Edit", "Align Notes to Grid"),
    unassigned!("background-notes", "View", "Show Notes from Other Tracks"),
    unassigned!("deselect", "Edit", "Deselect"),
    shortcut!("select-parameters", "Edit", "Select All Parameters", A, true, true, false),
    shortcut!("note-parameters", "Edit", "Select Note Parameters", A, true, false, true),
    unassigned!("join-notes", "Edit", "Join Notes"),
    unassigned!("reset-pitch", "Edit", "Reset Pitch"),
    unassigned!("reset-phones", "Edit", "Reset Phonemes"),
    unassigned!("reset-timing", "Edit", "Reset Phoneme Timing and Strength"),
    unassigned!("reset-tuning", "Edit", "Reset Note Fine Tuning"),
    unassigned!("merge-groups", "Edit", "Merge Groups"),
    unassigned!("unlink-group", "Edit", "Unlink Group"),
    unassigned!("quantize", "Edit", "Smart Quantization"),
    unassigned!("remove-gaps", "Edit", "Remove Short Gaps"),
    unassigned!("ornament", "Edit", "Ornament Selected Notes"),
    unassigned!("trace-pitch", "Edit", "Trace Pitch into Control Points"),
    unassigned!("import-audio", "File", "Import Audio..."),
    unassigned!("export-midi", "File", "Export as MIDI..."),
    unassigned!("export-ust", "File", "Export Current Group as UST..."),
    unassigned!("export-audio", "File", "Export Audio"),
    unassigned!("add-voice", "Project", "Add Voice Track..."),
    unassigned!("add-instrument", "Project", "Add Instrument Track..."),
    unassigned!("add-audio", "Project", "Add Audio Track..."),
    unassigned!("add-group", "Project", "Insert New Group at Playhead"),
    unassigned!("loop-notes", "Transport", "Loop Selected Notes"),
    unassigned!("seek-start", "Transport", "Seek to the Beginning"),
    unassigned!("go-to-bar", "Transport", "Go to Bar"),
    unassigned!("settings", "View", "Settings"),
    unassigned!("resources", "View", "Product Manager"),
    unassigned!("previous-track", "Navigation", "Previous Track"),
    unassigned!("next-track", "Navigation", "Next Track"),
    unassigned!("previous-group", "Navigation", "Previous Group"),
    unassigned!("next-group", "Navigation", "Next Group"),
    unassigned!("voice-panel", "View", "Voice Panel"),
    unassigned!("dictionary-panel", "View", "Dictionary Panel"),
    unassigned!("effects-panel", "View", "Effects Panel"),
    unassigned!("render-panel", "View", "Render Panel"),
    unassigned!("script-panel", "View", "Script Panel"),
    shortcut!("pitch-curve", "View", "Show Pitch Curve", Num1, true, false, false),
    shortcut!("takes", "View", "Show Takes", Num2, true, false, false),
    shortcut!("scale", "View", "Show Scale", Num3, true, false, false),
    shortcut!("waveform", "View", "Show Waveform", Num4, true, false, false),
    unassigned!("toggle-snap", "View", "Snap to Grid"),
    unassigned!("tempo-tracks", "View", "Show Tempo and Time Signature Tracks"),
    unassigned!("collapse-tracks", "View", "Collapse Arrangement"),
    unassigned!("tracks-first", "View", "Arrangement Above Piano Roll"),
    unassigned!("sync-parameters", "View", "Sync Parameters with Note Movement"),
    shortcut!("new", "File", "New", N, true, false, false),
    shortcut!("open", "File", "Open...", O, true, false, false),
    shortcut!("save", "File", "Save", S, true, false, false),
    shortcut!("save-as", "File", "Save As...", S, true, true, false),
    shortcut!("import", "File", "Import...", I, true, true, false),
    shortcut!("undo", "Edit", "Undo", Z, true, false, false),
    shortcut!("redo", "Edit", "Redo", Y, true, false, false),
    shortcut!(
        "redo-alternate",
        "Edit",
        "Redo (Alternate)",
        Z,
        true,
        true,
        false
    ),
    shortcut!("select-all", "Edit", "Select All", A, true, false, false),
    shortcut!("duplicate", "Edit", "Duplicate", D, true, false, false),
    shortcut!("delete", "Edit", "Delete", delete_key(), false, false, false),
    shortcut!("lyrics", "Edit", "Insert Lyrics", L, true, false, false),
    shortcut!("split-note", "Edit", "Split Note", E, true, false, false),
    shortcut!("mute", "Edit", "Mute / Unmute", M, true, false, false),
    shortcut!(
        "lyrics-left",
        "Edit",
        "Shift Lyrics to the Left",
        ArrowLeft,
        true,
        true,
        false
    ),
    shortcut!(
        "lyrics-right",
        "Edit",
        "Shift Lyrics to the Right",
        ArrowRight,
        true,
        true,
        false
    ),
    shortcut!("snap", "Edit", "Snap to Grid", G, true, false, false),
    shortcut!("transpose", "Edit", "Transpose...", T, true, false, false),
    shortcut!(
        "octave-up",
        "Edit",
        "Raise Octave",
        ArrowUp,
        true,
        false,
        false
    ),
    shortcut!(
        "octave-down",
        "Edit",
        "Lower Octave",
        ArrowDown,
        true,
        false,
        false
    ),
    shortcut!(
        "pitch-up",
        "Edit",
        "Move Up / Raise Pitch",
        ArrowUp,
        false,
        false,
        false
    ),
    shortcut!(
        "pitch-down",
        "Edit",
        "Move Down / Lower Pitch",
        ArrowDown,
        false,
        false,
        false
    ),
    shortcut!(
        "simplify",
        "Parameters",
        "Simplify Parameters",
        S,
        false,
        false,
        true
    ),
    shortcut!(
        "anchors",
        "Parameters",
        "Create Anchor Points",
        A,
        false,
        false,
        true
    ),
    shortcut!(
        "retake",
        "Retakes",
        "Generate a New Take",
        T,
        false,
        false,
        true
    ),
    shortcut!(
        "prune-retakes",
        "Retakes",
        "Crop to Active Takes",
        T,
        false,
        true,
        true
    ),
    shortcut!(
        "play",
        "Transport",
        "Play / Pause",
        Space,
        false,
        false,
        false
    ),
    shortcut!("stop", "Transport", "Stop", Space, true, false, false),
    shortcut!("record", "Transport", "Record MIDI", R, false, false, false),
    shortcut!(
        "end",
        "Transport",
        "Seek to the End",
        End,
        true,
        false,
        false
    ),
    shortcut!("loop", "Transport", "Loop Playback", L, false, false, true),
    shortcut!("metronome", "Transport", "Metronome", M, false, false, true),
    shortcut!(
        "left",
        "Navigation",
        "Move Left / Move Playhead Backward",
        ArrowLeft,
        false,
        false,
        false
    ),
    shortcut!(
        "right",
        "Navigation",
        "Move Right / Move Playhead Forward",
        ArrowRight,
        false,
        false,
        false
    ),
    shortcut!(
        "note-panel",
        "Tools",
        "Note Properties Panel",
        B,
        true,
        false,
        false
    ),
    shortcut!(
        "select-tool",
        "Tools",
        "Selection Tool",
        Num1,
        false,
        false,
        true
    ),
    shortcut!(
        "draw-tool",
        "Tools",
        "Pencil Tool",
        Num2,
        false,
        false,
        true
    ),
    shortcut!(
        "anchor-tool",
        "Tools",
        "Pitch Anchor Tool",
        Num3,
        false,
        false,
        true
    ),
    shortcut!(
        "pitch-tool",
        "Tools",
        "Pitch Drawing Tool",
        Num4,
        false,
        false,
        true
    ),
    shortcut!("instrument-eraser", "Tools", "Eraser Tool", Num5, false, false, true),
    unassigned!("art-clear", "Articulation", "Clear Articulations"),
    unassigned!("art-smart", "Articulation", "Smart Articulations"),
    unassigned!("art-trill", "Articulation", "Trill"),
    unassigned!("art-trill-interval", "Articulation", "Switch Trill Interval"),
    shortcut!("art-toggle-staccato", "Articulation", "Articulation: Staccato", S, false, false, false),
    shortcut!("art-toggle-tenuto", "Articulation", "Articulation: Tenuto", T, false, false, false),
    shortcut!("art-toggle-accent", "Articulation", "Articulation: Accent", A, false, false, false),
    shortcut!("art-toggle-slur", "Articulation", "Articulation: Slur", S, false, true, false),
    shortcut!("art-toggle-portamento", "Articulation", "Articulation: Portamento", P, false, false, false),
    shortcut!("art-toggle-tremolo", "Articulation", "Articulation: Tremolo", M, false, false, false),
    shortcut!("art-toggle-breath", "Articulation", "Articulation: Breath", B, false, false, false),
    shortcut!("art-toggle-harmonics", "Articulation", "Articulation: Harmonics", H, false, false, false),
    shortcut!("art-toggle-scoop", "Articulation", "Articulation: Scoop", C, false, false, false),
    shortcut!("art-toggle-doit", "Articulation", "Articulation: Doit", D, false, false, false),
    shortcut!("art-toggle-fall", "Articulation", "Articulation: Fall", F, false, false, false),
    shortcut!("art-toggle-stopped", "Articulation", "Articulation: Stopped", G, false, false, false),
    unassigned!("art-tech-arco", "Articulation", "Technique: Arco"),
    unassigned!("art-tech-c-legno", "Articulation", "Technique: C. Legno"),
    unassigned!("art-tech-pizz", "Articulation", "Technique: Pizz."),
    unassigned!("art-tech-fingerb", "Articulation", "Technique: Fingerb."),
    unassigned!("art-tech-center", "Articulation", "Technique: Center"),
    unassigned!("art-tech-bridge", "Articulation", "Technique: Bridge"),
    unassigned!("art-tech-open", "Articulation", "Technique: Open"),
    unassigned!("art-tech-straight", "Articulation", "Technique: Straight"),
    unassigned!("art-tech-cup", "Articulation", "Technique: Cup"),
    unassigned!("art-tech-stem", "Articulation", "Technique: Stem"),
    unassigned!("art-tech-senza-sordino", "Articulation", "Technique: Senza Sordino"),
    unassigned!("art-tech-con-sordino", "Articulation", "Technique: Con Sordino"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_shortcut_uses_platform_default_key() {
        let delete = ALL.iter().find(|s| s.id == "delete").unwrap();
        let expected = if cfg!(target_os = "macos") { Key::Backspace } else { Key::Delete };
        assert_eq!(delete.default.unwrap().key, expected);
    }
}
