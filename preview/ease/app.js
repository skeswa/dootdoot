const $ = (id) => document.getElementById(id);
const words = $("words"),
  pace = $("pace"),
  status = $("status"),
  save = $("save");
const buttons = [$("auto"), $("round")];
const worker = new Worker("./worker.js", { type: "module" });
let ready = false,
  failed = false,
  revision = 0,
  timer,
  context,
  source,
  current,
  running = 0;
let audioURL,
  take,
  mode = "auto",
  pending = false,
  marks = [],
  active;
const rate = () => Number(pace.value) / 100;
const name = () => (mode === "auto" ? "Ease" : "Round");
const label = () => name() + " · " + ((take.wav.length - 44) / 88200).toFixed(2) + " s";
function stop() {
  running++;
  if (source) {
    source.onended = null;
    source.stop();
    source.disconnect();
    source = null;
  }
  current?.classList.remove("playing");
  current?.removeAttribute("aria-label");
  current = null;
  active?.classList.remove("active");
  active = null;
  $("elapsed").style.transform = "scaleX(0)";
  if (take) status.textContent = label();
}
function resetTake(id) {
  clearTimeout(timer);
  revision++;
  take = null;
  mode = id;
  pending = false;
  $("mode").textContent = name() + " timing";
  $("score").replaceChildren();
  if (audioURL) URL.revokeObjectURL(audioURL);
  audioURL = null;
  save.removeAttribute("href");
}
function request() {
  if (pending || !ready || !words.value.trim()) return;
  clearTimeout(timer);
  pending = true;
  status.textContent = "Rendering " + name() + "…";
  worker.postMessage({ id: revision, text: words.value, rate: rate(), mode });
}
function update() {
  stop();
  resetTake("auto");
  const valid = !!words.value.trim();
  $("speed").textContent = rate().toFixed(2) + "×";
  pace.setAttribute("aria-valuetext", $("speed").textContent);
  for (const button of buttons) button.disabled = !ready || !valid;
  status.textContent = failed
    ? "Reload to try again."
    : !ready
      ? "Loading voice…"
      : !valid
        ? "Enter a line to play."
        : "Preparing Ease…";
  if (ready && valid) timer = setTimeout(request, 180);
}
words.oninput = () => {
  $("lines").selectedIndex = 0;
  update();
};
pace.oninput = update;
$("lines").onchange = () => {
  if (!$("lines").value) return;
  words.value = $("lines").value;
  update();
};
$("reset").onclick = () => {
  words.value = words.defaultValue;
  pace.value = pace.defaultValue;
  $("lines").selectedIndex = 0;
  update();
};
function show(data) {
  take = data;
  const score = $("score");
  score.replaceChildren();
  marks = data.words.map((word, i) => {
    const [start, end, speed, pause] = data.timing.subarray(i * 5, i * 5 + 4);
    const el = document.createElement("span");
    el.className = speed < 1 ? "beat slow" : "beat";
    el.textContent = word;
    const value = document.createElement("small");
    value.textContent = speed.toFixed(2) + "×";
    el.append(value);
    score.append(el);
    if (i + 1 < data.words.length && pause >= 0.11) {
      const rest = document.createElement("span");
      rest.className = "rest";
      rest.title = Math.round(pause * 1000) + " ms";
      score.append(rest);
    }
    return { start, end, el };
  });
  if (!marks.length) score.textContent = "Question chirp";
  audioURL = URL.createObjectURL(new Blob([data.wav], { type: "audio/wav" }));
  save.href = audioURL;
  save.download = "dootdoot-" + name().toLowerCase() + ".wav";
  status.dataset.seconds = (data.wav.length - 44) / 88200;
  status.textContent = label();
}
function bufferFrom(wav) {
  const pcm = new DataView(wav.buffer, wav.byteOffset + 44, wav.byteLength - 44);
  const buffer = context.createBuffer(1, pcm.byteLength / 2, 44100);
  const samples = buffer.getChannelData(0);
  let peak = 0,
    power = 0;
  for (let i = 0; i < samples.length; i++) {
    const v = pcm.getInt16(i * 2, true) / 32768;
    samples[i] = v;
    peak = Math.max(peak, Math.abs(v));
    power += v * v;
  }
  if (!peak) throw Error("Empty audio");
  const gain = Math.min(0.8 / peak, 0.05 / Math.sqrt(power / samples.length));
  for (let i = 0; i < samples.length; i++) samples[i] *= gain;
  return buffer;
}
function play() {
  if (!current || !take || source || context.state !== "running") return;
  try {
    const id = running;
    const buffer = bufferFrom(take.wav);
    source = context.createBufferSource();
    source.buffer = buffer;
    source.connect(context.destination);
    source.onended = () => {
      if (id === running) stop();
    };
    const start = context.currentTime;
    source.start();
    current.classList.add("playing");
    current.setAttribute("aria-label", "Stop " + name());
    status.textContent = label();
    function progress() {
      if (id !== running) return;
      const t = context.currentTime - start;
      const next = marks.find((m) => m.start <= t && t < m.end)?.el;
      if (next !== active) {
        active?.classList.remove("active");
        active = next;
        active?.classList.add("active");
      }
      $("elapsed").style.transform = "scaleX(" + Math.min(1, t / buffer.duration) + ")";
      if (t < buffer.duration) requestAnimationFrame(progress);
    }
    progress();
  } catch {
    stop();
    status.textContent = "Unable to play. Try saving the WAV.";
  }
}
for (const button of buttons)
  button.onclick = async () => {
    const cancel = current === button;
    stop();
    if (cancel) return;
    if (mode !== button.id) resetTake(button.id);
    current = button;
    const id = running;
    try {
      context ??= new (window.AudioContext || window.webkitAudioContext)();
      const resume = context.resume();
      if (!take) request();
      await resume;
      if (id === running) play();
    } catch {
      if (id === running) {
        stop();
        status.textContent = "Audio unavailable. Tap to retry.";
      }
    }
  };
function fail() {
  ready = false;
  failed = true;
  update();
}
worker.onerror = fail;
worker.onmessage = ({ data }) => {
  if (data.failed) return fail();
  if (data.ready) {
    ready = true;
    update();
    return;
  }
  if (data.id !== revision) return;
  pending = false;
  if (data.error) {
    stop();
    status.textContent = data.error;
    return;
  }
  show(data);
  play();
};
update();
