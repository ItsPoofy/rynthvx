use crate::model::{EntityId, Note, QUARTER};
use std::collections::BTreeMap;

pub const MIN_OVERLAPLESS_DURATION: i64 = QUARTER / 16;

#[derive(Clone, Copy)]
pub struct Neighbor {
    id: EntityId,
    pitch: i32,
    first: i64,
    last: i64,
}

impl From<&Note> for Neighbor {
    fn from(note: &Note) -> Self {
        Self {
            id: note.id,
            pitch: note.pitch,
            first: note.onset,
            last: note.onset.saturating_add(note.duration),
        }
    }
}

impl Neighbor {
    fn minimum(self) -> i64 {
        self.last
            .saturating_sub(self.first)
            .clamp(0, MIN_OVERLAPLESS_DURATION)
    }

    fn meets(self, pitch: i32, independent_keys: bool) -> bool {
        !independent_keys || self.pitch == pitch
    }
}

fn leave_room(
    notes: &mut [Note],
    neighbors: &[Neighbor],
    edited: &[Neighbor],
    towards_end: bool,
    independent_keys: bool,
) {
    let originals: BTreeMap<_, _> = neighbors.iter().map(|note| (note.id, *note)).collect();
    let mut order = edited.to_vec();
    order.sort_unstable_by_key(|note| (note.first, note.last));
    let mut end=i64::MIN;
    let ends=order.iter().map(|n| { end=end.max(n.last); end }).collect::<Vec<_>>();
    for note in notes {
        let Some(original) = originals.get(&note.id) else {
            continue;
        };
        let mut best = (original.first, original.first);
        let mut cursor = original.first;
        let mut consider = |first: i64, last: i64| {
            let size = last.saturating_sub(first);
            let longest = best.1.saturating_sub(best.0);
            if size > longest || (towards_end && size == longest) {
                best = (first, last);
            }
        };
        let from=ends.partition_point(|&end| end<=original.first);
        for edit in &order[from..] {
            if edit.first >= original.last {
                break;
            }
            if edit.id == original.id
                || edit.last <= cursor
                || !original.meets(edit.pitch, independent_keys)
            {
                continue;
            }
            if edit.first > cursor {
                consider(cursor, edit.first);
            }
            cursor = edit.last.min(original.last);
        }
        consider(cursor, original.last);
        let minimum = original.minimum();
        if best.1 - best.0 < minimum {
            if towards_end {
                best = (original.last - minimum, original.last);
            } else {
                best = (original.first, original.first + minimum);
            }
        }
        note.onset = best.0;
        note.duration = best.1 - best.0;
    }
}

#[derive(Default)]
pub struct MoveLimits {
    keys: BTreeMap<i32,Vec<(i64,i64)>>,
    independent_keys: bool,
}

impl MoveLimits {
    pub fn new(neighbors:&[Neighbor], independent_keys:bool) -> Self {
        if !independent_keys {return Self::default();}
        let mut keys=BTreeMap::<i32,Vec<_>>::new();
        for n in neighbors {
            let key=n.pitch;
            let reserve=n.minimum();
            keys.entry(key).or_default().push((n.last-reserve,n.first+reserve));
        }
        for spans in keys.values_mut() {
            spans.sort_unstable_by_key(|&(left,right)|(left,std::cmp::Reverse(right)));
            // Only the outermost constraints in each direction affect the drop.
            let mut rightmost=i64::MIN;
            spans.retain(|&(_,right)| {
                if right<=rightmost {return false;}
                rightmost=right;
                true
            });
        }
        Self {keys,independent_keys}
    }

    fn boundary(&self, edits:&[Neighbor], left:bool) -> i64 {
        let mut at=0;
        loop {
            let before=at;
            for note in edits {
                let pitch=note.pitch;
                let Some(spans)=self.keys.get(&pitch) else {continue};
                if left {
                    let i=spans.partition_point(|&(_,end)| end.saturating_sub(note.first)<=at);
                    if let Some(&(start,_))=spans.get(i) {
                        at=at.min(start.saturating_sub(note.last));
                    }
                } else {
                    let i=spans.partition_point(|&(start,_)| start.saturating_sub(note.last)<at);
                    if let Some(&(_,end))=spans[..i].last() {
                        at=at.max(end.saturating_sub(note.first));
                    }
                }
            }
            if before==at {return at;}
        }
    }

    pub fn resolve(&self, notes:&mut [Note], neighbors:&[Neighbor], indices:&[usize], delta:i64, pitch:i32)->i64 {
        if delta==0 && pitch==0 {
            leave_room(notes,neighbors,&[],false,self.independent_keys);
            return 0;
        }
        let mut edits=indices.iter().map(|&i|Neighbor::from(&notes[i])).collect::<Vec<_>>();
        let correction = if !self.independent_keys {0} else if delta==0 {
            let left=self.boundary(&edits,true);
            let right=self.boundary(&edits,false);
            if left.unsigned_abs()<=right.unsigned_abs() {left} else {right}
        } else { self.boundary(&edits,delta>0) };
        if correction!=0 {
            for (&index,edit) in indices.iter().zip(&mut edits) {
                let n=&mut notes[index];
                n.onset=n.onset.saturating_add(correction);
                *edit=Neighbor::from(&*n);
            }
        }
        leave_room(notes,neighbors,&edits,delta>=0,self.independent_keys);
        delta.saturating_add(correction)
    }
}

pub fn resolve_resize(
    notes: &mut [Note],
    neighbors: &[Neighbor],
    selected: &[Note],
    left: bool,
    min_len: i64,
    independent_keys: bool,
) {
    let mut edits = Vec::new();
    let originals: BTreeMap<_, _> = selected
        .iter()
        .map(|note| (note.id, Neighbor::from(note)))
        .collect();
    for note in notes.iter_mut() {
        let Some(original) = originals.get(&note.id) else {
            continue;
        };
        let latest = Neighbor::from(&*note);
        let minimum = min_len.max(1);
        if left {
            let latest_start = original.last.saturating_sub(minimum);
            let boundary = neighbors
                .iter()
                .filter(|n| n.meets(note.pitch, independent_keys) && n.first < original.first)
                .map(|n| n.first + n.minimum())
                .max()
                .unwrap_or(i64::MIN);
            note.onset = latest.first.max(boundary).min(latest_start);
            note.duration = original.last.saturating_sub(note.onset);
        } else {
            let earliest_end = original.first.saturating_add(minimum);
            let boundary = neighbors
                .iter()
                .filter(|n| {
                    n.meets(note.pitch, independent_keys)
                        && (n.first, n.id) > (original.first, original.id)
                })
                .map(|n| n.last - n.minimum())
                .min()
                .unwrap_or(i64::MAX);
            note.onset = original.first;
            note.duration = latest
                .last
                .min(boundary)
                .max(earliest_end)
                .saturating_sub(note.onset);
        }
        edits.push(Neighbor::from(&*note));
    }
    leave_room(notes, neighbors, &edits, !left, independent_keys);
}

pub fn resolve_create(
    notes: &mut [Note],
    neighbors: &[Neighbor],
    id: EntityId,
    min_len: i64,
    independent_keys: bool,
    drawn:bool,
) {
    let Some(note) = notes.iter_mut().find(|n| n.id == id) else {
        return;
    };
    let requested = Neighbor::from(&*note);
    let minimum = min_len.max(1);
    let mut first = requested.first;
    let mut end = requested.last.max(first.saturating_add(minimum));
    for other in neighbors
        .iter()
        .filter(|n| n.meets(note.pitch, independent_keys))
    {
        if other.first < requested.first && requested.first < other.last {
            first = first.max(other.first + other.minimum());
        }
    }
    if let Some(next) = neighbors
        .iter()
        .filter(|n| n.meets(note.pitch, independent_keys) && n.first >= requested.first)
        .min_by_key(|n| (n.first, n.last))
    {
        let limit = if drawn || next.first == requested.first {
            let reserve=if drawn {minimum.min(next.last-next.first)}else{next.minimum()};
            next.last-reserve
        } else {
            next.first
        };
        end = end.min(limit);
        first = first.min(end.saturating_sub(minimum));
    }
    note.onset = first;
    note.duration = end.saturating_sub(first).max(minimum);
    let edit = Neighbor::from(&*note);
    leave_room(notes, neighbors, &[edit], false, independent_keys);
}
