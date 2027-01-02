use crate::model::{Note, QUARTER};

/// Extend selections into neighboring gaps without crossing other notes.
pub(in crate::editor) fn selected(notes: Vec<(Note, bool)>) -> Vec<(i64, i64)> {
    selected_bounds(notes.into_iter().map(|(n, chosen)| (n.onset, n.onset.saturating_add(n.duration), chosen)).collect())
}

pub(in crate::editor) fn selected_bounds(mut notes: Vec<(i64, i64, bool)>) -> Vec<(i64, i64)> {
    notes.sort_by_key(|&(begin, _, _)| begin);
    let midpoint = |a: i64, b: i64| ((i128::from(a) + i128::from(b)) / 2) as i64;
    let mut ranges: Vec<(i64, i64)> = Vec::new();
    for (index, &(begin, end, chosen)) in notes.iter().enumerate() {
        if !chosen {
            continue;
        }
        let mut left = begin;
        let mut right = end;
        if index == 0 {
            left = left.saturating_sub(QUARTER / 2);
        } else {
            let previous_end = notes[index - 1].1;
            if previous_end < left {
                left = left
                    .saturating_sub(QUARTER / 2)
                    .max(midpoint(previous_end, left));
            }
        }
        if let Some(&(next, _, _)) = notes.get(index + 1) {
            if end < next {
                right = end
                    .saturating_add(QUARTER / 2)
                    .min(midpoint(end, next));
            }
        } else {
            right = end.saturating_add(QUARTER / 2);
        }
        if let Some(last) = ranges.last_mut()
            && left <= last.1
        {
            last.1 = last.1.max(right);
        } else {
            ranges.push((left, right));
        }
    }
    let mut protected: Vec<(i64, i64)> = Vec::new();
    for &(begin, end, chosen) in &notes {
        if chosen {
            continue;
        }
        if let Some(last) = protected.last_mut()
            && begin <= last.1
        {
            last.1 = last.1.max(end);
        } else {
            protected.push((begin, end));
        }
    }
    let mut result = Vec::new();
    let mut index = 0;
    for (mut begin, end) in ranges {
        while index < protected.len() && protected[index].1 <= begin {
            index += 1;
        }
        let mut current = index;
        while current < protected.len() && protected[current].0 < end {
            let (left, right) = protected[current];
            if begin < left {
                result.push((begin, left));
            }
            begin = begin.max(right);
            if begin >= end {
                break;
            }
            current += 1;
        }
        if begin < end {
            result.push((begin, end));
        }
    }
    result
}
