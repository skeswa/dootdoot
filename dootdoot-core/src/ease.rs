//! Plans and renders the Ease and Round listening previews.

mod phrasing;

#[cfg(test)]
mod tests;

use self::phrasing::score;
use crate::{
    ExplainRow, LEADING_SILENCE_SAMPLES, PhraseBoundaryStrength, PosClass, SequenceEvent,
    WORD_PAUSE_SAMPLES,
    engine::{TextAnalysis, analyze_text},
    estimate_syllable_sample_counts, plan_phrase_prosody, quantize_sample,
    sequence::{paced_sequence, round_f64_to_u32},
};

/// Limits pitch glides to short gaps of at most 60 ms.
const MAX_LINK_GAP_SAMPLES: u32 = 2646;

#[derive(Debug)]
pub(crate) struct Beat {
    pub(crate) text: String,
    pub(crate) speed: f64,
    pub(crate) start: u32,
    pub(crate) end: u32,
    pub(crate) pause: u32,
    pub(crate) link: f64,
}

#[derive(Debug)]
pub(crate) struct Take {
    pub(crate) beats: Vec<Beat>,
    pub(crate) samples: Vec<i16>,
}

#[derive(Debug)]
struct Word {
    text: String,
    pos: PosClass,
    syllables: usize,
    boundary: bool,
    hesitation: bool,
    speed: f64,
    rest: u32,
}

/// Plans speed and articulation before synthesis so timing changes leave pitch
/// targets intact.
pub(crate) fn perform(text: &str, pace: f64, automatic: bool) -> Result<Take, String> {
    if text.trim().is_empty() || text.chars().count() > 250 {
        return Err("Enter a line of up to 250 characters.".into());
    }
    if !(0.75..=1.25).contains(&pace) {
        return Err("Choose a pace from 75% to 125%.".into());
    }
    let TextAnalysis {
        mut events,
        explain_rows: rows,
    } = analyze_text(text).map_err(|e| e.to_string())?;
    let plan = plan_phrase_prosody(&events);
    let syllables: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            SequenceEvent::Syllable(syllable) => Some(syllable),
            _ => None,
        })
        .collect();
    let mut words = group_words(rows, &syllables, plan.syllables());
    let count = syllables.len();
    debug_assert_eq!(
        words.iter().map(|word| word.syllables).sum::<usize>(),
        count
    );
    if automatic {
        for phrase in words.split_inclusive_mut(|word| word.boundary) {
            score(phrase);
        }
    }

    let mut rates = Vec::with_capacity(count);
    let mut rests = vec![0; count];
    for word in &mut words {
        word.speed = (word.speed * pace).clamp(0.68, 2.15);
        rates.extend(std::iter::repeat_n(word.speed, word.syllables));
        rests[rates.len() - 1] = word.rest;
    }
    let mut links = vec![0.; count];
    let mut gaps = vec![0; count];
    let voiced = events.iter_mut().filter_map(|event| match event {
        SequenceEvent::Syllable(syllable) => Some(syllable),
        _ => None,
    });
    for (i, syllable) in voiced.enumerate() {
        let syllable_plan = plan.syllables()[i];
        let timing = syllable.timing();
        let mut gap = timing
            .pause_override()
            .unwrap_or_else(|| syllable_plan.pause_samples());
        if rests[i] > 0 {
            gap = rests[i];
            *syllable = syllable.with_timing(timing.with_pause_override(gap).suppress_bridge());
        } else if i + 1 < count
            && syllable_plan.boundary_strength() == PhraseBoundaryStrength::Word
            && !timing.is_hesitation()
            && (1..=WORD_PAUSE_SAMPLES).contains(&gap)
        {
            let speed = (rates[i] + rates[i + 1]) * 0.5;
            if automatic && timing.bridge_suppressed() && gap <= MAX_LINK_GAP_SAMPLES {
                links[i] = link_at(speed);
            }
            gap = round_f64_to_u32(f64::from(gap) / speed);
            *syllable = syllable.with_timing(timing.with_pause_override(gap));
        }
        gaps[i] = gap;
        *syllable = syllable.with_duration_scale(syllable.duration_scale() / rates[i]);
    }
    let lengths = estimate_syllable_sample_counts(&events);
    let beats = time_words(words, &lengths, &gaps, &links);
    let samples = paced_sequence(&events, &links)
        .samples()
        .iter()
        .copied()
        .map(quantize_sample)
        .collect();
    Ok(Take { beats, samples })
}

/// Converts the final sample counts into the same word positions the listener
/// hears.
fn time_words(words: Vec<Word>, lengths: &[u32], gaps: &[u32], links: &[f64]) -> Vec<Beat> {
    let mut cursor = LEADING_SILENCE_SAMPLES;
    let mut index = 0;
    let mut beats = Vec::with_capacity(words.len());
    for word in words {
        let start = cursor;
        for _ in 0..word.syllables {
            cursor += lengths[index] + gaps[index];
            index += 1;
        }
        let pause = gaps[index - 1];
        beats.push(Beat {
            text: word.text,
            speed: word.speed,
            start,
            end: cursor - pause,
            pause,
            link: links[index - 1],
        });
    }
    beats
}

/// Eases from Round at normal speed to a full glide at 1.7 times normal speed.
fn link_at(speed: f64) -> f64 {
    let progress = ((speed * 100.0 - 100.0) / 70.0).clamp(0.0, 1.0);
    progress * progress * (3.0 - 2.0 * progress)
}

/// Maps each token back to its rendered syllables before grouping contractions.
fn group_words(
    rows: Vec<ExplainRow>,
    syllables: &[&crate::SyllableEvent],
    plan: &[crate::PhraseSyllablePlan],
) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut count = 0;
    for row in rows {
        let ExplainRow::Token(token) = row else {
            continue;
        };
        if !token.is_continuation() || words.is_empty() {
            words.push(Word {
                text: String::new(),
                pos: token.pos_class(),
                syllables: 0,
                boundary: false,
                hesitation: false,
                speed: 1.,
                rest: 0,
            });
        }
        let Some(word) = words.last_mut() else {
            continue;
        };
        word.text.push_str(token.token().trim_start_matches("##"));
        word.syllables += token.syllable_count();
        count += token.syllable_count();
        let last = count - 1;
        let timing = syllables[last].timing();
        let syllable_plan = plan[last];
        word.hesitation = timing.is_hesitation();
        word.boundary = word.hesitation
            || timing.pause_override().unwrap_or(0) > WORD_PAUSE_SAMPLES
            || matches!(
                syllable_plan.boundary_strength(),
                PhraseBoundaryStrength::Clause | PhraseBoundaryStrength::Sentence
            );
    }

    let mut joined: Vec<Word> = Vec::with_capacity(words.len());
    for word in words {
        let n = joined.len();
        if n >= 2
            && !joined[n - 2].boundary
            && !joined[n - 1].boundary
            && matches!(joined[n - 1].text.as_str(), "'" | "’")
            && matches!(
                word.text.as_str(),
                "m" | "t" | "ve" | "d" | "ll" | "s" | "re"
            )
        {
            let mut suffix = word;
            let stem = &joined[n - 2];
            suffix.text = format!("{}{}{}", stem.text, joined[n - 1].text, suffix.text);
            suffix.pos = stem.pos;
            suffix.syllables += stem.syllables + joined[n - 1].syllables;
            joined.truncate(n - 2);
            joined.push(suffix);
        } else {
            joined.push(word);
        }
    }
    joined
}
