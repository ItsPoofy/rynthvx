//! Rule-based phoneme lengths for a duration model that gives no usable prediction.
//!
//! Some setups make the R3 duration model return practically the same value for
//! every phoneme. Dividing a note by those values gives a "z" as much time as the
//! vowel beside it, so consonants start far too early. In that case, give each
//! consonant a typical sung length and leave the rest of the note to its vowels.
//! A model that does tell phonemes apart is never overridden.
use super::DurationRecord;
use crate::synthesis::voice::{PreparedTree, Result};

/// Observed values stay within 0.01 of zero, on a scale of roughly -1 to 1.
const FLAT_LIMIT: f32 = 0.03;
/// A single phoneme, or a pair, can be near zero by chance.
const FLAT_MINIMUM_PHONES: usize = 3;

/// The note length in seconds that the lengths below are written for.
const REFERENCE_NOTE: f64 = 0.5;
/// The most of a note that consonants may take, beside a vowel or a rest.
const VOWEL_LIMIT: f64 = 0.6;
const REST_LIMIT: f64 = 0.9;
/// The final vowel of a word sung on one note runs a little longer.
const FINAL_VOWEL: f64 = 1.3;
const MINIMUM_SECONDS: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Consonant(f64),
    Vowel,
    Rest,
}

pub(super) fn is_flat(scalars: &[f32]) -> bool {
    scalars.len() >= FLAT_MINIMUM_PHONES && scalars.iter().all(|value| value.abs() < FLAT_LIMIT)
}

fn kind(language: &str, token: &str, class: Option<&str>) -> Kind {
    match class {
        Some("vowel" | "diphthong") => return Kind::Vowel,
        Some("silence" | "breath") => return Kind::Rest,
        _ if matches!(token, "sil" | "pau" | "br") => return Kind::Rest,
        _ => {}
    }
    // Other languages reuse some of these spellings for different sounds.
    let known = if matches!(language, "english" | "japanese") {
        Some(match token {
            "p" | "t" => 0.090,
            "k" => 0.095,
            "b" | "d" => 0.065,
            "g" => 0.070,
            "dx" => 0.040,
            "cl" => 0.110,
            "f" => 0.105,
            "s" => 0.165,
            "sh" => 0.135,
            "th" => 0.095,
            "hh" | "h" => 0.070,
            "v" => 0.065,
            "z" | "zh" => 0.092,
            "dh" => 0.052,
            "ch" => 0.125,
            "ts" | "tr" => 0.130,
            "jh" => 0.095,
            "j" => 0.090,
            "dr" => 0.105,
            "m" | "ng" => 0.080,
            "n" | "l" | "ry" => 0.070,
            "ll" | "by" => 0.080,
            "r" => 0.075,
            "w" => 0.065,
            "y" => 0.055,
            "ky" => 0.110,
            "py" => 0.100,
            "gy" | "ny" => 0.085,
            "hy" | "my" => 0.090,
            _ => 0.0,
        })
        .filter(|seconds| *seconds > 0.0)
    } else {
        None
    };
    Kind::Consonant(known.unwrap_or(match class {
        Some("stop") => 0.080,
        Some("affricate") => 0.115,
        Some("fricative") => 0.110,
        Some("nasal") => 0.075,
        Some("semivowel") => 0.060,
        Some("coda") => 0.100,
        _ => 0.070,
    }))
}

/// Lengths in seconds that add up to `seconds`.
fn lengths(kinds: &[Kind], seconds: f64, amount: f64) -> Vec<f64> {
    let scale = amount * (seconds / REFERENCE_NOTE).max(0.0).powf(0.3).clamp(0.65, 1.25);
    let mut output: Vec<f64> = kinds
        .iter()
        .map(|kind| match kind {
            Kind::Consonant(natural) => (natural * scale).max(MINIMUM_SECONDS),
            _ => 0.0,
        })
        .collect();
    let consonants: f64 = output.iter().sum();
    let last_vowel = kinds.iter().rposition(|kind| *kind == Kind::Vowel);
    let limit = match last_vowel {
        Some(_) => VOWEL_LIMIT,
        None if kinds.contains(&Kind::Rest) => REST_LIMIT,
        // Nothing can stretch, so the consonants fill the note.
        None => {
            if consonants > 0.0 {
                output.iter_mut().for_each(|value| *value *= seconds / consonants);
            }
            return output;
        }
    } * seconds;
    let squeeze = if consonants > limit { limit / consonants } else { 1.0 };
    let weight = |index: usize| match kinds[index] {
        Kind::Consonant(_) => 0.0,
        _ if Some(index) == last_vowel => FINAL_VOWEL,
        _ => 1.0,
    };
    let weights: f64 = (0..kinds.len()).map(weight).sum();
    let left = seconds - consonants * squeeze;
    for (index, value) in output.iter_mut().enumerate() {
        *value = *value * squeeze + left * weight(index) / weights;
    }
    output
}

/// Duration logits, one per phoneme. A softmax over each record returns the lengths.
pub(super) fn logits(
    tree: &PreparedTree,
    records: &[DurationRecord],
    control: f32,
) -> Result<Vec<f32>> {
    let amount = 1.0 + f64::from(control.clamp(-0.9, 0.9));
    let mut output = Vec::new();
    for record in records {
        let (_, seconds) = record.timing()?;
        let mut kinds = Vec::with_capacity(record.phones.len());
        for phone in &record.phones {
            let resolved =
                tree.resolve_phone_alphabet(&phone.language, &phone.token, phone.xsampa)?;
            kinds.push(kind(&phone.language, &phone.token, resolved.source_class));
        }
        output.extend(
            lengths(&kinds, seconds, amount)
                .into_iter()
                .map(|value| value.max(1e-6).ln() as f32),
        );
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::{Kind, is_flat, kind, lengths};

    const S: Kind = Kind::Consonant(0.165);
    const T: Kind = Kind::Consonant(0.090);

    #[test]
    fn only_an_indistinct_prediction_is_flat() {
        assert!(is_flat(&[-0.002, -0.005, -0.002, 0.009]));
        assert!(!is_flat(&[-0.002, -0.4, 0.3, 0.1]));
        assert!(!is_flat(&[0.0, 0.0, 0.0, 0.2]));
        assert!(!is_flat(&[0.0, 0.0]));
        assert!(!is_flat(&[0.0, 0.0, f32::NAN]));
    }

    #[test]
    fn vowels_take_what_consonants_leave() {
        let result = lengths(&[Kind::Vowel, S], 0.5, 1.0);
        assert!((result[1] - 0.165).abs() < 1e-9);
        assert!((result.iter().sum::<f64>() - 0.5).abs() < 1e-9);
        let short = lengths(&[Kind::Vowel, S], 0.5, 0.5);
        assert!((short[1] - 0.0825).abs() < 1e-9);
    }

    #[test]
    fn crowded_short_notes_keep_their_vowel() {
        let result = lengths(&[Kind::Vowel, S, T, S, T], 0.15, 1.0);
        assert!((result[0] - 0.06).abs() < 1e-9);
        assert!((result.iter().sum::<f64>() - 0.15).abs() < 1e-9);
    }

    #[test]
    fn records_without_a_vowel_still_fill_their_time() {
        for kinds in [vec![S, T], vec![Kind::Rest, S], vec![Kind::Rest]] {
            let result = lengths(&kinds, 0.4, 1.0);
            assert!((result.iter().sum::<f64>() - 0.4).abs() < 1e-9);
            assert!(result.iter().all(|value| *value > 0.0));
        }
    }

    #[test]
    fn spelling_is_only_trusted_for_known_languages() {
        assert_eq!(kind("english", "dh", Some("fricative")), Kind::Consonant(0.052));
        assert_eq!(kind("spanish", "s", Some("fricative")), Kind::Consonant(0.110));
        assert_eq!(kind("english", "ae", Some("vowel")), Kind::Vowel);
        assert_eq!(kind("english", "sil", None), Kind::Rest);
    }
}
