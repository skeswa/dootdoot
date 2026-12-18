import init, { speak } from "./voice.js";
init()
  .then(() => {
    self.onmessage = ({ data: { id, text, rate, mode } }) => {
      let speech;
      try {
        speech = speak(text, rate, mode === "auto");
        const words = speech.words(),
          timing = speech.timings(),
          wav = speech.wav();
        self.postMessage({ id, words, timing, wav }, [timing.buffer, wav.buffer]);
      } catch (error) {
        self.postMessage({ id, error: error.message || "Unable to render this line." });
      } finally {
        speech?.free();
      }
    };
    self.postMessage({ ready: true });
  })
  .catch(() => self.postMessage({ failed: true }));
