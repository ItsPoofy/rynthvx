use eframe::egui::*;

/// Keep the originally grabbed point on the divider beneath the pointer.
pub(super) fn coordinate(ui: &Ui, response: &Response, axis: usize, boundary: f32) -> Option<f32> {
    let id = response.id.with("pointer-offset");
    if response.drag_started()
        && let Some(origin) = ui.input(|input| input.pointer.press_origin())
    {
        ui.ctx()
            .data_mut(|data| data.insert_temp(id, origin[axis] - boundary));
    }
    let target = if response.dragged() || response.drag_stopped() {
        response
            .interact_pointer_pos()
            .zip(ui.ctx().data(|data| data.get_temp::<f32>(id)))
            .map(|(pointer, offset)| pointer[axis] - offset)
    } else {
        None
    };
    if response.drag_stopped() {
        ui.ctx().data_mut(|data| data.remove::<f32>(id));
    }
    target
}

pub(super) fn lane_height(target_remaining: f32, available: f32, above: f32, below: f32) -> f32 {
    let remaining = if above + target_remaining <= available {
        target_remaining
    } else if target_remaining < available {
        target_remaining * above / (available - target_remaining)
    } else {
        f32::INFINITY
    };
    (remaining - below - 5.0).clamp(64.0, 500.0)
}
