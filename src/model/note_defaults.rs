use super::{Group, NoteMode};

impl Group {
    pub fn default_note_mode(&self) -> Option<NoteMode> {
        self.extra
            .get("rynthvDefaultNoteMode")
            .and_then(serde_json::Value::as_str)
            .and_then(|value| NoteMode::parse(value).ok())
    }

    pub fn set_default_note_mode(&mut self, mode: NoteMode) {
        self.extra
            .insert("rynthvDefaultNoteMode".into(), mode.id().into());
    }
}
