//! Preserve overlapping notes as independent monophonic performance voices.

pub(crate) fn voices(notes: &[(i64, i64, f64)]) -> Vec<Vec<usize>> {
    let mut order: Vec<_> = (0..notes.len()).collect();
    order.sort_by(|&left, &right| {
        notes[left]
            .0
            .cmp(&notes[right].0)
            .then_with(|| notes[left].2.total_cmp(&notes[right].2))
            .then_with(|| left.cmp(&right))
    });
    let mut voices: Vec<Vec<usize>> = Vec::new();
    for index in order {
        let (start, _, pitch) = notes[index];
        let available = voices
            .iter()
            .enumerate()
            .filter(|(_, voice)| notes[*voice.last().expect("nonempty voice")].1 <= start)
            .min_by(|(_, left), (_, right)| {
                let left = notes[*left.last().expect("nonempty voice")];
                let right = notes[*right.last().expect("nonempty voice")];
                (left.2 - pitch)
                    .abs()
                    .total_cmp(&(right.2 - pitch).abs())
                    .then_with(|| right.1.cmp(&left.1))
            })
            .map(|(voice, _)| voice);
        if let Some(voice) = available {
            voices[voice].push(index);
        } else {
            voices.push(vec![index]);
        }
    }
    voices
}

/// Touching notes in the same performance voice can share a slur.
pub fn connected_pairs(notes: &[(i64, i64, f64)]) -> Vec<(usize, usize)> {
    voices(notes)
        .into_iter()
        .flat_map(|voice| {
            voice
                .windows(2)
                .filter_map(|pair| {
                    (notes[pair[0]].1 == notes[pair[1]].0).then_some((pair[0], pair[1]))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
