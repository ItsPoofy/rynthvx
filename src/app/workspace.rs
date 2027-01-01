use super::{App, ViewState};
use crate::{model::new_id, storage};
use std::path::Path;

#[derive(Default)]
pub(super) struct Layouts {
    active: Option<bool>,
    alternate: Option<ViewState>,
    saved: [String; 2],
}

fn layout_path(path: &Path, instrument: bool) -> std::path::PathBuf {
    if instrument { path.with_file_name("instrument-workspace.json") } else { path.to_owned() }
}

fn read(path: &Path, instrument: bool) -> Result<ViewState, String> {
    let path = layout_path(path, instrument);
    if !path.exists() {
        return Ok(ViewState::initial(instrument));
    }
    let mut view = std::fs::read(&path)
        .map_err(|e| e.to_string())
        .and_then(|raw| serde_json::from_slice::<ViewState>(&raw).map_err(|e| e.to_string()))
        .map_err(|e| crate::lformat!("无法读取工作区：{e}"))?;
    if !view.valid() {
        return Err(crate::i18n::t("保存的工作区尺寸或结构无效，已重置布局").into());
    }
    for lane in &mut view.lanes {
        lane.id = new_id();
    }
    view.instrument_lanes.curve.id = new_id();
    Ok(view)
}

impl App {
    pub(super) fn project_layout(&mut self) {
        let instrument = self.editor.current_track().is_instrument();
        if self.layouts.active == Some(instrument) {
            return;
        }
        let next = self.layouts.alternate.take().unwrap_or_else(|| {
            if let Some(path) = self.settings_path.as_ref() {
                match read(path, instrument) {
                    Ok(value) => return value,
                    Err(message) => self.error = Some(message),
                }
            }
            ViewState::initial(instrument)
        });
        let old = std::mem::replace(&mut self.view, next);
        if self.layouts.active.replace(instrument).is_some() {
            self.layouts.alternate = Some(old);
        }
    }

    pub(super) fn save_layouts(&mut self) -> Result<(), String> {
        let Some(path) = self.settings_path.as_ref() else { return Ok(()) };
        let Some(instrument) = self.layouts.active else { return Ok(()) };
        for (mode, view) in [(instrument, Some(&self.view)), (!instrument, self.layouts.alternate.as_ref())]
        {
            let Some(view) = view else { continue };
            let value = serde_json::to_string_pretty(view).map_err(|e| e.to_string())?;
            let saved = &mut self.layouts.saved[usize::from(mode)];
            if value == *saved {
                continue;
            }
            let target = layout_path(path, mode);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            storage::atomic_write(&target, value.as_bytes())?;
            *saved = value;
        }
        Ok(())
    }
}
