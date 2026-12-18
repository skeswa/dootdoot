//! Selects pauses and word speeds for conversational English.

use super::{PosClass, Word};

const CLAUSE_REST_SAMPLES: u32 = 7056;
const SHORT_REST_SAMPLES: u32 = 5292;

/// Leaves existing pauses intact and breaks long runs near a clause or a light
/// word.
pub(super) fn score(mut words: &mut [Word]) {
    while !words.is_empty() {
        let length = words.len();
        let split =
            (3..length.saturating_sub(2).min(11)).find(|&index| clause_start(&words[index..]));
        let (end, rest) = if let Some(split_at) = split {
            (split_at, CLAUSE_REST_SAMPLES)
        } else if length > 10 {
            let split_at = (4..=8)
                .filter(|&index| {
                    !light(&words[index - 1].text)
                        && !matches!(words[index].text.as_str(), "'" | "’")
                })
                .min_by_key(|&index| {
                    index.abs_diff(6) + usize::from(!light(&words[index].text)) * 2
                })
                .unwrap_or(6);
            (split_at, SHORT_REST_SAMPLES)
        } else {
            (length, 0)
        };
        let (phrase, remaining) = words.split_at_mut(end);
        phrase[end - 1].rest = rest;
        for index in 0..end {
            phrase[index].speed = rate(phrase, index);
        }
        words = remaining;
    }
}

/// Gives the last word time to settle and compresses predictable words in the
/// middle.
fn rate(words: &[Word], index: usize) -> f64 {
    let length = words.len();
    let word = &words[index];
    let text = word.text.as_str();
    if length == 1 {
        return if word.hesitation { 0.94 } else { 1. };
    }
    if index + 1 == length {
        return if word.rest > 0 || word.hesitation {
            0.90
        } else if word.syllables >= 3 {
            1.06
        } else if word.boundary {
            0.84
        } else if word.pos.is_content() {
            0.72
        } else if length >= 5 {
            0.87
        } else {
            0.795
        };
    }
    if matches!(
        text,
        "never" | "no" | "not" | "only" | "really" | "finally" | "always" | "very" | "please"
    ) {
        return 1.06;
    }
    if index == 0 {
        return match text {
            "a" | "an" | "the" => 1.85,
            "and" | "or" | "but" | "then" => 1.86,
            "are" | "can" | "do" | "did" | "is" | "have" if length >= 3 => 1.9,
            _ if words[1].text == text => 1.30,
            _ if length == 2 => 1.42,
            _ => 1.10,
        };
    }
    if words[index - 1].text == text {
        return 1.93;
    }
    if matches!(text, "the" | "a" | "an" | "of" | "to") {
        return 1.96;
    }
    if light(text) {
        return 1.83;
    }
    if index + 2 == length && length >= 5 {
        return 1.1;
    }
    if word.syllables >= 3 {
        return 1.36;
    }
    if word.pos.is_content() {
        return 1.64;
    }
    if words[..index].iter().any(|p| p.text == text) {
        return 1.88;
    }
    1.74
}

fn clause_start(words: &[Word]) -> bool {
    match words[0].text.as_str() {
        "but" | "because" | "although" | "while" | "unless" | "before" | "after" | "when"
        | "then" | "until" | "since" | "if" | "so" => true,
        "and" | "or" => {
            matches!(
                words[1].text.as_str(),
                "i" | "we" | "you" | "he" | "she" | "it" | "they" | "there" | "now" | "then"
            ) || words[1..].iter().take(5).any(|word| {
                word.pos == PosClass::Verb
                    || matches!(
                        word.text.as_str(),
                        "is" | "are" | "was" | "will" | "has" | "can"
                    )
            })
        }
        _ => false,
    }
}

fn light(text: &str) -> bool {
    const CONNECTORS: &[&str] = &[
        "a", "an", "the", "to", "on", "of", "and", "or", "but", "by", "with", "in", "for", "from",
        "at", "as", "are", "is", "was", "were", "has", "have", "had", "will", "would", "can",
        "could", "should", "you", "we", "it", "he", "she", "they", "i", "my", "our", "your",
        "their", "his", "her", "its", "'", "’", "re", "ve", "ll", "s", "t",
    ];
    CONNECTORS.contains(&text)
}
