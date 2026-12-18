//! Exposes one rendered take and its word timing to the listening page.

use wasm_bindgen::prelude::{JsError, wasm_bindgen};

use crate::{SYNTH_SAMPLE_RATE_HZ, ease, wav_bytes};

/// Keeps playback, the saved WAV and the word display on one timeline.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Speech(ease::Take);

#[wasm_bindgen]
impl Speech {
    /// Returns the words in playback order, with contractions grouped.
    pub fn words(&self) -> Vec<String> {
        self.0.beats.iter().map(|beat| beat.text.clone()).collect()
    }

    /// Gives each word's start and end in seconds, speed multiplier, following
    /// pause in seconds and link level.
    pub fn timings(&self) -> Vec<f64> {
        let rate = f64::from(SYNTH_SAMPLE_RATE_HZ);
        self.0
            .beats
            .iter()
            .flat_map(|beat| {
                [
                    f64::from(beat.start) / rate,
                    f64::from(beat.end) / rate,
                    beat.speed,
                    f64::from(beat.pause) / rate,
                    beat.link,
                ]
            })
            .collect()
    }

    /// Encodes the take as a mono WAV file.
    ///
    /// # Errors
    ///
    /// Returns a JavaScript error if WAV serialization fails.
    pub fn wav(&self) -> Result<Vec<u8>, JsError> {
        wav_bytes(&self.0.samples).map_err(|error| JsError::new(&error.to_string()))
    }
}

/// Renders Ease with automatic phrasing or Round at the selected pace.
///
/// # Errors
///
/// Returns a JavaScript error for invalid text or pace, or if analysis fails.
#[wasm_bindgen]
pub fn speak(text: &str, pace: f64, automatic: bool) -> Result<Speech, JsError> {
    ease::perform(text, pace, automatic)
        .map(Speech)
        .map_err(|error| JsError::new(&error))
}
