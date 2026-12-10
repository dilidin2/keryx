// Toolkit Web Audio per sound design (offline render in Node)
// Dipende da web-audio-api per OfflineAudioContext.

import * as wa from "web-audio-api";

export const sampleRate = 44100;

export function createOfflineContext(durationSec) {
  return new wa.OfflineAudioContext(2, Math.ceil(sampleRate * durationSec), sampleRate);
}

// ---- Rumore ----
export function createNoiseBuffer(ctx, duration = 2) {
  const length = Math.floor(ctx.sampleRate * duration);
  const buffer = ctx.createBuffer(1, length, ctx.sampleRate);
  const data = buffer.getChannelData(0);
  for (let i = 0; i < length; i++) data[i] = Math.random() * 2 - 1;
  return buffer;
}

export function createNoiseSource(ctx, duration = 2) {
  const source = ctx.createBufferSource();
  source.buffer = createNoiseBuffer(ctx, duration);
  source.loop = true;
  return source;
}

// ---- Oscillatore ----
export function createOscillator(ctx, type = "sine", freq = 440) {
  const osc = ctx.createOscillator();
  osc.type = type;
  osc.frequency.value = freq;
  return osc;
}

// ---- Envelope su un GainNode ----
// attack: salita al picco, release: discesa a 0
export function envelope(gain, time, attack, peak, release) {
  gain.gain.setValueAtTime(0.0001, time);
  gain.gain.linearRampToValueAtTime(peak, time + attack);
  gain.gain.setValueAtTime(peak, time + attack);
  gain.gain.linearRampToValueAtTime(0.0001, time + attack + release);
}

// Envelope "thud" per impatti: picco istantaneo + decadimento
export function thud(gain, time, peak, decay) {
  gain.gain.setValueAtTime(peak, time);
  gain.gain.exponentialRampToValueAtTime(0.0001, time + decay);
}

// ---- Sweep (rampa di frequenza o pan) ----
export function linearSweep(param, time, from, to, duration) {
  param.setValueAtTime(from, time);
  param.linearRampToValueAtTime(to, time + duration);
}

export function expSweep(param, time, from, to, duration) {
  param.setValueAtTime(Math.max(from, 0.0001), time);
  param.exponentialRampToValueAtTime(Math.max(to, 0.0001), time + duration);
}

// ---- WAV encoder (16-bit PCM) ----
export function audioBufferToWav(buffer) {
  const numChannels = buffer.numberOfChannels;
  const sampleRate = buffer.sampleRate;
  const length = buffer.length;
  const bytesPerSample = 2;
  const blockAlign = numChannels * bytesPerSample;
  const dataSize = length * blockAlign;
  const ab = new ArrayBuffer(44 + dataSize);
  const view = new DataView(ab);

  const writeStr = (off, s) => {
    for (let i = 0; i < s.length; i++) view.setUint8(off + i, s.charCodeAt(i));
  };

  writeStr(0, "RIFF");
  view.setUint32(4, 36 + dataSize, true);
  writeStr(8, "WAVE");
  writeStr(12, "fmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, numChannels, true);
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, sampleRate * blockAlign, true);
  view.setUint16(32, blockAlign, true);
  view.setUint16(34, 16, true);
  writeStr(36, "data");
  view.setUint32(40, dataSize, true);

  const channels = [];
  for (let i = 0; i < numChannels; i++) channels.push(buffer.getChannelData(i));
  let offset = 44;
  for (let i = 0; i < length; i++) {
    for (let ch = 0; ch < numChannels; ch++) {
      let s = Math.max(-1, Math.min(1, channels[ch][i]));
      view.setInt16(offset, s < 0 ? s * 0x8000 : s * 0x7fff, true);
      offset += 2;
    }
  }
  return Buffer.from(ab);
}

// ---- Render + save helper ----
export async function renderToWav(durationSec, scheduleFn) {
  const ctx = createOfflineContext(durationSec);
  scheduleFn(ctx);
  const rendered = await ctx.startRendering();
  const wav = audioBufferToWav(rendered);
  return { wav, duration: rendered.duration, sampleRate: rendered.sampleRate };
}