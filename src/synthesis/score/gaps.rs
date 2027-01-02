use super::{ScoreNote, ScorePhone};
mod cache;
pub(crate) use cache::publish;

pub(super) fn blocked(barriers: &[(f64, f64)], begin: f64, end: f64) -> bool {
    let stop = barriers.partition_point(|&(start, _)| start < end);
    barriers[..stop]
        .last()
        .is_some_and(|&(_, stop)| stop > begin)
}

pub(super) fn merge_barriers(mut barriers: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    barriers.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut result: Vec<(f64, f64)> = Vec::new();
    for (begin, end) in barriers {
        if let Some(last) = result.last_mut()
            && begin <= last.1
        {
            last.1 = last.1.max(end);
        } else {
            result.push((begin, end));
        }
    }
    result
}

// SV2P 2.3.1, 0x9b4880 and 0x9b2960. The score clock is already
// quantized, so compare whole frames at the strict 200 ms boundary.
const MAX_GAP_SECONDS: f64 = 0.2;

fn short_gap(seconds: f64) -> bool {
    let frames = (seconds / super::FRAME_SECONDS).round();
    frames > 0.0 && frames < MAX_GAP_SECONDS / super::FRAME_SECONDS
}

// 0x94df10 consults the editor's phoneme table. A converted model token
// can have a different class, particularly for codas and glides.
pub(super) fn mark_cores(notes: &mut [ScoreNote], lexicon: &super::LyricFrontend) {
    use crate::model::Language;
    for word in notes.chunk_by_mut(|a, b| {
        a.source_note_id.is_some() && a.source_note_id == b.source_note_id
    }) {
        if word[0].kind != 0 {
            continue;
        }
        let mut core = Some(0);
        let phones = word.iter().flat_map(|n| &n.phones).filter(|p| !p.separator);
        for (index, phone) in phones.enumerate() {
            let entry = Language::parse(&phone.language).and_then(|language| {
                if phone.xsampa {
                    lexicon.catalog.xsampa(language, &phone.token)
                } else {
                    let token = crate::synthesis::voice::resource_phone_symbol(&phone.token)
                        .unwrap_or(&phone.token);
                    lexicon.catalog.system(language, token)
                }
            });
            let Some(entry) = entry else {
                // Explicit scores and unmapped phones still use the model table.
                core = None;
                break;
            };
            if matches!(entry.category.as_str(), "vowel" | "diphthong") {
                core = Some(index);
                break;
            }
        }
        word[0].gap_core = core;
    }
}

pub(super) fn absorb(notes: &mut [ScoreNote], seconds: f64) -> bool {
    if !short_gap(seconds) {
        return false;
    }
    extend_previous(notes, seconds)
}

// Give the normal SV1 onset allocator the preceding vowel as its host.
// SV1 uses unrounded seconds, including rests shorter than one frame.
pub(super) fn join_sv1_onset(
    notes: &mut [ScoreNote],
    seconds: f64,
    syllable: &[ScorePhone],
    tree: &crate::synthesis::voice::PreparedTree,
) -> crate::synthesis::voice::Result<bool> {
    if !notes.last().is_some_and(|note| {
        note.source_note_id.is_some() && note.kind != 1 && note.note_error.is_none()
    }) {
        return Ok(false);
    }
    let classes = syllable.iter().map(|phone| {
        tree.resolve_phone_alphabet(&phone.language, &phone.token, phone.xsampa)
            .map(|phone| phone.source_class)
    });
    Ok(sv1_onset_gap(seconds, classes)? && extend_previous(notes, seconds))
}

fn sv1_onset_gap<'a>(
    seconds: f64,
    classes: impl Iterator<Item = crate::synthesis::voice::Result<Option<&'a str>>>,
) -> crate::synthesis::voice::Result<bool> {
    // Compare at nanosecond precision so the 100 ms boundary is stable across tempos.
    if seconds <= 0.0 || (seconds * 1e9).round() >= 100_000_000.0 {
        return Ok(false);
    }
    for (index, class) in classes.enumerate() {
        match class? {
            Some("silence" | "breath") => return Ok(false),
            Some("vowel" | "diphthong") => return Ok(index > 0),
            _ => {}
        }
    }
    Ok(false)
}

fn extend_previous(notes: &mut [ScoreNote], seconds: f64) -> bool {
    let Some(last) = notes.last() else {
        return false;
    };
    let source = last.source_note_id;
    for note in notes
        .iter_mut()
        .rev()
        .take_while(|note| note.source_note_id == source)
    {
        note.duration_seconds += seconds;
    }
    true
}

pub(super) fn separator(language: &str) -> ScorePhone {
    ScorePhone {
        model_bound: false,
        dictionary: None,
        separator: true,
        xsampa: false,
        language: language.into(),
        token: "sil".into(),
        display_token: None,
        vocoder_token: None,
        onset_offset_seconds: None,
    }
}

#[cfg(test)]
mod tests {
    use super::{short_gap, sv1_onset_gap};

    #[test]
    fn sv1_short_rests_only_join_syllables_with_an_onset() {
        let join = |gap: f64, classes: &[&str]| {
            sv1_onset_gap(gap, classes.iter().map(|class| Ok(Some(*class)))).unwrap()
        };
        let ka = ["stop", "vowel"];
        assert!(join(0.000001, &ka));
        assert!(join(0.010, &ka));
        assert!(join(0.060, &["stop", "semivowel", "vowel"]));
        assert!(!join(0.010, &["vowel"]));
        assert!(!join(0.010, &["breath", "vowel"]));
        assert!(!join(0.010, &["stop"]));
        assert!(!join(0.0, &ka));
        assert!(!join(1.2 - 1.1, &ka));
        assert!(!join(0.25, &ka));
    }

    #[test]
    fn rest_threshold_is_independent_of_note_position() {
        for start in [0.0, 1.0, 1.34, 100.005] {
            assert!(!short_gap(0.0));
            assert!(short_gap((start + 0.195) - start));
            assert!(!short_gap((start + 0.2) - start));
            assert!(!short_gap((start + 0.205) - start));
        }
    }
}
