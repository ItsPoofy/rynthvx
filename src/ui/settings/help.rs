use crate::{i18n::t, ui::theme::*};
use eframe::egui::*;

// Shared settings tooltips, also searched by the Settings search field.
const ENTRIES: &[(&str, &str)] = &[
    (
        "Audio2Score Model Folder",
        "Choose the folder containing audio2score.dnni and audio2score-b.bin for audio-to-note extraction. Auto finds the installed models.",
    ),
    (
        "Target Dictionary Folder",
        "Choose the clf-data2 dictionary folder used by pronunciation models. Auto uses the detected editor installation.",
    ),
    (
        "Horizontal Scroll Speed",
        "Adjust horizontal scrolling in the Piano Roll and Arrangement using Shift + wheel or a horizontal mouse wheel.",
    ),
    (
        "Opening SV1 Projects",
        "Choose whether to keep SV1 settings, apply all project conversion options, or ask when opening an SV1 project. Decisions remembered in a project take precedence.",
    ),
    (
        "Force Unified Phoneme Data for Legacy Voices",
        "Use the selected unified phoneme data for legacy voices. This changes phoneme conversion and is intended for compatibility diagnostics.",
    ),
    (
        "Show Status Bar",
        "Show a status bar at the bottom of the screen that displays usage tips and information.",
    ),
    (
        "Show Control Hints",
        "Show usage hints when hovering over a control.",
    ),
    (
        "Show Contextual Tooltips",
        "Get usage tips when the program detects a situation where a tooltip may be helpful.",
    ),
    (
        "Follow Playheads During Playback",
        "Automatically scroll to the next page when the playhead reaches the end of the current view.",
    ),
    (
        "Prevent Note Overlap During Resizing",
        "Automatically resize the neighboring note when you extend the head or tail of a note, to prevent notes from overlapping.",
    ),
    (
        "Prevent Note Overlap During Dragging/Note Creation",
        "Automatically resize the other note when you place a note on top of another note, or drag a note towards its neighbor, to prevent notes from overlapping.",
    ),
    (
        "Show Silence Indicators",
        "Highlight the small gaps between notes to make them easier to spot.",
    ),
    (
        "Split Lyrics by Spaces",
        "When a space is entered into the lyrics editor, finalize the editing of the current note and open the lyrics editor for the next note.",
    ),
    (
        "Prevent Group Overlap During Resizing",
        "Automatically resize the neighboring group when you extend the head or tail of a group, to prevent groups from overlapping.",
    ),
    (
        "Prevent Group Overlap During Dragging",
        "Automatically resize the other group when you drag a group towards its neighbor, to prevent groups from overlapping.",
    ),
    (
        "Parameter Erasing Behavior",
        "Set the behavior when erasing the parameters in Freehand Mode.",
    ),
    (
        "Auto Insert Anchor Points",
        "Insert additional control points on the left and right sides of a note when you create a new control point in the Parameter Panel.",
    ),
    (
        "Sync Parameters with Note Movement",
        "When moving or deleting notes, also move or remove the control points in the parameter panel within each note's time range. When moving notes onto existing curves, the moved points replace the destination points.",
    ),
    (
        "Automatic Language Detection",
        "Detect and set the language for a group based on the lyrics, when a voice is loaded.",
    ),
    (
        "Show Character Image",
        "Display an image for the voice (if available) on the background of the Piano Roll for demonstration purposes.",
    ),
    (
        "Default Pasting Behavior",
        "Choose whether copied notes are placed at the playhead or at the same position in the current view.",
    ),
    (
        "Pasting Groups",
        "Pasting into an existing group merges notes. This setting controls pastes that create new groups. Linked groups share their notes; separate copies can be edited independently.",
    ),
    (
        "Double Expression Display Range",
        "Double the displayed ranges of voice parameters and their automation lanes, within the selected voice's limits.",
    ),
    (
        "Microtonality",
        "Enable custom tunings, imported scales and individual note offsets in cents.",
    ),
    (
        "Show OpenUtau Pitch Editing",
        "Show OpenUtau pitch and vibrato controls for Manual notes, with per-note switches and a group default for new flat notes.",
    ),
    (
        "Paste Note Automation into the Focused Lane",
        "Paste the copied notes' automation for the focused parameter lane at the playhead.",
    ),
    (
        "Enable Experimental Controls",
        "Enable microtonal and OpenUtau editing, voice blending, growl, and the synthesis options below.",
    ),
    (
        "Double Vocal Mode Display Range",
        "Extend the Vocal Mode sliders and automation range from 150% to 300%.",
    ),
    (
        "Show Negative Vocal Mode Range",
        "Allow negative Vocal Mode values down to -150%, or -300% with the doubled range.",
    ),
    (
        "Random Vocal Mode Blending",
        "Show seed and amount controls for blending the voice's Vocal Modes in repeatable combinations.",
    ),
    (
        "Separate Pitch, Timbre and Pronunciation Curves",
        "Edit separate Vocal Mode curves for pitch, timbre and pronunciation on SV2 voices, and timbre on SV1 voices.",
    ),
    (
        "Voice Blending",
        "Mix the current voice with up to three installed voices, using separate renders or the main voice's timing and pitch.",
    ),
    (
        "Random Voice Blending",
        "Generate repeatable mix ratios for the voices selected in Voice Blending.",
    ),
    (
        "Growl",
        "Control growl strength and modulation frequency for the track or group in the Voice and Parameter panels.",
    ),
    (
        "Harmonic, Aspiration and Ring Modulation Controls",
        "Adjust the levels of voiced harmonics and breath noise separately, and apply ring modulation to the harmonic signal.",
    ),
    (
        "Vibrato on Trilled Notes",
        "Allow instrument vibrato on notes that also use a trill articulation.",
    ),
    (
        "Enable Local Agent Bridge",
        "Allow local automation clients to read and edit the open project through the agent bridge.",
    ),
    (
        "GRU_OVERRIDE_ENABLE",
        "Run GRU layers using their learned biases with their input and recurrent weights set to zero.",
    ),
    (
        "DNNI_V4_SIGNATURES_ACCEPT_ANY",
        "Skips archive signature and index digest verification. Enable only when diagnosing a bank whose archive checks fail.",
    ),
    (
        "VOCODER_OVERRIDE_ENABLE",
        "Replace the voice's vocoder with a selected model file or installed donor voice.",
    ),
    (
        "Override Instrument Waveform Programs",
        "Replace an instrument's waveform generator with a selected model file or installed donor instrument.",
    ),
    (
        "Offline Performance (Experimental)",
        "Use the installed local performance controller to predict instrument dynamics, articulations, pitch drift and vibrato.",
    ),
    (
        "R2_FLAT_CONTROLS",
        "Show vocoder selection, harmonic and aspiration output, phoneme mixing, and default Vocal Mode weight controls in the Voice panel.",
    ),
    (
        "Use TIFA + GAME for Audio Transcription",
        "Extract note pitches and timings with GAME, and align supplied lyrics to the notes with TIFA.",
    ),
];

pub(super) fn text(label: &str) -> Option<&'static str> {
    ENTRIES
        .iter()
        .find(|(name, _)| t(name) == label)
        .map(|(_, hint)| t(hint))
}

pub(super) fn circle(ui: &mut Ui, text: &str) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    let painter = ui.painter();
    painter.circle_stroke(rect.center(), 6.0, Stroke::new(1.0, MUTED()));
    painter.text(
        rect.center() + vec2(0.0, -0.25),
        Align2::CENTER_CENTER,
        "?",
        FontId::proportional(10.0),
        MUTED(),
    );
    if !response.contains_pointer() || ui.input(|input| input.pointer.any_down()) {
        return;
    }

    // Tooltip content uses intrinsic text width, capped at 300 px.
    let maximum_width = 300.0_f32.min((ui.ctx().content_rect().width() - 48.0).max(1.0));
    let width = ui.painter().layout_no_wrap(
        text.to_owned(),
        TextStyle::Body.resolve(ui.style()),
        TEXT(),
    ).size().x.min(maximum_width).max(1.0);
    let mut tooltip = Tooltip::for_widget(&response).width(width);
    tooltip.popup = tooltip
        .popup
        .align(RectAlign::BOTTOM)
        .align_alternatives(&[RectAlign::TOP])
        .gap(8.0)
        .layout(Layout::top_down(Align::Min))
        .frame(
            Frame::popup(ui.style())
                .fill(CANVAS())
                .stroke(Stroke::new(1.0, DIVIDER()))
                .corner_radius(6)
                .inner_margin(Margin::symmetric(16, 12)),
        );
    if let Some(shown) = tooltip.show(|ui| {
        ui.set_width(width);
        ui.add(Label::new(text).selectable(false).wrap());
        ui.painter().clone()
    }) {
        let bubble = shown.response.rect;
        let below = bubble.top() >= rect.bottom();
        let edge = if below { bubble.top() } else { bubble.bottom() };
        let tip = if below { edge - 6.0 } else { edge + 6.0 };
        let x = rect.center().x.clamp(bubble.left() + 12.0, bubble.right() - 12.0);
        // Keep the arrow hidden during sizing and fade it with the bubble.
        shown.inner.with_clip_rect(ui.ctx().content_rect()).add(Shape::convex_polygon(
            vec![pos2(x - 6.0, edge), pos2(x, tip), pos2(x + 6.0, edge)],
            CANVAS(),
            Stroke::NONE,
        ));
    }
}
