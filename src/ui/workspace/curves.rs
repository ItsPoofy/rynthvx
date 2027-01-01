use crate::{
    app::App,
    ui::{self, child, state::DragPayload},
};
use eframe::egui::*;

pub(super) struct Stack {
    instrument: bool,
    waveform: f32,
    timing: f32,
    lanes: Vec<(u64, f32)>,
    height: f32,
    content: f32,
}

impl Stack {
    pub(super) fn new(app: &App, room: f32) -> Self {
        let instrument = app.editor.current_track().is_instrument();
        let show_timing =
            if instrument { app.view.instrument_lanes.active.is_some() } else { app.view.phonemes };
        let mut waveform = if instrument && app.show_waveform { 100. } else { 0. };
        let mut timing = if !show_timing {
            0.
        } else if instrument {
            67.
        } else {
            100.
        };
        let mut lanes = app
            .view
            .lanes
            .iter()
            .filter(|l| !instrument && l.visible)
            .map(|l| (l.id, l.height))
            .collect::<Vec<_>>();
        let controls = if instrument { 34. } else { 54. };
        let rows = (4. * app.view.row_height).clamp(68., 108.);
        let min_lane = if lanes.is_empty() && !show_timing { 30. } else { 68. };
        let budget = (room - controls - rows).max(min_lane).min((room - controls - 36.).max(0.));
        let desired = waveform + timing + lanes.iter().map(|(_, h)| h).sum::<f32>();
        if desired > budget && budget > 0. {
            let factor = budget / desired;
            if waveform > 0. {
                waveform = (waveform * factor).max(32.);
            }
            if timing > 0. {
                timing = (timing * factor).max(if instrument { 56. } else { 68. });
            }
            for (_, height) in &mut lanes {
                *height = (*height * factor).max(64.);
            }
        }
        let content = waveform + timing + lanes.iter().map(|(_, h)| h).sum::<f32>();
        Self { instrument, waveform, timing, lanes, height: content.min(budget), content }
    }

    pub(super) fn height(&self) -> f32 {
        self.height
    }

    pub(super) fn draw(self, app: &mut App, ui: &mut Ui, rect: Rect) {
        if rect.height() < 1. {
            return;
        }
        if self.content <= self.height + 0.1 {
            self.lanes(app, ui, rect, false);
            return;
        }
        let mut container = child(ui, rect, "lane-stack");
        let wheel = ui.input(|i| i.modifiers.is_none() && !i.pointer.any_down());
        ScrollArea::vertical()
            .id_salt(("lane-stack", self.instrument))
            .min_scrolled_height(self.height)
            .max_height(self.height)
            .scroll_source(scroll_area::ScrollSource {
                mouse_wheel: wheel,
                ..scroll_area::ScrollSource::SCROLL_BAR
            })
            .auto_shrink([false, false])
            .show(&mut container, |ui| {
                let r = ui.allocate_space(vec2(ui.available_width(), self.content)).1;
                self.lanes(app, ui, r, true);
            });
    }

    fn lanes(self, app: &mut App, ui: &mut Ui, rect: Rect, scrolling: bool) {
        let mut top = rect.top();
        let mut section = |height: f32| {
            let r = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), height));
            top += height;
            r
        };
        if self.waveform > 0. {
            let r = section(self.waveform);
            ui::instruments::visuals::waveform_lane(app, &child(ui, r, "instrument-waveform"));
        }
        let target = ui.data_mut(|d| d.remove_temp::<Option<u64>>(Id::new("show-new-lane")));
        if self.timing > 0. {
            let r = section(self.timing);
            if scrolling && target == Some(None) {
                ui.scroll_to_rect(r, Some(Align::Center));
            }
            if self.instrument {
                ui::instruments::lanes::show(app, &mut child(ui, r, "instrument-lane"));
            } else {
                ui::phonemes::show(app, &mut child(ui, r, "phonemes"));
            }
        }
        let mut reorder = None;
        for (id, height) in self.lanes {
            let r = section(height);
            let divider = Rect::from_min_max(r.min - vec2(0., 1.), r.right_top() + vec2(0., 4.));
            if scrolling && target == Some(Some(id)) {
                ui.scroll_to_rect(r, Some(Align::Center));
            }
            let response = ui
                .interact(divider, Id::new(("lane-divider", id)), Sense::drag())
                .on_hover_cursor(CursorIcon::ResizeVertical);
            if response.dragged()
                && let Some(l) = app.view.lanes.iter_mut().find(|l| l.id == id)
            {
                l.height = (l.height - response.drag_delta().y).clamp(64., 500.);
            }
            ui::lanes::show(app, &mut child(ui, r, ("lane", id)), id);
            if let Some(payload) = DragAndDrop::payload::<DragPayload>(ui.ctx())
                && let DragPayload::Lane(source) = *payload
                && source != id
            {
                let response = ui.interact(r, Id::new(("lane-drop", id)), Sense::hover());
                if response.contains_pointer() {
                    ui.painter().hline(r.x_range(), r.top(), Stroke::new(3., ui::theme::accent(ui)));
                    if response.dnd_release_payload::<DragPayload>().is_some() {
                        reorder = Some((source, id));
                    }
                }
            }
        }
        if let Some((source, target)) = reorder
            && let Some(old) = app.view.lanes.iter().position(|l| l.id == source)
            && let Some(at) = app.view.lanes.iter().position(|l| l.id == target)
        {
            let lane = app.view.lanes.remove(old);
            app.view.lanes.insert(if old < at { at - 1 } else { at }, lane);
        }
    }
}
