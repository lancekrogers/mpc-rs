// Inputs for the chop goldens: synthetic samples, and render cases for slice playback,
// 16 Levels and Full Level.

export const SR = 44100;

export interface Stereo {
  l: Float32Array;
  r: Float32Array;
}

/** A hit or release. `live` goes through the engine's padDown/padUp commands at a block start
 *  (Full Level applies); otherwise it comes from the sequencer at its exact frame. */
export type Event = { frame: number; pad: number; vel?: number; slice?: number; up?: boolean; live?: boolean };

export interface Case {
  name: string;
  frames: number;
  bpm?: number;
  fullLevel?: boolean;
  sixteenLevels?: { on: boolean; type: "velocity" | "filter" | "tune"; pad: number };
  pads: Record<number, Record<string, unknown>>;
  events: Event[];
  /** The render equals the same case without slices, Full Level and 16 Levels. */
  samePlain?: boolean;
  silent?: boolean;
}

function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Deterministic noise, as term-mpc's chop tests make it. */
function lcg(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32 - 0.5;
  };
}

/** A -70 dB noise floor with a decaying noise burst at each position (frames). */
function clicks(frames: number, at: number[], amps: number[], seed: number): Stereo {
  const l = new Float32Array(frames);
  const rand = lcg(seed);
  for (let i = 0; i < frames; i++) l[i] = rand() * 0.0006;
  at.forEach((pos, k) => {
    const len = Math.round(0.03 * SR);
    for (let i = 0; i < len && pos + i < frames; i++) l[pos + i] += (amps[k] ?? 0.8) * rand() * 2 * Math.exp(-i / (0.006 * SR));
  });
  return { l, r: l.slice() };
}

const ms = (x: number) => Math.round((x * SR) / 1000);

/** Noise swells rising a steady number of dB per 64-frame hop, so the rise an onset needs
 *  depends on exactly how far back the detector looks. */
function ramps(slopes: number[]): Stereo {
  const l = new Float32Array(SR);
  const rand = mulberry32(99);
  let at = ms(60);
  for (const slope of slopes) {
    const len = 48 * 64;
    for (let i = 0; i < len && at + i < SR; i++) l[at + i] = 0.9 * Math.pow(10, (-70 + (slope * i) / 64) / 20) * (rand() - 0.5);
    at += len + ms(90);
  }
  return { l, r: l.slice() };
}

export function syntheticSamples(): Record<string, Stereo> {
  const n = 4096;
  const steps = { l: new Float32Array(n), r: new Float32Array(n) };
  for (let i = 0; i < n; i++) {
    steps.l[i] = 0.1 * (1 + Math.floor((i * 4) / n)) * Math.sin((2 * Math.PI * 330 * i) / SR);
    steps.r[i] = 0.05 * (1 + Math.floor((i * 8) / n)) * Math.sin((2 * Math.PI * 523 * i) / SR);
  }
  const noise = { l: new Float32Array(2048), r: new Float32Array(2048) };
  const a = mulberry32(4242);
  const b = mulberry32(2424);
  for (let i = 0; i < 2048; i++) {
    noise.l[i] = 0.6 * (a() - 0.5);
    noise.r[i] = 0.6 * (b() - 0.5);
  }
  const swell = { l: new Float32Array(SR / 2), r: new Float32Array(SR / 2) };
  for (let i = 0; i < swell.l.length; i++) {
    swell.l[i] = (0.6 * i) / swell.l.length * Math.sin((2 * Math.PI * 220 * i) / SR);
    swell.r[i] = swell.l[i];
  }
  return {
    steps,
    noise,
    swell,
    clicks8: clicks(SR, [0, 110, 260, 330, 480, 600, 760, 900].map(ms), [0.9, 0.5, 0.7, 0.3, 0.8, 0.6, 0.4, 0.9], 7),
    clicks30: clicks(SR, Array.from({ length: 30 }, (_, i) => ms(20 + i * 32)), Array.from({ length: 30 }, (_, i) => (i % 3 ? 0.25 : 0.9) * (1 - i / 60)), 11),
    clicksMany: clicks(SR, Array.from({ length: 18 }, (_, i) => ms(20 + i * 55)), Array.from({ length: 18 }, (_, i) => 0.3 + 0.6 * ((i * 7) % 18) / 18), 5),
    clicksFade: clicks(SR, Array.from({ length: 10 }, (_, i) => ms(50 + i * 90)), Array.from({ length: 10 }, (_, i) => 0.9 * Math.pow(0.5, i)), 3),
    silence: { l: new Float32Array(SR / 4), r: new Float32Array(SR / 4) },
    ramps: ramps([0.8, 0.95, 1.05, 1.2, 1.4, 1.7]),
  };
}

/** Samples that only feed the chop detector; mono, so stored once. */
export const MONO = new Set(["ramps", "clicks8", "clicks30", "clicksMany", "clicksFade", "silence", "swell"]);

const R4 = [0, 0.25, 0.5, 0.75];
const R8 = [0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875];
const chop = (points: number[], type = "manual") => ({ on: true, type, threshold: 50, points });
const seqHit = (frame: number, pad = 0, vel = 127, slice?: number): Event => ({ frame, pad, vel, ...(slice === undefined ? {} : { slice }) });
const live = (frame: number, pad = 0, vel = 127, slice?: number): Event => ({ ...seqHit(frame, pad, vel, slice), live: true });
const up = (frame: number, pad = 0, isLive = false): Event => ({ frame, pad, up: true, ...(isLive ? { live: true } : {}) });

/** Pads that must not matter under 16 Levels: their own sound and settings differ from the source. */
const decoys = (n: number) =>
  Object.fromEntries(
    Array.from({ length: n }, (_, i) => [i, { sample: "noise", pan: 40, semi: 5, volumeDb: 3, cutoff: 20, filterType: "hpf4", noteOn: i % 2 === 0 }]),
  );
const sixteen = (type: "velocity" | "filter" | "tune", pad = 3) => ({ on: true, type, pad });
const everyPad = (step: number, isLive: boolean, vel = 100) =>
  Array.from({ length: 16 }, (_, k) => (isLive ? live(k * step, k, vel) : seqHit(k * step + 37, k, vel)));

const source = { sample: "steps", start: 0.05, end: 0.6, volumeDb: -3, pan: -10, velSens: 100, ampDecay: 40, ampDecayFrom: "end" };

const FULL: Case[] = [
  { name: "slice_regions4_each", frames: 12288, pads: { 0: { sample: "steps", chop: chop(R4, "regions4") } }, events: [0, 1, 2, 3].map((k) => seqHit(k * 2600 + 11 * k, 0, 127, k)) },
  {
    name: "slice_window_tune_volume",
    frames: 8192,
    pads: { 0: { sample: "steps", start: 0.25, end: 0.9, semi: 7, fine: -15, volumeDb: -6, chop: chop([0, 0.3, 0.55, 0.8]) } },
    events: [seqHit(5, 0, 100, 1), seqHit(3000, 0, 90, 3)],
  },
  { name: "slice_past_list_plays_whole", frames: 10240, pads: { 0: { sample: "steps", chop: chop([0, 0.5]) } }, events: [seqHit(0, 0, 127, 5)], samePlain: true },
  { name: "slice_reverse", frames: 6144, pads: { 0: { sample: "steps", reverse: true, chop: chop(R8, "regions8") } }, events: [seqHit(0, 0, 127, 2), seqHit(2000, 0, 127, 7)] },
  {
    name: "slice_loop_note_on",
    frames: 12288,
    pads: { 0: { sample: "steps", loop: true, loopLock: false, loopPoint: 0.1, noteOn: true, ampDecay: 30, chop: chop([0, 0.2, 0.6]) } },
    events: [seqHit(0, 0, 127, 1), up(9000)],
  },
  {
    name: "slice_loop_point_inside",
    frames: 12288,
    pads: { 0: { sample: "steps", loop: true, loopLock: false, loopPoint: 0.4, noteOn: true, chop: chop([0, 0.2, 0.6]) } },
    events: [seqHit(0, 0, 127, 1), up(10000)],
  },
  {
    name: "slice_loop_inside_stretch",
    frames: 12288,
    pads: { 0: { sample: "steps", loop: true, loopLock: false, loopPoint: 0.4, noteOn: true, warp: 130, chop: chop([0, 0.2, 0.6]) } },
    events: [seqHit(0, 0, 127, 1), up(10000)],
  },
  { name: "slice_warp_stretch", frames: 12288, pads: { 0: { sample: "steps", warp: 150, chop: chop(R4, "regions4") } }, events: [seqHit(0, 0, 127, 1), seqHit(5000, 0, 127, 3)] },
  { name: "slice_warp_pitch", frames: 10240, pads: { 0: { sample: "steps", warp: 80, warpMode: "pitch", chop: chop(R4, "regions4") } }, events: [seqHit(0, 0, 127, 2)] },
  { name: "slice_warp_seq", frames: 12288, bpm: 100, pads: { 0: { sample: "steps", warp: "seq", beats: 0.5, chop: chop(R8, "regions8") } }, events: [seqHit(0, 0, 127, 0), seqHit(4000, 0, 127, 6)] },
  {
    name: "slice_filter_env_mono",
    frames: 8192,
    pads: { 0: { sample: "noise", poly: "mono", filterType: "lpf4", cutoff: 50, reso: 70, fenvDepth: 60, fenvDecay: 40, ampDecay: 50, chop: chop([0, 0.4, 0.7]) } },
    events: [seqHit(0, 0, 127, 0), seqHit(700, 0, 127, 2), seqHit(1500, 0, 127, 1)],
  },
  {
    name: "slice_live_and_offset",
    frames: 8192,
    pads: { 0: { sample: "steps", offset: 0.01, chop: chop(R4, "regions4") } },
    events: [live(0, 0, 127, 3), live(2560, 0, 64, 1)],
  },
  {
    name: "sixteen_velocity",
    frames: 16384,
    sixteenLevels: sixteen("velocity"),
    pads: { ...decoys(16), 3: { ...source, sample: "steps" } },
    events: everyPad(1000, false),
  },
  { name: "sixteen_velocity_live", frames: 16384, sixteenLevels: sixteen("velocity", 12), pads: { ...decoys(16), 12: source }, events: everyPad(1024, true, 30) },
  { name: "sixteen_tune", frames: 20480, sixteenLevels: sixteen("tune"), pads: { ...decoys(16), 3: { ...source, semi: -2 } }, events: everyPad(1200, false) },
  { name: "sixteen_filter_off", frames: 16384, sixteenLevels: sixteen("filter"), pads: { ...decoys(16), 3: { ...source, sample: "noise", cutoff: 70 } }, events: everyPad(1000, false) },
  {
    name: "sixteen_filter_typed_env",
    frames: 16384,
    sixteenLevels: sixteen("filter"),
    pads: { ...decoys(16), 3: { ...source, sample: "noise", filterType: "hpf2", cutoff: 40, reso: 60, fenvDepth: 30, fenvDecay: 50 } },
    events: everyPad(1000, false),
  },
  {
    name: "sixteen_slices_from_source",
    frames: 12288,
    sixteenLevels: sixteen("tune", 0),
    pads: { 0: { sample: "steps", chop: chop(R8, "regions8") }, 5: { sample: "noise", chop: chop([0, 0.9]) } },
    events: [seqHit(0, 5, 127, 2), seqHit(3000, 9, 127, 6), seqHit(6000, 1, 127, 7)],
  },
  {
    name: "sixteen_note_on_release",
    frames: 16384,
    sixteenLevels: sixteen("velocity", 0),
    pads: { 0: { sample: "steps", noteOn: true, loop: true, ampDecay: 20 }, 7: { sample: "noise", noteOn: false } },
    events: [live(0, 7), up(4096, 7, true), seqHit(6000, 9), up(9000, 9)],
  },
  { name: "sixteen_own_mute", frames: 8192, sixteenLevels: sixteen("velocity", 0), pads: { 0: { sample: "steps" }, 2: { sample: "noise", mute: true } }, events: [seqHit(0, 2), seqHit(3000, 4)] },
  {
    name: "sixteen_link",
    frames: 10240,
    sixteenLevels: sixteen("tune", 0),
    pads: { 0: { sample: "steps", padLink: 3 }, 1: { sample: "noise", padLink: 6 } },
    events: [seqHit(0, 1, 90), seqHit(5000, 0, 90)],
  },
  { name: "sixteen_mute_group", frames: 8192, sixteenLevels: sixteen("tune", 0), pads: { 0: { sample: "steps", muteGroup: 2 }, 1: { sample: "noise" } }, events: [seqHit(0, 0), seqHit(1500, 1), seqHit(3000, 5)] },
  {
    name: "sixteen_warp_stretch",
    frames: 16384,
    sixteenLevels: sixteen("velocity", 2),
    pads: { 2: { sample: "steps", warp: 140 }, 6: { sample: "steps", warp: 60 } },
    events: [seqHit(0, 6), seqHit(7000, 15)],
  },
  {
    name: "sixteen_loop_toggle",
    frames: 12288,
    sixteenLevels: sixteen("velocity", 0),
    pads: { 0: { sample: "steps", loop: true } },
    events: [seqHit(0, 3), seqHit(3000, 3), seqHit(4000, 4), seqHit(5000, 3)],
  },
  { name: "full_level_live", frames: 8192, fullLevel: true, pads: { 0: { sample: "steps" } }, events: [live(0, 0, 10), live(3072, 0, 64)] },
  { name: "full_level_sequenced", frames: 8192, fullLevel: true, pads: { 0: { sample: "steps" } }, events: [seqHit(0, 0, 10), seqHit(3000, 0, 64)], samePlain: true },
  { name: "full_level_sixteen_velocity", frames: 16384, fullLevel: true, sixteenLevels: sixteen("velocity", 0), pads: { 0: { sample: "steps" } }, events: everyPad(1024, true, 20) },
  { name: "full_level_link_live", frames: 8192, fullLevel: true, pads: { 0: { sample: "steps", padLink: 2 }, 1: { sample: "noise" } }, events: [live(0, 0, 15)] },
];

/** Half length keeps the fixtures small; live hits stay on block starts. */
export const CASES: Case[] = FULL.map((c) => ({ ...c, frames: c.frames / 2, events: c.events.map((e) => ({ ...e, frame: Math.floor(e.frame / 2) })) }));
