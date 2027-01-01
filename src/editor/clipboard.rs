mod capture;
pub(super) mod curves;
mod groups;
mod plan;
pub(super) mod regions;

use super::Editor;
use crate::model::*;
use plan::PastePlan;
use rynthv::clipboard::{self, Content};
type NoteClipboard = Content;

impl Editor {
    pub(crate) fn selected_automation_ranges(&self) -> Vec<(i64, i64)> {
        let Some(reference) = self.active_ref() else { return Vec::new() };
        let offset = reference.blick_offset;
        let notes = self.notes().iter().filter_map(|note| {
            let (begin, end) = reference.note_range(note)?;
            Some((begin.saturating_sub(offset), end.saturating_sub(offset), self.selected.contains(&note.id)))
        }).collect();
        regions::selected_bounds(notes)
    }

    pub fn copy_content(&self, parameters: bool) -> Result<Option<Content>, String> {
        if self.group_focus {
            self.capture_groups()
        } else {
            self.capture_note_selection(parameters, &self.selected)
        }
    }
    pub(crate) fn paste_destination(&self, data:&Content, at:i64)->Option<&GroupRef> {
        if data.notes.is_empty() {self.active_ref()}
        else {Some(PastePlan::target_reference(self,at,false).unwrap_or(&self.current_track().main_ref))}
    }
    pub(crate) fn paste_content_checked(&mut self, data:Content, at:i64, linked:bool,
        admit:&impl Fn(&Editor,&Content,i64)->Result<(),String>)->Result<usize,String> {
        data.validate()?;
        if !data.groups.is_empty()
            && (!data.notes.is_empty()
                || !data.pitch_controls.is_empty()
                || !data.parameters.is_empty())
        {
            let origin = data.origin().ok_or("剪贴板数据无效。")?;
            let selection = self.selection();
            let mut next = Editor::new(self.project.clone());
            next.restore_selection(selection.clone());
            let mut groups = data.clone();
            groups.notes.clear();
            groups.pitch_controls.clear();
            groups.parameters.clear();
            let group_at = at
                .checked_add(
                    groups
                        .origin()
                        .unwrap()
                        .checked_sub(origin)
                        .ok_or("粘贴位置超出可用范围。")?,
                )
                .ok_or("粘贴位置超出可用范围。")?;
            let mut count = next.paste_groups_linked(&groups, group_at, linked)?;
            next.restore_selection(selection);
            let mut inner = data;
            inner.groups.clear();
            inner.library.clear();
            inner.tracks.clear();
            let inner_at = at
                .checked_add(
                    inner
                        .origin()
                        .ok_or("剪贴板数据无效。")?
                        .checked_sub(origin)
                        .ok_or("粘贴位置超出可用范围。")?,
                )
                .ok_or("粘贴位置超出可用范围。")?;
            count += next.paste_content_checked(inner, inner_at,linked,admit)?;
            let selected = next.selection();
            self.finish();
            self.begin("粘贴");
            self.project = next.project;
            self.restore_selection(selected);
            self.finish();
            return Ok(count);
        }
        if !data.groups.is_empty() {
            return self.paste_groups_linked(&data, at, linked);
        }
        admit(self,&data,at)?;
        if data.notes.is_empty() {
            let reference = self.active_ref().ok_or("请先选择音符组。")?.clone();
            let delta = at
                .checked_sub(reference.blick_offset)
                .and_then(|v| v.checked_sub(data.origin()?))
                .ok_or("粘贴位置超出可用范围。")?;
            let mut group = self.group().ok_or("请先选择音符组。")?.clone();
            let minimum = reference
                .blick_offset
                .checked_neg()
                .ok_or("粘贴位置超出可用范围。")?;
            let count = curves::paste(&mut group, &data, delta, minimum)?;
            self.finish();
            self.begin("粘贴");
            *self.group_mut().unwrap() = group;
            self.finish();
            return Ok(count);
        }
        let plan = PastePlan::prepare(self, &data, at, false)?;
        self.finish();
        self.begin("粘贴音符");
        let count = plan.apply(self);
        self.finish();
        Ok(count)
    }
    pub fn duplicate_selected(&mut self, parameters: bool) -> Result<usize, String> {
        let selection=self.history.repeat_selection(self.reference, &self.selected);
        let Some(data) = self.capture_note_selection(parameters,selection)? else {
            return Ok(0);
        };
        let at = data
            .notes
            .iter()
            .try_fold(i64::MIN, |latest, note| {
                note.onset.checked_add(note.duration).map(|end| latest.max(end))
            })
            .ok_or("所选音符的时间跨度超出可用范围。")?;
        let plan = PastePlan::prepare(self, &data, at, true)?;
        self.finish();
        self.begin("重复音符");
        let count = plan.apply(self);
        // A repeated phrase can straddle the clip edge. Other edits target visible notes only.
        let copies = (count>1).then(|| self.selected.clone());
        self.finish();
        if let (Some(reference), Some(all))=(self.reference,copies)
            && !self.selected.is_empty() && self.selected.len()<all.len() {
            self.history.mark_repeat(reference, &self.selected, all);
        }
        Ok(count)
    }
}
