// Golden render cases: each pad parameter alone on a synthetic sample, voice
// rules across pads, the master stage, and Basic Kit hits.

import { readFileSync } from "node:fs";

export type Event = { frame: number; pad: number; vel?: number; up?: boolean };

export interface Case {
  name: string;
  frames: number;
  bpm?: number;
  kitVolumeDb?: number;
  mainVolume?: number;
  /** Pad index -> term-mpc pad fields. */
  pads: Record<number, Record<string, unknown>>;
  events: Event[];
  /** Pad parameter changes applied before the block starting at `frame` (a multiple of 256). */
  changes?: { frame: number; pad: number; set: Record<string, unknown> }[];
  /** Intended silence: skips the non-silence check. */
  silent?: boolean;
}

const KIT_PROJECT = JSON.parse(readFileSync(new URL("../../kits/basic/project.json", import.meta.url), "utf8"));

export const SR = 44100;
const LEN = 3072;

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

export interface Stereo {
  l: Float32Array;
  r: Float32Array;
}

/** Synthetic samples, written to the fixtures so the Rust side reads the same floats. */
export function syntheticSamples(): Record<string, Stereo> {
  const click = { l: new Float32Array(256), r: new Float32Array(256) };
  click.l[0] = 0.9;
  click.r[0] = 0.7;
  click.l[1] = -0.3;
  click.r[1] = -0.2;
  const sine = { l: new Float32Array(LEN), r: new Float32Array(LEN) };
  for (let i = 0; i < LEN; i++) {
    sine.l[i] = 0.5 * Math.sin((2 * Math.PI * 440 * i) / SR);
    sine.r[i] = 0.4 * Math.sin((2 * Math.PI * 550 * i) / SR);
  }
  const noise = { l: new Float32Array(LEN), r: new Float32Array(LEN) };
  const rl = mulberry32(12345);
  const rr = mulberry32(67890);
  for (let i = 0; i < LEN; i++) {
    noise.l[i] = rl() - 0.5;
    noise.r[i] = rr() - 0.5;
  }
  return { click, sine, noise };
}

export const KIT_SAMPLES: Record<string, string> = {
  kick: "kits/basic/samples/kick.wav",
  snare: "kits/basic/samples/snare.wav",
  hihat: "kits/basic/samples/hihat.wav",
  clap: "kits/basic/samples/clap.wav",
  tick: "kits/basic/samples/tick.wav",
};

const hit = (frame: number, pad = 0, vel = 127): Event => ({ frame, pad, vel });
const up = (frame: number, pad = 0): Event => ({ frame, pad, up: true });
const one = (name: string, pad: Record<string, unknown>, frames = 3584, events: Event[] = [hit(0)]): Case => ({
  name,
  frames,
  pads: { 0: { sample: "sine", ...pad } },
  events,
});
const noisy = (name: string, pad: Record<string, unknown>, events: Event[] = [hit(0)]): Case => ({
  name,
  frames: 3584,
  pads: { 0: { sample: "noise", ...pad } },
  events,
});

const FILTERS = ["classic", "lpf2", "lpf4", "hpf2", "hpf4", "bpf2", "bpf4"];

export const CASES: Case[] = [
  one("sine_default", {}),
  one("velocity_64", {}, 3584, [hit(0, 0, 64)]),
  one("vel_sens_64", { velSens: 64 }, 3584, [hit(0, 0, 40)]),
  one("volume_minus_9db", { volumeDb: -9 }),
  { ...one("volume_neg_inf", { volumeDb: "-inf" }), silent: true },
  one("pan_left", { pan: -50 }),
  one("pan_right_25", { pan: 25 }),
  one("tune_semi_up_7", { semi: 7 }),
  one("tune_semi_down_fine", { semi: -3, fine: -45 }),
  one("start_end_window", { start: 0.2, end: 0.6 }),
  one("reverse", { reverse: true }),
  one("reverse_window", { reverse: true, start: 0.1, end: 0.7 }),
  one("loop_point", { loop: true, loopLock: false, loopPoint: 0.5, end: 0.8 }, 6144),
  one("loop_lock", { loop: true, start: 0.25, end: 0.75 }, 6144),
  one("loop_reverse", { loop: true, loopLock: false, loopPoint: 0.3, reverse: true }, 6144),
  one("loop_lock_ignores_loop_point", { loop: true, loopPoint: 0.6, start: 0.1, end: 0.7 }, 6144),
  one("loop_retrigger_stops", { loop: true }, 6144, [hit(0), hit(3000)]),
  one("note_on_release", { noteOn: true, ampDecay: 50 }, 3584, [hit(0), up(1500)]),
  one("note_on_loop_release", { noteOn: true, loop: true, ampDecay: 45 }, 6144, [hit(0), up(4000)]),
  one("amp_attack", { ampAttack: 50 }),
  one("amp_decay_from_start", { ampDecay: 50, ampDecayFrom: "start" }),
  one("amp_decay_from_end", { ampDecay: 55 }),
  one("amp_decay_loop_from_end", { ampDecay: 55, loop: true }, 6144),
  one("offset", { offset: 0.05 }, 4608),
  { ...one("offset_slow_bpm", { offset: 0.03 }, 4608), bpm: 70 },
  ...FILTERS.map((t) => noisy(`filter_${t}`, { filterType: t, cutoff: 70, reso: 90 })),
  noisy("filter_cutoff_low_reso_0", { filterType: "lpf2", cutoff: 30, reso: 0 }),
  noisy("filter_env_from_start", {
    filterType: "lpf2",
    cutoff: 20,
    reso: 60,
    fenvDepth: 90,
    fenvAttack: 40,
    fenvDecay: 55,
    fenvDecayFrom: "start",
  }),
  noisy("filter_env_from_end", { filterType: "lpf4", cutoff: 25, reso: 40, fenvDepth: 80, fenvDecay: 60 }),
  noisy("filter_env_note_on", { filterType: "bpf2", cutoff: 30, reso: 70, fenvDepth: 70, fenvAttack: 45, fenvDecay: 50, noteOn: true }, [
    hit(0),
    up(1800),
  ]),
  one("warp_stretch_150", { warp: 150 }, 5120),
  one("warp_stretch_60_reverse", { warp: 60, reverse: true }),
  one("warp_pitch_75", { warp: 75, warpMode: "pitch" }, 4608),
  one("warp_seq_stretch", { warp: "seq", beats: 0.25 }, 6144),
  { ...one("warp_seq_pitch", { warp: "seq", warpMode: "pitch", beats: 0.125 }, 3584), bpm: 90 },
  one("poly_overlap", {}, 3584, [hit(0), hit(700, 0, 90)]),
  one("mono_retrigger", { poly: "mono" }, 3584, [hit(0), hit(700, 0, 90)]),
  {
    name: "mute_group",
    frames: 3584,
    pads: { 0: { sample: "sine", muteGroup: 1 }, 1: { sample: "noise", muteGroup: 1 }, 2: { sample: "click", muteGroup: 2 } },
    events: [hit(0, 0), hit(900, 2), hit(1200, 1)],
  },
  {
    name: "pad_link",
    frames: 3584,
    pads: { 0: { sample: "sine", padLink: 4 }, 3: { sample: "noise", volumeDb: -12, padLink: 1 } },
    events: [hit(0, 0, 100)],
  },
  {
    name: "pad_mute",
    frames: 3584,
    pads: { 0: { sample: "sine", mute: true }, 1: { sample: "noise", volumeDb: -6 } },
    events: [hit(0, 0), hit(0, 1), hit(500, 0)],
  },
  {
    name: "voice_pool_burst_48",
    frames: 2048,
    pads: { 0: { sample: "sine", volumeDb: -30 } },
    events: Array.from({ length: 48 }, (_, i) => hit(i * 2, 0, 50 + i)),
  },
  {
    name: "params_change_mid_voice",
    frames: 3584,
    pads: { 0: { sample: "noise", filterType: "lpf2", cutoff: 90, reso: 40 } },
    events: [hit(0, 0)],
    changes: [
      { frame: 768, pad: 0, set: { volumeDb: -8, pan: 35 } },
      { frame: 1536, pad: 0, set: { cutoff: 40 } },
      { frame: 2304, pad: 0, set: { filterType: "hpf2", pan: -20 } },
    ],
  },
  {
    name: "voice_steal_40",
    frames: 3584,
    pads: { 0: { sample: "sine", volumeDb: -30 } },
    events: Array.from({ length: 40 }, (_, i) => hit(i * 37, 0, 60 + i)),
  },
  { ...one("kit_volume_minus_6", {}), kitVolumeDb: -6 },
  { ...one("main_volume_half", {}), mainVolume: 0.5 },
  {
    name: "limiter_overs",
    frames: 4096,
    pads: { 0: { sample: "sine", volumeDb: 6 }, 1: { sample: "noise", volumeDb: 6 } },
    events: [hit(0, 0), hit(300, 1), hit(600, 0), hit(900, 1)],
  },
  {
    name: "clamp_overs",
    frames: 2048,
    pads: { 0: { sample: "sine", volumeDb: 6 } },
    events: Array.from({ length: 12 }, () => hit(256, 0)),
  },
  {
    name: "kit_bank_a_first_eight",
    frames: 8192,
    pads: kitPads(0, 8),
    events: [0, 1, 2, 3, 4, 5, 6, 7].map((p) => hit(p * 1000, p, 70 + p * 7)),
  },
  {
    name: "kit_bank_a_last_eight",
    frames: 8192,
    pads: kitPads(8, 16),
    events: [8, 9, 10, 11, 12, 13, 14, 15].map((p) => hit((p - 8) * 1000 + 13, p, 127 - (p - 8) * 9)),
  },
];

/** The Basic Kit's pads as written in its project.json. */
function kitPads(from: number, to: number): Record<number, Record<string, unknown>> {
  return Object.fromEntries(KIT_PROJECT.pads.slice(from, to).map((p: Record<string, unknown>, i: number) => [from + i, p]));
}
