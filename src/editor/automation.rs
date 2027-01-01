use super::Editor;
use crate::model::{Automation, Parameter};

impl Editor {
    pub fn automation(&self, target: &Parameter) -> Option<&Automation> {
        self.group()?.automation(target)
    }

    pub(crate) fn check_automation_target(&self, target: &Parameter) -> Result<(), String> {
        if self.current_track().is_instrumental()
            || matches!(target, Parameter::Rap)
            || matches!(target,Parameter::VocalMode(name) if name.trim().is_empty())
        {
            return Err("请先选择可编辑参数".into());
        }
        Ok(())
    }

    pub fn replace_automation_points(
        &mut self,
        target: &Parameter,
        points: Vec<(i64, f64)>,
    ) -> Result<bool, String> {
        self.check_automation_target(target)?;
        let current = self.automation(target);
        if current.map_or(&[][..], |curve| curve.points.as_slice()) == points.as_slice() {
            return Ok(false);
        }
        let mut candidate = Automation { points, ..Default::default() };
        if let Some(current) = current {
            candidate.mode.clone_from(&current.mode);
        }
        candidate.validate()?;
        self.group_mut().ok_or("请先选择音符组")?.automation_mut(target).points = candidate.points;
        Ok(true)
    }
}
