use crate::synthesis::instruments::microphones::{Channel, Configuration, Group, Named, Room};
use serde_json::Value;
use std::sync::OnceLock;

pub(super) const NAMES: [&str; 4] = ["Cinema", "Classic", "Big Band Jazz", "Pops"];

pub(super) fn supports(names: &[String]) -> bool {
    const ROOM: [&str; 7] = ["Decca-L", "Decca-C", "Decca-R", "Wide-L", "Wide-R", "Ambi-L", "Ambi-R"];
    let close = |s: &str| {
        matches!(
            s,
            "Close"
                | "Close-1"
                | "Close-1-Back"
                | "Close-1-Front"
                | "Close-2"
                | "Close-2-Back"
                | "Close-2-Front"
        )
    };
    ROOM.iter().all(|channel| names.iter().any(|name| name.as_str() == *channel))
        && names.iter().any(|s| close(s))
        && names.iter().all(|n| close(n) || ROOM.contains(&n.as_str()))
}

pub(super) fn values() -> &'static [Value; 4] {
    static VALUES: OnceLock<[Value; 4]> = OnceLock::new();
    VALUES.get_or_init(|| {
        std::array::from_fn(|index| {
            let lowered = 10_f32.powf(-6. / 20.);
            let quiet = 10_f32.powf(-12. / 20.);
            let close: &[(&str, f32)] = match index {
                0 => {
                    &[("", 1.), ("1", 1.), ("1-Back", 1.), ("1-Front", 0.), ("2-Back", 0.), ("2-Front", 0.)]
                }
                1 => &[
                    ("", lowered),
                    ("1", lowered),
                    ("1-Back", 0.),
                    ("1-Front", lowered),
                    ("2-Back", 0.),
                    ("2-Front", 0.),
                ],
                _ => {
                    &[("", 1.), ("1-Back", 0.), ("1-Front", 0.), ("2", 1.), ("2-Back", 1.), ("2-Front", 0.)]
                }
            };
            let channel =
                |side: &str, gain: f32, pan: f32| Named { key: side.into(), value: Channel { gain, pan } };
            let instrument_mics =
                Group { mics: close.iter().map(|&(s, g)| channel(s, g, 0.)).collect(), ..Group::default() };
            let mic_arrays = ["Ambi", "Decca", "Wide"]
                .into_iter()
                .map(|name| {
                    let gain = match (index, name) {
                        (0 | 2, "Ambi") => quiet,
                        (0, "Wide") => lowered,
                        _ => 1.,
                    };
                    let mute = match index {
                        0 => false,
                        1 => name != "Decca",
                        2 => name != "Ambi",
                        _ => true,
                    };
                    let mics = if name == "Decca" {
                        vec![channel("C", gain, 0.), channel("L", gain, -1.), channel("R", gain, 1.)]
                    } else {
                        vec![channel("L", gain, -1.), channel("R", gain, 1.)]
                    };
                    Named { key: name.into(), value: Group { mics, mute, ..Group::default() } }
                })
                .collect();
            serde_json::to_value(Configuration {
                instrument_mics,
                room: Room { name: String::new(), mic_arrays },
            })
            .expect("finite microphone presets")
        })
    })
}

pub(super) fn apply_factory(preset: &Value, previous: &Value) -> Value {
    let mut value = preset.clone();
    let channels = value["instrumentMics"]["mics"].as_array_mut().expect("factory microphone channels");
    if let Some(existing) = previous.pointer("/instrumentMics/mics").and_then(Value::as_array) {
        for mic in existing {
            if let Some(key) = mic["key"].as_str()
                && !channels.iter().any(|v| v["key"].as_str() == Some(key))
            {
                channels.push(mic.clone());
            }
        }
    }
    channels.sort_by(|a, b| a["key"].as_str().cmp(&b["key"].as_str()));
    value
}

pub(crate) fn retain_extra(updated: &mut Value, saved: &Value) {
    match (updated, saved) {
        (Value::Object(new), Value::Object(old)) => {
            for (key, stored) in old {
                if let Some(known) = new.get_mut(key) {
                    retain_extra(known, stored);
                } else {
                    new.insert(key.clone(), stored.clone());
                }
            }
        }
        (Value::Array(new), Value::Array(old)) => {
            let by_key: std::collections::HashMap<_, _> =
                old.iter().filter_map(|row| Some((row.get("key")?.as_str()?, row))).collect();
            for row in new {
                if let Some(original) =
                    row.get("key").and_then(Value::as_str).and_then(|key| by_key.get(key))
                {
                    retain_extra(row, original);
                }
            }
        }
        _ => {}
    }
}
