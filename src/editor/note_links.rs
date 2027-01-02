use crate::model::{EntityId, Note};
use std::collections::{BTreeMap, BTreeSet};

fn target(note: &Note) -> Option<&str> {
    note.extra.get("connectsTo")?.as_str()
}

pub(super) fn disconnect(note: &mut Note) {
    if note.extra.remove("connectsTo").is_none() {
        return;
    }
    if let Some(marks) = note
        .attributes
        .get_mut("articulations")
        .and_then(|v| v.as_array_mut())
    {
        marks.retain(|v| v.as_str() != Some("Slur"));
        if marks.is_empty() {
            note.attributes.remove("articulations");
        }
    }
}

fn replace_target(note: &mut Note, links: &BTreeMap<String, String>, keep_external: bool) {
    let Some(old) = target(note) else {
        return;
    };
    if let Some(new) = links.get(old) {
        note.extra.insert("connectsTo".into(), new.as_str().into());
    } else if !keep_external {
        disconnect(note);
    }
}

pub(crate) fn renew(notes: &mut [Note]) {
    if !notes.iter().any(|n| target(n).is_some()) {
        notes.iter_mut().for_each(Note::renew_identity);
        return;
    }
    let mut links = BTreeMap::new();
    for note in &mut *notes {
        let old = std::mem::take(&mut note.uuid);
        note.renew_identity();
        links.insert(old, note.uuid.clone());
    }
    for note in notes {
        replace_target(note, &links, false);
    }
}

pub(crate) fn delete(notes: &mut Vec<Note>, removed: &BTreeSet<EntityId>) {
    if removed.is_empty() {
        return;
    }
    if notes.iter().any(|n| target(n).is_some()) {
        let gone: BTreeSet<_> = notes
            .iter()
            .filter(|n| removed.contains(&n.id))
            .map(|n| n.uuid.clone())
            .collect();
        for note in &mut *notes {
            if target(note).is_some_and(|uuid| gone.contains(uuid)) {
                disconnect(note);
            }
        }
    }
    notes.retain(|n| !removed.contains(&n.id));
}

pub(crate) fn finish_drag(notes: &mut [Note], before: &[Note]) {
    if !notes.iter().any(|note| target(note).is_some()) {
        return;
    }
    let original: BTreeMap<_, _> = before.iter().map(|note| (note.id, note)).collect();
    let mut ends = notes
        .iter()
        .enumerate()
        .filter_map(|(index, note)| {
            let original = original.get(&note.id)?;
            let target = target(note)?;
            let release = note.onset.checked_add(note.duration)?;
            (note.id == original.id
                && original.onset.checked_add(original.duration) != Some(release))
            .then(|| (index, target.to_owned(), release))
        })
        .collect::<Vec<_>>();
    if ends.is_empty() {
        return;
    }
    let starts = notes
        .iter()
        .map(|n| (n.uuid.as_str(), n.onset))
        .collect::<BTreeMap<_, _>>();
    ends.retain(|(_, target, release)| starts.get(target.as_str()) != Some(release));
    for (index, _, _) in ends {
        disconnect(&mut notes[index]);
    }
}
