//! Checks Ease against the listening study and the rendered sample positions.

use super::perform;
use crate::{TRAILING_SILENCE_SAMPLES, wav_bytes};

#[test]
fn ease_v1_matches_the_selected_recording() {
    let take = perform("the tests passed", 1.0, true).expect("valid preview");
    let golden = include_bytes!("../../tests/fixtures/ease_v1.wav");
    assert!(wav_bytes(&take.samples).expect("valid WAV") == golden.as_slice());
}

#[test]
fn fast_words_link_and_thoughts_end_on_a_rest() {
    let line = "We found the issue and the fix is already live";
    let take = perform(line, 1.0, true).expect("valid preview");
    let beats = &take.beats;
    assert_eq!(beats[3].text, "issue");
    assert!(beats[2].speed > beats[3].speed);
    assert_eq!(beats[3].pause, 7056);
    assert!(beats[3].link.abs() < f64::EPSILON);
    assert!(beats[4].link > 0.9);
    assert!(beats.last().expect("a final beat").speed < 1.0);
    assert_eq!(
        take.samples,
        perform(line, 1.0, true).expect("valid preview").samples
    );
    assert!(
        perform(line, 1.2, true)
            .expect("valid preview")
            .samples
            .len()
            < take.samples.len()
    );
    assert!(
        perform(line, 0.8, true)
            .expect("valid preview")
            .samples
            .len()
            > take.samples.len()
    );
    let round = perform(line, 1.0, false).expect("valid preview");
    assert!(
        round
            .beats
            .iter()
            .all(|beat| beat.link.abs() < f64::EPSILON && (beat.speed - 1.0).abs() < f64::EPSILON)
    );
}

#[test]
fn word_times_include_subwords_but_exclude_pauses() {
    for line in [
        "I'll be there when you’re ready.",
        "Wait... are you sure?",
        "Can you hear me? Yes, yes, yes!",
        "supercalifragilisticexpialidocious",
        "A long unpunctuated line with many words that should break into shorter groups",
        "Ready, set, go!",
        "你好",
    ] {
        let take = perform(line, 1.0, true).expect("valid preview");
        for pair in take.beats.windows(2) {
            assert_eq!(pair[0].end + pair[0].pause, pair[1].start);
            if pair[0].pause > 4851 {
                assert!(pair[0].link.abs() < f64::EPSILON);
            }
        }
        let last = take.beats.last().expect("a final beat");
        assert_eq!(
            usize::try_from(last.end + last.pause + TRAILING_SILENCE_SAMPLES)
                .expect("sample count fits"),
            take.samples.len()
        );
    }
    let contraction = perform("I’ll be there", 1.0, true).expect("valid preview");
    assert_eq!(contraction.beats[0].text, "i’ll");
    let wait = perform("Wait... are you sure?", 1.25, true).expect("valid preview");
    assert_eq!(wait.beats[0].pause, 41013);
    let repeated = perform("hello hello hello", 1.0, true).expect("valid preview");
    assert!(repeated.beats[0].speed < repeated.beats[1].speed);
    assert!(repeated.beats[1].speed > repeated.beats[2].speed);
}

#[test]
fn validates_input_before_rendering() {
    for invalid in [0.74, 1.26, f64::NAN, f64::INFINITY] {
        assert!(perform("hi", invalid, true).is_err());
    }
    assert!(perform(" ", 1.0, true).is_err());
    assert!(perform(&"x".repeat(251), 1.0, true).is_err());
    assert!(
        perform("?", 1.0, true)
            .expect("valid preview")
            .beats
            .is_empty()
    );
}
