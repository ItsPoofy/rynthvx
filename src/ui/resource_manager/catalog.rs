use super::{Panel, Scope, VoiceRevision, instruments, Sort, voice_library};
use crate::{
    app::App,
    i18n::t,
    synthesis::{
        instruments::{Entry, UnavailableRevision},
        voice::VoiceCatalogEntry,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet, btree_map},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub(super) enum Kind {
    Voice,
    Instrument,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub(super) struct Key(pub Kind, pub crate::synthesis::voice::VoiceProductKey);

#[derive(Clone, Copy)]
pub(super) enum Item<'a> {
    Voice(&'a VoiceCatalogEntry),
    Instrument(&'a Entry, bool),
    Unavailable(&'a UnavailableRevision),
}

impl<'a> Item<'a> {
    pub fn key(self) -> Key {
        use crate::synthesis::voice::VoiceProductKey;
        match self {
            Self::Voice(entry) => Key(Kind::Voice, entry.product_key()),
            Self::Instrument(entry, _) => Key(
                Kind::Instrument,
                VoiceProductKey::Bank(entry.selection.database_id.clone()),
            ),
            Self::Unavailable(entry) => Key(
                Kind::Instrument,
                VoiceProductKey::Bank(entry.selection.database_id.clone()),
            ),
        }
    }
    pub fn id(self) -> (Kind, &'a str) {
        match self {
            Self::Voice(e) => (Kind::Voice, &e.database_id),
            Self::Instrument(e, _) => (Kind::Instrument, &e.selection.database_id),
            Self::Unavailable(e) => (Kind::Instrument, &e.selection.database_id),
        }
    }

    pub fn revision(self) -> VoiceRevision {
        match self {
            Self::Voice(e) => e.revision,
            Self::Instrument(e, _) => e.selection.revision,
            Self::Unavailable(e) => e.selection.revision,
        }
    }

    pub fn name(self) -> &'a str {
        match self {
            Self::Voice(e) => {
                let name = e.localized_display_name();
                if name.trim().is_empty() || name == e.database_id {
                    t("Unidentified voice")
                } else {
                    name
                }
            }
            Self::Instrument(e, _) => e.localized_name(),
            Self::Unavailable(e) => e
                .display_name
                .as_deref()
                .filter(|name| !name.trim().is_empty() && *name != e.selection.database_id.as_str())
                .map(t)
                .unwrap_or_else(|| t("Unidentified instrument")),
        }
    }

    pub fn vendor(self) -> &'a str {
        match self {
            Self::Voice(e) => e.localized_vendor(),
            Self::Instrument(e, _) => e.localized_vendor(),
            Self::Unavailable(_) => "",
        }
    }

    pub fn family(self) -> &'static str {
        match self {
            Self::Voice(e) => voice_library::family_name(e),
            _ => t("Instrument"),
        }
    }

    pub fn invalid(self) -> bool {
        match self {
            Self::Voice(e) => e.incompatible_model().is_some(),
            Self::Instrument(_, _) => false,
            Self::Unavailable(e) => e.incompatible_model().is_some(),
        }
    }

    pub fn complete(self) -> bool {
        match self {
            Self::Voice(e) => e.availability.is_loadable(),
            Self::Instrument(_, available) => available,
            Self::Unavailable(_) => false,
        }
    }

    pub fn matches(self, needle: &str) -> bool {
        let found = |s: &str| s.to_lowercase().contains(needle);
        needle.is_empty()
            || found(self.name())
            || found(self.id().1)
            || found(self.vendor())
            || found(self.family())
            || found(&self.revision().to_string())
            || match self {
                Self::Voice(e) => {
                    found(&e.display_name)
                        || found(&e.vendor)
                        || e.genres.iter().any(|s| found(s))
                        || e.languages
                            .iter()
                            .any(|s| found(s) || found(voice_library::language_name(s)))
                }
                Self::Instrument(e, _) => {
                    found(&e.name)
                        || found(&e.vendor)
                        || e.room.as_deref().is_some_and(found)
                        || e.category
                            .as_deref()
                            .is_some_and(|c| found(c) || found(t(c)))
                }
                Self::Unavailable(_) => false,
            }
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum Source {
    Voice(usize),
    Instrument(usize, bool),
    Unavailable(usize),
}

impl Source {
    pub fn get(self, app: &App) -> Option<Item<'_>> {
        let instruments = &app.synthesis.instruments.catalog;
        match self {
            Self::Voice(i) => app
                .synthesis
                .library
                .catalog()?
                .entries
                .get(i)
                .map(Item::Voice),
            Self::Instrument(i, available) => instruments.entries.get(i)
                .map(|entry| Item::Instrument(entry, available)),
            Self::Unavailable(i) => instruments.unavailable.get(i).map(Item::Unavailable),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Generation {
    voices: u64,
    voices_ready: bool,
    instruments: u64,
    locale: crate::i18n::Language,
}

impl Generation {
    pub fn current(app: &App) -> Self {
        let library = &app.synthesis.library;
        Self {
            voices: library.catalog_revision,
            voices_ready: library.catalog().is_some(),
            instruments: app.synthesis.instruments.catalog_revision,
            locale: crate::i18n::language(),
        }
    }
}

#[derive(Default)]
pub(super) struct Index {
    pub generation: Option<Generation>,
    sources: Vec<Source>,
    invalid: Vec<Source>,
    other_failures: BTreeMap<Source, Vec<Source>>,
}

impl Index {
    pub fn build(app: &App, generation: Generation) -> Self {
        let instruments = &app.synthesis.instruments.catalog;
        let mut sources = Vec::new();
        if let Some(voices) = app.synthesis.library.catalog() {
            sources.extend((0..voices.entries.len()).map(Source::Voice));
        }
        let settings = &app.synthesis.library.settings.instruments;
        sources.extend(instruments.entries.iter().enumerate().map(|(index, entry)| {
            Source::Instrument(index, settings.can_render(entry))
        }));
        if !instruments.unavailable.is_empty() {
            let present: HashSet<_> = instruments
                .entries
                .iter()
                .map(|entry| &entry.selection)
                .collect();
            sources.extend(
                instruments
                    .unavailable
                    .iter()
                    .enumerate()
                    .filter(|(_, failure)| !present.contains(&failure.selection))
                    .map(|(index, _)| Source::Unavailable(index)),
            );
        }
        let mut distinct = BTreeMap::new();
        let mut invalid = Vec::new();
        let mut other_failures: BTreeMap<_, Vec<_>> = BTreeMap::new();
        sources.retain(|&source| {
            let Some(item) = source.get(app).filter(|item| item.invalid()) else {
                return true;
            };
            match distinct.entry((item.id(), item.revision())) {
                btree_map::Entry::Vacant(slot) => {
                    slot.insert(source);
                    invalid.push(source);
                    true
                }
                btree_map::Entry::Occupied(slot) => {
                    other_failures.entry(*slot.get()).or_default().push(source);
                    false
                }
            }
        });
        Self {
            generation: Some(generation),
            sources,
            invalid,
            other_failures,
        }
    }

    pub fn invalid_count(&self) -> usize {
        self.invalid.len()
    }

    pub fn other_failures(&self, source: Source) -> &[Source] {
        self.other_failures
            .get(&source)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn items<'a>(
        &'a self,
        app: &'a App,
        scope: Scope,
    ) -> impl Iterator<Item = (Source, Item<'a>)> + 'a {
        let sources = if scope == Scope::Invalid {
            &self.invalid
        } else {
            &self.sources
        };
        sources
            .iter()
            .copied()
            .filter_map(move |source| match (scope, source) {
                (Scope::Voices, Source::Instrument(..) | Source::Unavailable(_))
                | (Scope::Instruments, Source::Voice(_)) => None,
                _ => source.get(app).map(|item| (source, item)),
            })
    }
}

pub(super) struct Product {
    pub key: Key,
    pub versions: Vec<(VoiceRevision, bool)>,
    pub source: Source,
    pub selected: VoiceRevision,
    pub current: bool,
    name: String,
    availability: (bool, bool),
}

pub(super) struct View {
    owner: (u64, u64, u64, Option<u64>),
    scope: Scope,
    query: String,
    sort: Sort,
    filters: super::toolbar::Filters,
    versions: BTreeMap<Key, VoiceRevision>,
    rows: Arc<[Product]>,
}

pub(super) fn products(app: &App, panel: &mut Panel) -> Arc<[Product]> {
    let editor = &app.editor;
    let owner = (
        editor.instance,
        editor.revision,
        editor.track,
        editor.reference,
    );
    if let Some(view) = &panel.view
        && view.owner == owner
        && view.scope == panel.scope
        && view.query == panel.query
        && view.sort == panel.sort
        && view.filters == panel.filters
        && view.versions == panel.versions
    {
        return Arc::clone(&view.rows);
    }
    let query = panel.query.trim().to_lowercase();
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for (source, item) in panel.index.items(app, panel.scope) {
        if item.matches(&query) && panel.filters.includes(item) {
            groups.entry(item.key()).or_default().push((source, item));
        }
    }
    let voice = app.voice_selection();
    let inst = instruments::current(app);
    let mut rows = Vec::with_capacity(groups.len());
    let is_current = |item: Item<'_>| match item {
        Item::Voice(entry) => voice.as_ref() == Some(&entry.selection()),
        Item::Instrument(entry, _) => {
            inst.is_some_and(|selected| selected.selection == entry.selection)
        }
        Item::Unavailable(_) => false,
    };
    for (key, mut entries) in groups {
        let availability = |item: Item<'_>| (item.complete(), !item.invalid());
        entries.sort_by_key(|(_, item)| std::cmp::Reverse((availability(*item), item.revision())));
        let Some(&(source, item)) = entries.iter().max_by_key(|(_, item)| {
            (
                panel.versions.get(&key) == Some(&item.revision()),
                availability(*item),
                is_current(*item),
                item.revision(),
            )
        }) else {
            continue;
        };
        let mut seen = BTreeSet::new();
        let versions = entries
            .iter()
            .filter(|(_, v)| seen.insert(v.revision()))
            .map(|(_, v)| (v.revision(), v.complete()))
            .collect();
        rows.push(Product {
            key,
            versions,
            source,
            selected: item.revision(),
            current: is_current(item),
            name: item.name().to_lowercase(),
            availability: availability(entries[0].1),
        });
    }
    rows.sort_by(|a, b| {
        let names = || a.name.cmp(&b.name).then_with(|| a.key.cmp(&b.key));
        match panel.sort {
            Sort::Default => b
                .availability
                .cmp(&a.availability)
                .then(a.key.0.cmp(&b.key.0))
                .then_with(names),
            Sort::Name => names(),
            Sort::NameReverse => names().reverse(),
            Sort::Version => b.selected.cmp(&a.selected).then_with(names),
        }
    });
    let rows: Arc<[Product]> = rows.into();
    panel.view = Some(View {
        owner,
        scope: panel.scope,
        query: panel.query.clone(),
        sort: panel.sort,
        filters: panel.filters.clone(),
        versions: panel.versions.clone(),
        rows: Arc::clone(&rows),
    });
    rows
}
