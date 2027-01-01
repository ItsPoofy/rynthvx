use super::{
    instruments::{
        articulation,
        bindings::{ACTIONS, Binding},
    },
    settings::Preferences,
};
use crate::i18n::t;
use eframe::egui::{Key, Modifiers};

macro_rules! commands {
    ($($section:literal { $($action:ident => $name:literal $([$($key:ident $flags:expr),+])?),* $(,)? })*) => {
        #[derive(Clone,Copy,PartialEq,Eq,Debug)]
        pub enum Command { $($($action,)*)* }

        impl Command {
            pub const ALL: &[Self]=&[$($(Self::$action,)*)*];
            pub fn id(self)->&'static str {match self {$($( Self::$action=>stringify!($action), )*)*}}
            pub fn section(self)->&'static str {match self {$($( Self::$action=>t($section), )*)*}}
            fn name(self)->&'static str {match self {$($( Self::$action=>t($name), )*)*}}
            fn defaults(self)->&'static [(Key,u8)] {
                match self {$($(Self::$action=>&[$($( (Key::$key, $flags), )+)?],)*)*}
            }
        }
    }
}

const CMD: u8 = 1;
const ALT: u8 = 2;
const SHIFT: u8 = 4;

commands! {
    "文件" {
        New=>"新建" [N CMD],
        Open=>"打开…" [O CMD],
        Save=>"保存" [S CMD],
        SaveAs=>"另存为…" [S CMD|SHIFT],
        Import=>"导入…" [I CMD|SHIFT],
        ImportTracks=>"作为音轨导入…",
        ImportAudio=>"导入音频…",
        ExportMidi=>"Export as MIDI…",
        ExportUst=>"Export current group as UST...",
        ExportAudio=>"导出音频",
        Recovery=>"Open Recovery Folder",
    }
    "编辑" {
        Undo=>"撤销" [Z CMD],
        Redo=>"重做" [Y CMD,Z CMD|SHIFT],
        SelectAll=>"全选" [A CMD],
        SelectParameters=>"Select All Parameters" [A CMD|SHIFT],
        SelectNoteParameters=>"Select Note Parameters" [A CMD|ALT],
        SyncParameters=>"Sync Parameters with Note Movement",
        Deselect=>"取消选择" [Escape 0],
        Delete=>"删除所选内容" [Delete 0,Backspace 0],
        Duplicate=>"重复" [D CMD],
        Copy=>"复制" [C CMD],
        Cut=>"剪切" [X CMD],
        Paste=>"粘贴" [V CMD],
    }
    "查看" {
        TempoTracks=>"显示曲速和拍号轨",
        CollapseTracks=>"折叠编排",
        TracksFirst=>"编排位于上方",
        Snap=>"Snap to Grid",
        BackgroundNotes=>"Show Notes from Other Tracks",
        PitchCurve=>"Show Pitch Curve" [Num1 CMD],
        Takes=>"Show Takes" [Num2 CMD],
        Scale=>"Show Scale" [Num3 CMD],
        Waveform=>"显示波形" [Num4 CMD],
        VoicePanel=>"歌声",
        NotePanel=>"音符面板" [B CMD],
        Dictionary=>"词典",
        Effects=>"Effects",
        Render=>"Render",
        Scripts=>"脚本",
        Resources=>"Manage Resources",
        Settings=>"设置",
    }
    "工具与视野" {
        NotePointer=>"Note Edit Tool" [Num1 ALT],
        NotePencil=>"Note Pencil Tool" [Num2 ALT],
        PitchPointer=>"Pitch Edit Tool" [Num3 ALT],
        PitchPencil=>"Pitch Pencil Tool" [Num4 ALT],
        NotesMode=>"Note Mode" [Num1 ALT],
        PitchMode=>"Pitch Mode" [Num2 ALT],
        Pointer=>"Edit Tool" [Num3 ALT],
        Pencil=>"Pencil Tool" [Num4 ALT],
        Eraser=>"Eraser Tool" [Num5 ALT],
    }
    "修改" {
        FillLyrics=>"填入歌词…" [L CMD],
        ShiftRight=>"Shift Lyrics Right" [ArrowRight CMD|SHIFT],
        ShiftLeft=>"Shift Lyrics Left" [ArrowLeft CMD|SHIFT],
        ResetPitch=>"Reset Pitch",
        ResetPhones=>"Reset Phonemes",
        ResetTiming=>"Reset Phoneme Timing and Strength",
        ResetTuning=>"Reset Note Fine Tuning",
        MuteNotes=>"静音音符" [M CMD],
        SplitNote=>"Split Note",
        JoinNotes=>"Join Notes",
        Simplify=>"Simplify Parameters" [S ALT],
        Anchors=>"Add Anchor Points" [A ALT],
        TracePitch=>"Trace Pitch into Control Points",
        Align=>"Align to Grid" [G CMD],
        Quantize=>"智能量化",
        RemoveGaps=>"Remove Short Gaps",
        Transpose=>"移调" [T CMD],
        SemitoneUp=>"Raise a Semitone" [ArrowUp 0],
        SemitoneDown=>"Lower a Semitone" [ArrowDown 0],
        OctaveUp=>"升高八度" [ArrowUp CMD],
        OctaveDown=>"降低八度" [ArrowDown CMD],
        MergeGroups=>"Merge Groups",
        Unlink=>"解除组链接",
        SplitUnison=>"Split Unison into Tracks",
    }
    "自动处理" {
        NewTake=>"重录新的采样" [T ALT],
        Prune=>"裁剪保留使用采样" [T ALT|SHIFT],
        Ornament=>"Ornament Selected Notes",
        Extract=>"Extract Notes from Audio",
        AnalyzeTempo=>"检测曲速",
    }
    "项目" {
        AddVoice=>"添加歌声音轨…",
        AddInstrument=>"Add Instrument Track...",
        AddAudio=>"添加音频音轨…",
        AddGroup=>"在走带处插入新组",
        SelectResource=>"设置歌声",
        PreviousTrack=>"Previous Track",
        NextTrack=>"Next Track",
        PreviousGroup=>"Previous Group",
        NextGroup=>"Next Group",
        PreviousNote=>"Previous Note" [Tab SHIFT],
        NextNote=>"Next Note" [Tab 0],
    }
    "走带控制" {
        Play=>"播放 / 暂停" [Space 0],
        Stop=>"停止" [Space CMD],
        Record=>"Record MIDI" [R 0],
        Loop=>"循环播放" [L ALT],
        LoopNotes=>"Loop Selected Notes",
        Metronome=>"节拍器" [M ALT],
        Start=>"跳到开头",
        End=>"跳到结尾" [End CMD],
        GoToBar=>"Go to Bar",
        StepRight=>"Move Playhead Right" [ArrowRight 0],
        StepLeft=>"Move Playhead Left" [ArrowLeft 0],
    }
}

fn flags(m: Modifiers) -> u8 {
    u8::from(m.command || m.ctrl) * CMD | u8::from(m.alt) * ALT | u8::from(m.shift) * SHIFT
}

impl Command {
    pub fn visible(self, ix: bool) -> bool {
        use Command::*;
        match self {
            NotePointer | NotePencil | PitchPointer | PitchPencil | FillLyrics | ShiftRight | ShiftLeft
            | ResetPhones | ResetTiming | SplitUnison | Ornament => !ix,
            NotesMode | PitchMode | Pointer | Pencil | Eraser => ix,
            _ => true,
        }
    }

    pub fn label(self, ix: bool) -> &'static str {
        use Command::*;
        match self {
            VoicePanel if ix => t("Track"),
            Dictionary if ix => t("Mic Mixer"),
            SelectResource if ix => t("Select Instrument"),
            SelectParameters if ix => t("Select All Automation Points"),
            SelectNoteParameters if ix => t("Select Automation Points for Notes"),
            SyncParameters if ix => t("Move Automation with Notes"),
            _ => self.name(),
        }
    }

    pub fn assignable(self, ix: bool) -> bool {
        !matches!(self, Self::Deselect | Self::Copy | Self::Cut | Self::Paste)
            && !(self == Self::Record && ix)
    }

    pub fn default_bindings(self) -> impl Iterator<Item = Binding> {
        self.defaults().iter().map(|&(key, mask)| Binding {
            key: key.name().to_owned(),
            command: mask & CMD != 0,
            alt: mask & ALT != 0,
            shift: mask & SHIFT != 0,
        })
    }

    pub fn shortcut(self, preferences: &Preferences, ix: bool) -> String {
        if ix && self == Self::Record {
            return "*".into();
        }
        let label = if let Some(binding) = preferences.editor_shortcuts.get(self.id()) {
            binding.as_ref().map_or_else(String::new, Binding::label)
        } else {
            self.default_bindings().map(|b| b.label()).collect::<Vec<_>>().join(", ")
        };
        super::chrome::shortcut_text(&label)
    }

    pub fn hint(
        self,
        response: eframe::egui::Response,
        prefs: &Preferences,
        ix: bool,
    ) -> eframe::egui::Response {
        response.on_hover_ui(|ui| {
            let label = self.label(ix);
            let key = self.shortcut(prefs, ix);
            if key.is_empty() {
                ui.label(label);
            } else {
                ui.label(format!("{label} ({key})"));
            }
        })
    }

    pub fn button(self, app: &crate::app::App) -> eframe::egui::Button<'static> {
        let ix = app.editor.current_track().is_instrument();
        eframe::egui::Button::new(self.label(ix)).shortcut_text(self.shortcut(&app.preferences, ix))
    }

    pub fn transport(self) -> bool {
        matches!(self, Self::Play | Self::Stop | Self::Record | Self::End | Self::Metronome | Self::Loop)
    }

    fn matches(self, prefs: &Preferences, key: Key, modifiers: Modifiers, ix: bool) -> bool {
        if !self.visible(ix) || (self == Self::Record && ix) {
            return false;
        }
        if let Some(binding) = prefs.editor_shortcuts.get(self.id()) {
            return binding.as_ref().is_some_and(|b| b.matches(key, modifiers));
        }
        self.defaults().contains(&(key, flags(modifiers)))
    }

    pub fn resolve(prefs: &Preferences, key: Key, modifiers: Modifiers, ix: bool) -> Option<Self> {
        Self::ALL.iter().copied().find(|c| c.matches(prefs, key, modifiers, ix))
    }
}

pub fn conflict(
    prefs: &Preferences,
    except: Option<Command>,
    articulation_name: Option<&str>,
    target: &Binding,
) -> Option<String> {
    let key = Key::from_name(&target.key)?;
    let modifiers = Modifiers {
        command: target.command,
        ctrl: target.command,
        alt: target.alt,
        shift: target.shift,
        ..Default::default()
    };
    for ix in [false, true] {
        if except.is_some_and(|c| !c.visible(ix) || !c.assignable(ix))
            || (!ix && articulation_name.is_some())
        {
            continue;
        }
        if let Some(other) = Command::ALL
            .iter()
            .copied()
            .find(|c| Some(*c) != except && c.matches(prefs, key, modifiers, ix))
        {
            return Some(other.label(ix).to_owned());
        }
        if ix
            && let Some((name, _)) = ACTIONS.iter().find(|(name, _)| {
                Some(*name) != articulation_name
                    && prefs.instrument_shortcuts.get(name).as_ref() == Some(target)
            })
        {
            return Some(articulation::title(name));
        }
    }
    None
}
