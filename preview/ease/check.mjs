import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import init, * as voice from "../../target/ease-preview/voice.js";

await init({ module_or_path: readFileSync("target/ease-preview/voice_bg.wasm") });
function render(text, rate = 1, automatic = true) {
  const speech = voice.speak(text, rate, automatic);
  try {
    return { words: speech.words(), timings: speech.timings(), wav: Buffer.from(speech.wav()) };
  } finally {
    speech.free();
  }
}
test("the Ease preview matches the approved WAV", () => {
  const { wav } = render("the tests passed");
  assert.ok(wav.equals(readFileSync("dootdoot-core/tests/fixtures/ease_v1.wav")));
});
test("both modes report word positions inside the same audio they return", () => {
  const text = "I'll wait... are you ready?";
  const ease = render(text);
  const round = render(text, 1, false);
  assert.deepEqual(ease, render(text));
  assert.ok(!ease.wav.equals(round.wav));
  for (const { words, timings, wav } of [ease, round]) {
    assert.deepEqual(words, ["i'll", "wait", "are", "you", "ready"]);
    assert.equal(timings.length, words.length * 5);
    for (let i = 0; i < timings.length; i += 5) {
      const [start, end, speed, gap, link] = timings.subarray(i, i + 5);
      assert.ok(start < end && end <= (wav.length - 44) / 88200);
      assert.ok(speed > 0 && link >= 0 && link <= 1);
      if (i + 5 < timings.length) assert.ok(Math.abs(end + gap - timings[i + 5]) < 1 / 44100);
    }
  }
});
test("invalid input does not disable later renders", () => {
  for (const [text, pace] of [
    [" ", 1],
    ["x".repeat(251), 1],
    ["ok", Infinity],
  ])
    assert.throws(() => render(text, pace));
  const text = "We made it home before dark.";
  assert.ok(render(text, 0.8).wav.length > render(text, 1.2).wav.length);
});
