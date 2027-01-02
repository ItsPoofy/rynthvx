use crate::{
    app::App,
    model::manual_pitch::{Bend, ManualPitch, Vibrato},
    ui::slider::Slider,
};
use eframe::egui::*;

pub(super) fn show(app: &mut App, ui: &mut Ui, vibrato: bool) -> bool {
    let notes: Vec<_> = app
        .editor
        .notes()
        .iter()
        .filter(|note| app.editor.selected.contains(&note.id))
        .collect();
    if notes.is_empty() || notes.iter().all(|note| !ManualPitch::enabled(&note.extra)) {
        return false;
    }
    if notes.iter().any(|note| !ManualPitch::enabled(&note.extra)) {
        ui.weak(crate::i18n::t(
            "Select notes with the same editing mode to adjust pitch.",
        ));
        return true;
    }
    let data = notes
        .iter()
        .map(|note| ManualPitch::read(&note.extra))
        .collect::<Result<Vec<_>, _>>();
    let data = match data {
        Ok(data) => data,
        Err(error) => {
            ui.weak(crate::i18n::message(&error));
            return true;
        }
    };
    if vibrato {
        for (id, label, min, max, default, unit) in [
            (0, "Length", 0., 100., 0., "%"),
            (1, "Fade In", 0., 100., 10., "%"),
            (2, "Fade Out", 0., 100., 10., "%"),
            (3, "Period", 5., 500., 175., "ms"),
            (4, "Depth", 5., 200., 25., "ct"),
            (5, "Phase", 0., 100., 0., "%"),
        ] {
            let value = |data: &ManualPitch| {
                let v = data.vibrato.unwrap_or(Vibrato {
                    length: 0.,
                    ..Default::default()
                });
                [v.length, v.fade_in, v.fade_out, v.period, v.depth, v.shift][id]
            };
            slider(
                app,
                ui,
                ("vibrato", id),
                label,
                &data,
                value,
                min,
                max,
                default,
                unit,
                |data, value| {
                    let v = data.vibrato.get_or_insert(Vibrato {
                        length: 0.,
                        ..Default::default()
                    });
                    match id {
                        0 => v.length = value,
                        1 => {
                            v.fade_in = value;
                            v.fade_out = v.fade_out.min(100. - value);
                        }
                        2 => {
                            v.fade_out = value;
                            v.fade_in = v.fade_in.min(100. - value);
                        }
                        3 => v.period = value,
                        4 => v.depth = value,
                        _ => v.shift = value,
                    }
                },
            );
        }
    } else {
        let bends: Vec<_> = data
            .iter()
            .map(|data| data.bend.clone().unwrap_or_default())
            .collect();
        let snap = bends[0].snap;
        let mut value = snap;
        let response = ui.add_enabled(
            !app.editor.is_editing(),
            Checkbox::new(&mut value, crate::i18n::t("Snap to previous note"))
                .indeterminate(bends.iter().any(|bend| bend.snap != snap)),
        );
        if response.changed() {
            if let Err(error) = app
                .editor
                .edit_openutau(|data| data.bend.get_or_insert_with(Bend::default).snap = value)
            {
                app.error = Some(error);
            }
        }
        let count = bends
            .iter()
            .map(|bend| bend.points.len())
            .min()
            .unwrap_or(0);
        for index in 0..count {
            ui.push_id(index, |ui| {
                ui.collapsing(format!("{} {}", crate::i18n::t("Point"), index + 1), |ui| {
                    slider(
                        app,
                        ui,
                        ("time", index),
                        "Time",
                        &data,
                        |data| data.bend.clone().unwrap_or_default().points[index].ms,
                        -1000.,
                        2000.,
                        if index == 0 { 0. } else { 40. },
                        "ms",
                        |data, value| {
                            let bend = data.bend.get_or_insert_with(Bend::default);
                            let lower = index
                                .checked_sub(1)
                                .map_or(-3600000., |i| bend.points[i].ms);
                            let upper = bend.points.get(index + 1).map_or(3600000., |p| p.ms);
                            bend.points[index].ms = value.clamp(lower, upper);
                        },
                    );
                    if bends
                        .iter()
                        .all(|bend| index + 1 < bend.points.len() && (index > 0 || !bend.snap))
                    {
                        slider(
                            app,
                            ui,
                            ("pitch", index),
                            "Pitch",
                            &data,
                            |data| data.bend.clone().unwrap_or_default().points[index].cents,
                            -1200.,
                            1200.,
                            0.,
                            "ct",
                            |data, value| {
                                data.bend.get_or_insert_with(Bend::default).points[index].cents =
                                    value;
                            },
                        );
                    }
                });
            });
        }
    }
    true
}

#[expect(
    clippy::too_many_arguments,
    reason = "Slider geometry and curve field are explicit"
)]
fn slider(
    app: &mut App,
    ui: &mut Ui,
    id: (&str, usize),
    label: &str,
    data: &[ManualPitch],
    read: impl Fn(&ManualPitch) -> f64,
    min: f64,
    max: f64,
    default: f64,
    unit: &str,
    update: impl Fn(&mut ManualPitch, f64),
) {
    let value = read(&data[0]);
    let mixed = data.iter().any(|data| read(data) != value);
    let format = |v: f64| {
        if mixed && v == value {
            crate::i18n::t("Multiple Values").to_owned()
        } else {
            format!("{v:.1}")
        }
    };
    let output = ui
        .add_enabled_ui(!app.editor.is_editing(), |ui| {
            Slider::new(
                ui.id()
                    .with(("openutau", id, app.editor.reference, &app.editor.selected)),
                crate::i18n::t(label),
                value,
                min.min(value),
                max.max(value),
                default,
            )
            .step(0.1)
            .suffix(unit)
            .numeric(true)
            .format(&format)
            .show(ui)
        })
        .inner;
    if let Some(change) = output.change {
        app.commit_lyric();
        if let Err(error) = app.editor.edit_openutau(|data| update(data, change.value)) {
            app.error = Some(error);
        }
    }
}
