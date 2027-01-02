use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::{BTreeMap, HashMap, HashSet}, sync::Arc};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    #[serde(skip, default = "new_id")]
    pub id: EntityId,
    #[serde(default = "fresh_note_uuid", deserialize_with = "read_note_uuid")]
    pub uuid: String,
    pub onset: i64,
    pub duration: i64,
    pub pitch: i32,
    pub lyrics: String,
    #[serde(default)]
    pub phonemes: String,
    #[serde(default = "singing")]
    pub musical_type: String,
    #[serde(default)]
    pub attributes: Extra,
    #[serde(flatten)]
    pub extra: Extra,
}
impl Note {
    pub fn phoneme_edited(&self, index: usize) -> bool {
        let attributes = self.attributes.get("phonemes")
            .and_then(Value::as_array)
            .and_then(|rows| rows.get(index))
            .and_then(Value::as_object);
        let strength = attributes.and_then(|attributes| attributes.get("strength"))
            .and_then(Value::as_f64)
            .or_else(|| self.attributes.get("strength").and_then(Value::as_array)
                .and_then(|rows| rows.get(index)).and_then(Value::as_f64)
                .map(|strength| strength - 1.0));
        attributes.is_some_and(|attributes| ["leftOffset", "activity", "position"].iter()
            .any(|key| attributes.get(*key).and_then(Value::as_f64).is_some()))
            || strength.is_some_and(|strength| strength != 0.0)
    }

    pub fn has_legacy_phonemes(&self) -> bool {
        !self.phonemes.is_empty() && self.extra.get("rynthvLegacyPhonemes")
            .and_then(Value::as_str) == Some(self.phonemes.as_str())
    }

    pub fn new(onset: i64, duration: i64, pitch: i32) -> Self {
        Self {
            id: new_id(),
            uuid: fresh_note_uuid(),
            onset,
            duration,
            pitch,
            lyrics: "la".into(),
            phonemes: String::new(),
            musical_type: "singing".into(),
            attributes: BTreeMap::from([
                ("evenSyllableDuration".into(), json!(true)),
                ("muted".into(), json!(false)),
            ]),
            extra: BTreeMap::from([
                ("accent".into(), json!("")),
                ("detune".into(), json!(0)),
                ("takes".into(), TakeSet::default().to_value()),
            ]),
        }
    }
    pub fn renew_identity(&mut self) {
        self.id = new_id();
        self.uuid = fresh_note_uuid();
    }
    pub fn muted(&self) -> bool {
        self.attributes
            .get("muted")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }
}

fn fresh_note_uuid() -> String {
    format!("{:016x}", uuid::Uuid::new_v4().as_u64_pair().0)
}

fn read_note_uuid<'de,D:serde::Deserializer<'de>>(deserializer:D)->Result<String,D::Error> {
    let value=String::deserialize(deserializer)?;

    Ok(if value.is_empty(){fresh_note_uuid()}else{value})
}

fn fresh_uuid() -> String { uuid::Uuid::new_v4().to_string() }
fn singing() -> String { "singing".into() }
fn unbounded() -> i64 { -1 }
fn empty_database() -> Value { json!({}) }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub name: String,
    pub uuid: String,
    pub notes: Vec<Note>,
    pub parameters: BTreeMap<String, Automation>,
    #[serde(default)]
    pub vocal_modes: BTreeMap<String, Automation>,
    #[serde(default)]
    pub pitch_controls: Vec<PitchControl>,
    #[serde(flatten)]
    pub extra: Extra,
}
impl Group {
    pub fn automation(&self, parameter: &Parameter) -> Option<&Automation> {
        match parameter {
            Parameter::VocalMode(_) => self.vocal_modes.get(parameter.label()),
            _ => self.parameters.get(parameter.key()),
        }
    }
    pub fn automation_mut(&mut self, parameter: &Parameter) -> &mut Automation {
        match parameter {
            Parameter::VocalMode(_) => self.vocal_modes.entry(parameter.label().into()).or_default(),
            _ => self.parameters.entry(parameter.key().into()).or_default(),
        }
    }
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            uuid: uuid::Uuid::new_v4().to_string(),
            notes: Vec::new(),
            parameters: Parameter::ALL
                .into_iter()
                .map(|p| (p.key().into(), Automation::default()))
                .collect(),
            vocal_modes: BTreeMap::new(),
            pitch_controls: Vec::new(),
            extra: BTreeMap::from([
                ("musicalScale".into(), json!({"type": "Major", "root": "C"})),
            ]),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupRef {
    #[serde(skip, default = "new_id")]
    pub id: EntityId,
    #[serde(default = "fresh_uuid")]
    pub uuid: String,
    #[serde(rename = "groupID")]
    pub group_id: String,
    #[serde(default)]
    pub blick_absolute_begin: i64,
    #[serde(default = "unbounded")]
    pub blick_absolute_end: i64,
    #[serde(default)]
    pub blick_offset: i64,
    #[serde(default)]
    pub pitch_offset: i32,
    #[serde(default)]
    pub mute: bool,
    #[serde(default = "empty_database")]
    pub database: Value,
    #[serde(default, rename = "rynthvAlternateDatabase", skip_serializing_if = "Option::is_none")]
    pub(crate) alternate_database: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "shared_pitch")]
    pub system_pitch_delta: Option<Arc<Automation>>,
    #[serde(flatten)]
    pub extra: Extra,
}
impl GroupRef {
    pub fn renew_identity(&mut self) {
        self.id = new_id();
        self.uuid = uuid::Uuid::new_v4().to_string();
    }
    pub fn visible_end(&self) -> i64 {
        if self.blick_absolute_end < 0 {
            i64::MAX
        } else {
            self.blick_absolute_end
        }
    }
    pub fn contains(&self, global: i64) -> bool {
        global >= self.blick_absolute_begin && global < self.visible_end()
    }
    pub fn note_range(&self, note: &Note) -> Option<(i64, i64)> {
        let start = note.onset.checked_add(self.blick_offset)?;
        let end = start.checked_add(note.duration)?;
        (start.max(self.blick_absolute_begin) < end.min(self.visible_end())).then_some((start, end))
    }
    pub fn new(group: &Group, end: i64) -> Self {
        Self {
            id: new_id(),
            uuid: uuid::Uuid::new_v4().to_string(),
            group_id: group.uuid.clone(),
            blick_absolute_begin: 0,
            blick_absolute_end: end,
            blick_offset: 0,
            pitch_offset: 0,
            mute: false,
            system_pitch_delta: None,
            database: json!({"name":"","language":"","phoneset":"","languageOverride":"","phonesetOverride":"","backendType":"","version":"-2"}),
            alternate_database: None,
            extra: BTreeMap::from([
                ("isInstrumental".into(), json!(false)),
                ("dictionary".into(), json!("")),
                (
                    "voice".into(),
                    json!({"vocalModeInherited":true,"vocalModePreset":"","vocalModeParams":{}}),
                ),
                ("voicePresetName".into(), json!("")),
                ("takes".into(), TakeSet::default().to_value()),
            ]),
        }
    }
}
mod shared_pitch {
    use super::*;

    pub fn serialize<S: serde::Serializer>(
        curve: &Option<Arc<Automation>>, serializer: S,
    ) -> Result<S::Ok, S::Error> {
        curve.as_deref().serialize(serializer)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Arc<Automation>>, D::Error> {
        Option::<Automation>::deserialize(deserializer).map(|curve| curve.map(Arc::new))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RocoflexTrack {
    pub enabled: bool,
    #[serde(with = "super::shared_json")]
    pub preset: std::sync::Arc<serde_json::Value>,
    #[serde(default)]
    pub pregain_db: f32,
    #[serde(default)]
    pub pitch_semitones: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    #[serde(default, rename = "rvxTuning", skip_serializing_if = "Option::is_none")]
    pub tuning: Option<super::tuning::Tuning>,
    #[serde(
        default,
        rename = "rvxBypass",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub bypass_tuning: bool,
    #[serde(default, rename="rynthvInstrument", skip_serializing_if="Option::is_none")]
    pub instrument: Option<super::InstrumentTrack>,
    #[serde(skip, default = "new_id")]
    pub id: EntityId,
    pub name: String,
    pub disp_color: TrackColor,
    pub disp_order: i32,
    pub main_group: Group,
    pub main_ref: GroupRef,
    pub groups: Vec<GroupRef>,
    pub mixer: Extra,
    #[serde(default, rename = "rynthvRocoflex", skip_serializing_if = "Option::is_none")]
    pub rocoflex: Option<RocoflexTrack>,
    // Persisted editor/source information is separate from synthesis extensions.
    #[serde(default, rename = "rynthvAlternateTrackSource", skip_serializing_if = "Option::is_none")]
    pub(crate) alternate_track_source: Option<super::track_type::TrackSource>,
    #[serde(default, rename = "yamahaXfLyricSource", skip_serializing_if = "Option::is_none")]
    pub lyric_source: Option<Value>,

    #[serde(skip)]
    pub instrumental: Option<InstrumentalTrack>,
    #[serde(flatten)]
    pub extra: Extra,
}
impl Track {
    /// A copy without the main group's notes and curves, for views that read group content
    /// from the project and only need the track's own settings.
    pub fn header_copy(&self) -> Self {
        Self {
            instrument: self.instrument.clone(),
            id: self.id,
            name: self.name.clone(),
            disp_color: self.disp_color,
            disp_order: self.disp_order,
            main_group: Group {
                name: self.main_group.name.clone(),
                uuid: self.main_group.uuid.clone(),
                notes: Vec::new(),
                parameters: BTreeMap::new(),
                vocal_modes: BTreeMap::new(),
                pitch_controls: Vec::new(),
                extra: Extra::new(),
            },
            main_ref: self.main_ref.clone(),
            groups: self.groups.clone(),
            mixer: self.mixer.clone(),
            rocoflex: self.rocoflex.clone(),
            tuning: self.tuning.clone(),
            bypass_tuning: self.bypass_tuning,
            alternate_track_source: self.alternate_track_source.clone(),
            lyric_source: self.lyric_source.clone(),
            instrumental: self.instrumental.clone(),
            extra: self.extra.clone(),
        }
    }
    pub fn group_display_name<'a>(&'a self, group: &'a Group) -> std::borrow::Cow<'a, str> {
        if group.uuid == self.main_group.uuid && group.name == "main" {
            format!("{} 1", self.name).into()
        } else {
            group.name.as_str().into()
        }
    }

    pub fn new(index: usize) -> Self {
        let main_group = Group::new("main");
        Self {
            id: new_id(),
            name: format!("{} {}", crate::i18n::t("Unnamed Track"), index + 1),
            disp_color: TrackColor::default(),
            disp_order: index as i32,
            main_ref: GroupRef::new(&main_group, -1),
            main_group,
            groups: Vec::new(),
            mixer: BTreeMap::from([
                ("gainDecibel".into(), json!(0.0)),
                ("pan".into(), json!(0.0)),
                ("mute".into(), json!(false)),
                ("solo".into(), json!(false)),
                ("display".into(), json!(true)),
            ]),
            extra: BTreeMap::from([("renderEnabled".into(), json!(false))]),
            instrumental: None,
            instrument: None,
            rocoflex: None,
            tuning: None,
            bypass_tuning: false,
            alternate_track_source: None,
            lyric_source: None,
        }
    }
    pub fn references(&self) -> impl Iterator<Item = &GroupRef> {
        std::iter::once(&self.main_ref).chain(&self.groups)
    }
    pub fn is_instrumental(&self) -> bool {
        self.instrumental.is_some()
    }
    pub fn output_bus(&self) -> usize {
        self.extra
            .get("pluginOutputBus")
            .and_then(serde_json::Value::as_u64)
            .map_or(0, |b| (b as usize).min(15))
    }

    pub fn set_output_bus(&mut self, bus: usize) {
        let clamped = bus.min(15);
        if clamped == 0 {
            self.extra.remove("pluginOutputBus");
        } else {
            self.extra
                .insert("pluginOutputBus".into(), serde_json::json!(clamped));
        }
    }

    pub fn is_instrument(&self) -> bool { self.instrument.is_some() }
    pub fn audio_clip(&self) -> Option<&AudioClip> {
        self.instrumental.as_ref()?.clip.as_ref()
    }

    pub fn audio_window(&self) -> Option<(f64, f64)> { Some(self.audio_clip()?.window()) }
    pub fn visible_references(&self) -> impl Iterator<Item = &GroupRef> {
        std::iter::once(&self.main_ref)
            .filter(|_| !self.main_group.notes.is_empty())
            .chain(&self.groups)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    #[serde(default, rename = "rvxTuning", skip_serializing_if = "Option::is_none")]
    pub tuning: Option<super::tuning::Tuning>,
    pub version: i32,
    #[serde(default = "fresh_uuid")]
    pub uuid: String,
    pub time: TimeAxis,
    #[serde(default)]
    pub library: Vec<Group>,
    pub tracks: Vec<Track>,
    #[serde(skip)]
    pub(crate) source_track_order: Vec<EntityId>,
    pub render_config: Extra,
    #[serde(
        default,
        rename = "rynthvDictionaries",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub dictionaries: BTreeMap<String, PronunciationDictionary>,
    #[serde(flatten)]
    pub extra: Extra,
}
impl Default for Project {
    fn default() -> Self {
        Self {
            version: RVP_VERSION,
            uuid: uuid::Uuid::new_v4().to_string(),
            time: TimeAxis::default(),
            tuning: None,
            library: Vec::new(),
            tracks: vec![Track::new(0)],
            source_track_order: Vec::new(),
            render_config: BTreeMap::from([
                ("destination".into(), json!("./")),
                ("audioFormat".into(), json!("wav")),
                ("filename".into(), json!(crate::i18n::t("untitled"))),
                ("numChannels".into(), json!(1)),
                ("aspirationFormat".into(), json!("noAspiration")),
                ("bitDepth".into(), json!(16)),
                ("sampleRate".into(), json!(44100)),
                ("exportMixDown".into(), json!(true)),
                ("exportPitch".into(), json!(false)),
            ]),
            extra: Extra::new(),
            dictionaries: BTreeMap::new(),
        }
    }
}
impl Project {
    pub(crate) fn arrange_loaded_tracks(&mut self) {
        if self.tracks.is_sorted_by_key(|t| t.disp_order) {
            return;
        }
        self.source_track_order = self.tracks.iter().map(|t| t.id).collect();
        self.tracks.sort_by_key(|t| t.disp_order);
    }

    pub(crate) fn order_track_rows<T>(&self, rows: &mut [T], id: impl Fn(&T) -> EntityId) {
        if !self.source_track_order.is_empty() {
            let ranks: HashMap<_, _> = self.source_track_order.iter().copied()
                .enumerate().map(|(i, id)| (id, i)).collect();
            rows.sort_by_cached_key(|row| ranks.get(&id(row)).copied().unwrap_or(usize::MAX));
        }
    }

    pub fn preserve_track_order(&mut self, before: &Project) {
        if self.source_track_order != before.source_track_order {
            return;
        }
        if self.tracks.len() >= before.tracks.len()
            && self.tracks.iter().zip(&before.tracks).all(|(a, b)| a.id == b.id)
        {
            if !self.source_track_order.is_empty() {
                self.source_track_order.extend(self.tracks[before.tracks.len()..].iter().map(|t| t.id));
            }
            return;
        }
        let mut remaining: HashSet<_> = self.tracks.iter().map(|t| t.id).collect();
        let mut order = Vec::with_capacity(self.tracks.len());
        for id in before.source_track_order.iter().copied().chain(before.tracks.iter().map(|t| t.id)) {
            if remaining.remove(&id) { order.push(id); }
        }
        order.extend(self.tracks.iter().map(|t| t.id).filter(|id| remaining.contains(id)));
        if order.iter().copied().eq(self.tracks.iter().map(|t| t.id)) {
            self.source_track_order.clear();
        } else {
            self.source_track_order = order;
        }
    }

    pub fn append_imported_tracks(&mut self, incoming: &mut Project) {
        let remember = !self.source_track_order.is_empty() || !incoming.source_track_order.is_empty();
        let mut ids = Vec::new();
        for track in &mut incoming.tracks {
            let old = std::mem::replace(&mut track.id, new_id());
            if remember { ids.push((old, track.id)); }
        }
        if remember {
            incoming.order_track_rows(&mut ids, |&(id, _)| id);
            if self.source_track_order.is_empty() {
                self.source_track_order.extend(self.tracks.iter().map(|t| t.id));
            }
            self.source_track_order.extend(ids.into_iter().map(|(_, id)| id));
        }
        self.tracks.append(&mut incoming.tracks);
        incoming.source_track_order.clear();
    }

    pub fn group(&self, id: &str) -> Option<&Group> {
        self.library
            .iter()
            .chain(self.tracks.iter().map(|t| &t.main_group))
            .find(|g| g.uuid == id)
    }
    pub fn group_mut(&mut self, id: &str) -> Option<&mut Group> {
        self.library
            .iter_mut()
            .chain(self.tracks.iter_mut().map(|t| &mut t.main_group))
            .find(|g| g.uuid == id)
    }
    pub fn end(&self) -> i64 {
        let groups: std::collections::HashMap<_, _> = self.library.iter()
            .chain(self.tracks.iter().map(|t| &t.main_group)).rev()
            .map(|group| (group.uuid.as_str(), group)).collect();
        self.tracks.iter().flat_map(Track::visible_references)
            .map(|r| {
                let end = groups.get(r.group_id.as_str()).into_iter().flat_map(|g| &g.notes)
                    .filter_map(|note| r.note_range(note).map(|(_, end)| end)).max().unwrap_or(0);
                end.max(r.blick_absolute_end)
            })
            .chain(self.tracks.iter().filter_map(|t| {
                t.audio_window().map(|(_,end)|self.time.position_at(end))
            }))
            .max()
            .unwrap_or(0)
    }
}
