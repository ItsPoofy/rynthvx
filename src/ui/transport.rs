mod keyboard;
mod toggle;
pub use keyboard::shortcuts;

use super::{child, icons::Icon};
use crate::{app::App, i18n::t};
use eframe::egui::*;

pub fn show(app: &mut App, ui: &mut Ui) {
    let rect = ui.max_rect();
    let instrument = app.editor.current_track().is_instrument();
    let narrow = rect.width() < if instrument { 760. } else { 615. };
    let width: f32 = if instrument && !narrow {
        672.
    } else if narrow {
        483.
    } else {
        532.
    };
    let offset = if instrument && !narrow { 28. } else { 0. };
    let center = rect.center() + vec2(offset, 0.);
    let mut area =
        child(ui, Rect::from_center_size(center, vec2(width.min(rect.width()), 34.)), "transport");
    if rect.width() < width {
        ScrollArea::horizontal()
            .id_salt("narrow-transport")
            .auto_shrink([false, false])
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut area, |ui| row(app, ui, instrument, narrow));
    } else {
        row(app, &mut area, instrument, narrow);
    }
    if rect.width() > width + 102. + offset * 2. {
        let side = if instrument { 26. } else { 27. };
        Icon::Brand.paint(
            ui,
            Rect::from_center_size(
                rect.right_center() - vec2(if instrument { 30. } else { 22. }, 0.),
                Vec2::splat(side),
            ),
            Color32::WHITE,
        );
    }
}

fn row(app: &mut App, ui: &mut Ui, instrument: bool, narrow: bool) {
    use super::shortcuts::Command;
    let tile = if narrow {
        28.
    } else if instrument {
        40.
    } else {
        32.
    };
    let theme = toggle::Style { instrument, tile };
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        let playing = app.editor.transport.playing;
        if theme
            .control(
                ui,
                if playing { Icon::Pause } else { Icon::Play },
                Command::Play,
                &app.preferences,
                0,
                playing,
                true,
            )
            .clicked()
        {
            app.stop_midi_recording(true);
            app.editor.transport.toggle();
        }
        if theme.control(ui, Icon::Stop, Command::Stop, &app.preferences, 1, false, true).clicked() {
            app.stop_midi_recording(true);
            app.editor.transport.stop();
        }
        if theme
            .control(
                ui,
                Icon::Record,
                Command::Record,
                &app.preferences,
                2,
                app.recording.active(),
                app.can_toggle_midi_recording(),
            )
            .clicked()
        {
            app.toggle_midi_recording();
        }
        if theme.control(ui, Icon::Rewind, Command::Start, &app.preferences, 3, false, true).clicked() {
            app.editor.transport.position = 0;
        }
        if theme.control(ui, Icon::Forward, Command::End, &app.preferences, 4, false, true).clicked() {
            app.editor.transport.position = app.editor.project.end();
        }
        let transport = &mut app.editor.transport;
        if theme
            .control(ui, Icon::Loop, Command::Loop, &app.preferences, 5, transport.looping, true)
            .clicked()
        {
            transport.looping = !transport.looping;
            app.preferences.looping = transport.looping;
        }
        ui.add_space(if narrow {
            8.
        } else if instrument {
            24.
        } else {
            20.
        });
        if instrument {
            metronome(app, ui, theme);
            ui.add_space(4.);
        }
        let measure = app.editor.transport.position;
        let time = &app.editor.project.time;
        let meter = time.meter_at(time.bar_at(measure).0);
        let index = meter.index;
        let title = format!("{}/{}", meter.numerator, meter.denominator);
        let tempo = format!("{:.2}", time.bpm_at(measure));
        let seconds = time.seconds_at(measure).max(0.);
        let clock = format!(
            "{:02}:{:02}:{:02}",
            (seconds / 60.) as u64,
            seconds as u64 % 60,
            (seconds.fract() * 100.) as u64
        );
        let display = theme.display(ui, &title, 48., toggle::Display::Meter);
        if display.on_hover_text(t("编辑当前拍号")).clicked() {
            super::time_edit::open(app, super::time_edit::Target::Meter(index));
        }
        ui.add_space(if instrument { 0. } else { 1. });
        if app.bpm_edit.is_some() {
            super::tempo_input::show(app, ui);
        } else if theme
            .display(ui, &tempo, super::tempo_input::WIDTH, toggle::Display::Tempo)
            .on_hover_text(t("编辑当前曲速"))
            .clicked()
        {
            super::tempo_input::open(app, measure, ui.ctx());
        }
        if instrument {
            ui.add_space(if narrow { 8. } else { 24. });
            return_on_pause(app, ui, theme);
            ui.add_space(4.);
            theme.display(ui, &clock, 92., toggle::Display::Time);
            if !narrow {
                ui.add_space(16.);
                if theme
                    .control(
                        ui,
                        Icon::Undo,
                        Command::Undo,
                        &app.preferences,
                        6,
                        false,
                        app.editor.can_undo(),
                    )
                    .clicked()
                {
                    app.editor.undo();
                }
                if theme
                    .control(
                        ui,
                        Icon::Redo,
                        Command::Redo,
                        &app.preferences,
                        7,
                        false,
                        app.editor.can_redo(),
                    )
                    .clicked()
                {
                    app.editor.redo();
                }
            }
        } else {
            ui.add_space(1.);
            metronome(app, ui, theme);
            ui.add_space(if narrow { 8. } else { 16. });
            theme.display(ui, &clock, 92., toggle::Display::Time);
            ui.add_space(1.);
            return_on_pause(app, ui, theme);
        }
    });
}

fn metronome(app: &mut App, ui: &mut Ui, theme: toggle::Style) {
    let enabled = app.synthesis.metronome_enabled();
    if theme.option(ui, Icon::Metronome, t("节拍器"), enabled, 21.).clicked() {
        app.synthesis.set_metronome(!enabled);
        app.preferences.metronome = !enabled;
    }
}

fn return_on_pause(app: &mut App, ui: &mut Ui, theme: toggle::Style) {
    let enabled = app.editor.transport.return_on_pause;
    if theme.option(ui, Icon::Return, t("暂停播放时返回起播位置"), enabled, 20.).clicked() {
        app.editor.transport.return_on_pause = !enabled;
        app.preferences.return_on_pause = !enabled;
    }
}

pub(super) fn step_bar(app: &mut App, right: bool) {
    let time = &app.editor.project.time;
    let current = app.editor.transport.position;
    let (index, start) = time.bar_at(current);
    let next = if right {
        index.saturating_add(1)
    } else if current == start {
        index.saturating_sub(1)
    } else {
        index
    };
    app.editor.transport.position = time.bar_position(next.max(0));
}

pub(super) fn selection(app: &App) -> Option<crate::editor::LoopRegion> {
    app.editor
        .active_ref()
        .and_then(|reference| {
            app.editor
                .notes()
                .iter()
                .filter(|n| app.editor.selected.contains(&n.id))
                .filter_map(|n| reference.note_range(n))
                .reduce(|(l, r), (s, e)| (l.min(s), r.max(e)))
        })
        .and_then(|(start, end)| crate::editor::LoopRegion::from_saved(start.max(0), end))
}

pub(super) fn loop_selection(app: &mut App) {
    if let Some(range) = selection(app) {
        app.stop_midi_recording(true);
        let transport = &mut app.editor.transport;
        if transport.playing {
            transport.toggle();
        }
        transport.loop_region = range;
        transport.looping = true;
        transport.position = range.start();
        transport.toggle();
    }
}
