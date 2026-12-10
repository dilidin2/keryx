// keryx default SFX set for the Twitch alerts overlay.
// Short playful doodle-style SFX, rendered offline with web-audio-api.
// Usage: cd tools && npm init -y && npm i web-audio-api && node gen-sfx.mjs
// Output lands in out/; the binary seeds ~/.local/share/keryx/sounds/ at startup.
import fs from "fs";
import {
  renderToWav, createNoiseSource, createOscillator, envelope, thud,
  linearSweep, expSweep
} from "./webaudio.mjs";

const OUT = "out";
fs.mkdirSync(OUT, { recursive: true });

// Simple pluck/chime note: osc + envelope, optional detuned second osc for shimmer.
function note(ctx, time, freq, dur, type = "triangle", peak = 0.4, shimmer = false) {
  const osc = createOscillator(ctx, type, freq);
  const gain = ctx.createGain();
  osc.connect(gain); gain.connect(ctx.destination);
  envelope(gain, time, 0.008, peak, dur);
  osc.start(time); osc.stop(time + dur + 0.05);
  if (shimmer) {
    const o2 = createOscillator(ctx, "sine", freq * 2.01);
    const g2 = ctx.createGain();
    o2.connect(g2); g2.connect(ctx.destination);
    envelope(g2, time, 0.008, peak * 0.35, dur * 0.8);
    o2.start(time); o2.stop(time + dur);
  }
}

function whoosh(ctx, time, dur, from, to, peak = 0.3) {
  const noise = createNoiseSource(ctx, dur + 0.2);
  const filter = ctx.createBiquadFilter();
  filter.type = "bandpass"; filter.Q.value = 1.4;
  const gain = ctx.createGain();
  noise.connect(filter); filter.connect(gain); gain.connect(ctx.destination);
  linearSweep(filter.frequency, time, from, to, dur);
  envelope(gain, time, dur * 0.4, peak, dur * 0.6);
  noise.start(time); noise.stop(time + dur);
}

function impact(ctx, time, from = 150, to = 40, peak = 0.8) {
  const osc = createOscillator(ctx, "sine", from);
  const gain = ctx.createGain();
  osc.connect(gain); gain.connect(ctx.destination);
  expSweep(osc.frequency, time, from, to, 0.25);
  thud(gain, time, peak, 0.3);
  osc.start(time); osc.stop(time + 0.4);
}

const jobs = {
  // follow: two-note chime + sparkle
  "follow.wav": 1.2,
  // sub: rising coin arpeggio
  "sub.wav": 1.6,
  // raid: whoosh in + impact
  "raid.wav": 1.6,
  // cheer: bright fast run + shimmer ping
  "cheer.wav": 1.9,
  // ban: dark thud + descending sweep
  "ban.wav": 1.3,
  // unban: soft rise + gentle chime
  "unban.wav": 1.3,
  // prediction: three ticks + final ping
  "prediction.wav": 1.6,
  // trigger: pop + blip
  "trigger.wav": 0.8
};

const schedulers = {
  "follow.wav": (ctx) => {
    note(ctx, 0.02, 659.25, 0.18, "triangle", 0.45, true);   // E5
    note(ctx, 0.14, 880.0, 0.35, "triangle", 0.45, true);    // A5
    note(ctx, 0.30, 1760.0, 0.3, "sine", 0.18);              // sparkle
  },
  "sub.wav": (ctx) => {
    const run = [523.25, 659.25, 783.99, 1046.5];            // C5 E5 G5 C6
    run.forEach((f, i) => note(ctx, 0.02 + i * 0.12, f, 0.22, "square", 0.16, true));
    note(ctx, 0.55, 1046.5, 0.6, "triangle", 0.4, true);     // hold top
  },
  "raid.wav": (ctx) => {
    whoosh(ctx, 0.0, 0.7, 300, 3200, 0.3);
    impact(ctx, 0.75);
    note(ctx, 0.78, 392.0, 0.5, "triangle", 0.35, true);     // G4 tail
  },
  "cheer.wav": (ctx) => {
    const run = [392.0, 523.25, 659.25, 783.99, 1046.5];     // G4 C5 E5 G5 C6
    run.forEach((f, i) => note(ctx, 0.02 + i * 0.09, f, 0.2, "triangle", 0.3, true));
    note(ctx, 0.55, 1568.0, 0.7, "sine", 0.22, true);        // shimmer ping
    note(ctx, 0.62, 2093.0, 0.6, "sine", 0.12);
  },
  "ban.wav": (ctx) => {
    impact(ctx, 0.0, 220, 55, 0.9);
    const osc = createOscillator(ctx, "sawtooth", 220);
    const gain = ctx.createGain();
    const filter = ctx.createBiquadFilter();
    filter.type = "lowpass";
    osc.connect(filter); filter.connect(gain); gain.connect(ctx.destination);
    expSweep(osc.frequency, 0.0, 220, 60, 0.8);
    envelope(gain, 0.0, 0.01, 0.25, 0.9);
    osc.start(0); osc.stop(1.0);
  },
  "unban.wav": (ctx) => {
    whoosh(ctx, 0.0, 0.5, 400, 1800, 0.18);
    note(ctx, 0.45, 587.33, 0.25, "triangle", 0.35, true);   // D5
    note(ctx, 0.60, 880.0, 0.45, "triangle", 0.35, true);    // A5
  },
  "prediction.wav": (ctx) => {
    for (let i = 0; i < 3; i++) note(ctx, 0.02 + i * 0.22, 1200, 0.07, "sine", 0.3); // ticks
    note(ctx, 0.75, 1568.0, 0.6, "triangle", 0.35, true);    // final ping
  },
  "trigger.wav": (ctx) => {
    const noise = createNoiseSource(ctx, 0.1);
    const gain = ctx.createGain();
    noise.connect(gain); gain.connect(ctx.destination);
    thud(gain, 0.0, 0.55, 0.06);
    noise.start(0); noise.stop(0.08);
    const osc = createOscillator(ctx, "sine", 900);
    const g2 = ctx.createGain();
    osc.connect(g2); g2.connect(ctx.destination);
    expSweep(osc.frequency, 0.02, 900, 450, 0.12);
    thud(g2, 0.02, 0.55, 0.18);
    osc.start(0.02); osc.stop(0.3);
  }
};

for (const [name, dur] of Object.entries(jobs)) {
  const { wav } = await renderToWav(dur, schedulers[name]);
  fs.writeFileSync(`${OUT}/${name}`, wav);
  console.log(`OK ${name} ${dur}s`);
}