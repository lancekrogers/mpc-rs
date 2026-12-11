// Golden render cases for the effects: every Knob FX, Pad FX and Flex Beat effect at its
// defaults and at its extremes, parameter changes and on/off switches mid-render, tails after
// the input ends, the tempo-synced paths with the transport playing, and chains.

import type { Event } from "../golden/cases.mts";

export interface FxCase {
  name: string;
  frames: number;
  bpm?: number;
  /** Pad index -> term-mpc pad fields. */
  pads: Record<number, Record<string, unknown>>;
  events: Event[];
  /** Project effect settings merged over a new project's (knobFx params default to the type's). */
  fx?: { knobFx?: Record<string, unknown>; padFx?: Record<string, unknown>; flexBeat?: Record<string, unknown>; compressor?: Record<string, unknown> };
  /** Engine commands applied before the block starting at `frame` (a multiple of 256). */
  commands?: { frame: number; cmd: Record<string, unknown> }[];
  /** The transport plays from tick 0 at the case's tempo (tempo-synced effects follow it). */
  playing?: boolean;
  /** Must be bit-identical to the render without effects. */
  same?: boolean;
  /** Intended silence (the render must be all zeros). */
  silent?: boolean;
  /** Frames from here to the end must not be silent: the effect's tail after the input ends. */
  tailFrom?: number;
}

const hit = (frame: number, pad = 0, vel = 127): Event => ({ frame, pad, vel });

/** Kick, snare, hat, clap on pads 1-4; a sine on pad 5. */
const KIT = {
  0: { sample: "kick" },
  1: { sample: "snare" },
  2: { sample: "hihat" },
  3: { sample: "clap" },
  4: { sample: "sine" },
};

/** A hit every `step` frames cycling kick, hat, snare, hat, until `until`. */
function beat(until: number, step = 512): Event[] {
  const order = [0, 2, 1, 2];
  const out: Event[] = [];
  for (let f = 0, k = 0; f < until; f += step, k++) out.push(hit(f, order[k % 4], k % 4 === 0 ? 127 : 100));
  return out;
}

const slug = (name: string) => name.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_|_$/g, "");

export const KNOB_NAMES = [
  "Delay", "Diff Delay", "Tape Delay", "Sample Delay", "Reverb Small", "Reverb Medium", "Reverb Large", "Spring Reverb",
  "HP Filter", "LP Filter", "BP Filter", "Bus Compressor", "Limiter", "Pumper", "Transient", "Noise Gate",
  "Amp Sim", "Tube Drive", "Soft Clipper", "Ensemble", "Multi-Chorus", "Phaser", "Flanger", "Auto-Wah",
  "Auto-Pan", "Vintage Emulator", "Vinyl Emulator", "Tape Emulator",
];

/** Mix parameter index per effect (kept at its default in the extremes, so the dry signal stays in). */
const MIX: Record<string, number> = {
  Delay: 2, "Diff Delay": 2, "Tape Delay": 2, "Reverb Small": 2, "Reverb Medium": 2, "Reverb Large": 2, "Spring Reverb": 2,
  "Bus Compressor": 5, "Soft Clipper": 2, Ensemble: 2, "Multi-Chorus": 2, Phaser: 2, Flanger: 2, "Auto-Wah": 2, "Auto-Pan": 2,
};

/** Soft Clipper's Post Lvl at 0 is -inf dB: silence. Every parameter at 0 otherwise leaves the signal exactly as it was. */
const IDENTITY_AT_MIN = ["Sample Delay", "Pumper", "Noise Gate", "Ensemble", "Auto-Pan"];

const knobOn = (type: string, params?: number[]) => ({ knobFx: { on: true, type, ...(params ? { params } : {}), pads: Array(128).fill(true) } });

function knobCases(defaults: (name: string) => number[]): FxCase[] {
  const out: FxCase[] = [];
  for (const name of KNOB_NAMES) {
    // The gate needs quiet gaps to close in.
    const gate = name === "Noise Gate";
    const events = (n: number) => (gate ? [hit(0, 4, 9), hit(5000, 2)] : beat(n));
    const pads = gate ? { ...KIT, 4: { sample: "sine", loop: true } } : KIT;
    const n0 = gate ? 8192 : 4096;
    // Transient's defaults (Attack and Sustain 0 %) leave the signal as it was.
    out.push({ name: `knob_${slug(name)}_default`, frames: n0, bpm: 600, pads, events: events(n0), fx: knobOn(name), same: name === "Transient" });
    const d = defaults(name);
    const max = d.map((v, i) => (i === MIX[name] ? v : 1));
    const min = d.map((v, i) => (i === MIX[name] ? v : 0));
    // 250 ms of Sample Delay needs a longer render to be heard.
    const long = name === "Sample Delay" ? 12288 : gate ? 8192 : 3072;
    out.push({ name: `knob_${slug(name)}_max`, frames: long, bpm: 600, pads, events: events(long), fx: knobOn(name, max) });
    out.push({ name: `knob_${slug(name)}_min`, frames: 3072, bpm: 600, pads, events: events(3072), fx: knobOn(name, min), same: IDENTITY_AT_MIN.includes(name), silent: name === "Soft Clipper" });
  }
  return out;
}

const PAD_FX_NAMES = [
  "Half Speed", "Chorus", "Flanger", "Phaser", "Comb Filter", "LP Filter", "HP Filter", "BP Filter",
  "Ring Mod", "LoFi", "Color", "Granulator", "Beat Repeat", "Rev Stepper", "Delay", "Reverb",
];

const down = (frame: number, pad: number, pressure = 1) => ({ frame, cmd: { type: "padFx.down", pad, pressure } });
const upFx = (frame: number, pad: number) => ({ frame, cmd: { type: "padFx.up", pad } });

function padCases(): FxCase[] {
  const out: FxCase[] = [];
  PAD_FX_NAMES.forEach((name, i) => {
    out.push({
      name: `pad_${slug(name)}_default`,
      frames: 6144,
      bpm: 600,
      pads: KIT,
      events: beat(6144),
      commands: [down(512, i), upFx(4096, i)],
    });
    out.push({
      name: `pad_${slug(name)}_max`,
      // 250 ms of reverb pre-delay needs a longer render to be heard.
      frames: name === "Reverb" ? 12288 : 4096,
      bpm: 600,
      pads: KIT,
      events: beat(name === "Reverb" ? 12288 : 4096),
      fx: { padFx: { params: Array.from({ length: 16 }, (_, p) => (p === i ? [1, 1, 1] : [0.5, 0.5, 0.5])) } },
      commands: [down(0, i, 0.6)],
    });
  });
  // Color: every mode.
  for (let mode = 1; mode < 6; mode++) {
    out.push({
      name: `pad_color_mode_${mode}`,
      frames: 3072,
      bpm: 600,
      pads: KIT,
      events: beat(3072),
      fx: { padFx: { params: Array.from({ length: 16 }, (_, p) => (p === 10 ? [mode / 5, 0, 0] : [0.5, 0.5, 0.5])) } },
      commands: [down(0, 10)],
    });
  }
  out.push(
    {
      name: "pad_pressure_moves",
      frames: 6144,
      bpm: 600,
      pads: KIT,
      events: beat(6144),
      commands: [
        down(0, 5, 0.2),
        { frame: 1024, cmd: { type: "padFx.pressure", pad: 5, pressure: 0.9 } },
        { frame: 2048, cmd: { type: "padFx.pressure", pad: 5, pressure: 0 } },
        { frame: 3584, cmd: { type: "padFx.pressure", pad: 5, pressure: 0.7 } },
        upFx(5120, 5),
      ],
    },
    {
      name: "pad_param_change",
      frames: 6144,
      bpm: 600,
      pads: KIT,
      events: beat(6144),
      commands: [
        down(0, 1),
        { frame: 2048, cmd: { type: "padFx.param", pad: 1, index: 0, value: 1 } },
        { frame: 3072, cmd: { type: "padFx.param", pad: 1, index: 2, value: 0.9 } },
        down(4096, 9),
        { frame: 4608, cmd: { type: "padFx.param", pad: 9, index: 0, value: 1 } },
      ],
    },
    {
      name: "pad_latch",
      frames: 6144,
      bpm: 600,
      pads: KIT,
      events: beat(6144),
      commands: [
        { frame: 0, cmd: { type: "padFx.latch", on: true } },
        down(256, 3),
        upFx(1024, 3),
        down(2048, 8, 0.5),
        upFx(2304, 8),
        { frame: 3584, cmd: { type: "padFx.unlatch", pad: 3 } },
        { frame: 4608, cmd: { type: "padFx.latch", on: false } },
      ],
    },
    {
      name: "pad_five_at_once",
      frames: 6144,
      bpm: 600,
      pads: KIT,
      events: beat(6144),
      commands: [down(0, 1), down(512, 3), down(1024, 9), down(1536, 5, 0.5), down(2048, 10), upFx(3584, 10), upFx(4608, 1)],
    },
    {
      name: "pad_zero_pressure",
      frames: 3072,
      bpm: 600,
      pads: KIT,
      events: beat(3072),
      commands: [down(0, 2, 0), down(0, 12, 0)],
      same: true,
    },
    {
      name: "pad_delay_tail",
      frames: 8192,
      bpm: 600,
      pads: KIT,
      events: [hit(0, 1), hit(300, 0)],
      fx: { padFx: { params: Array.from({ length: 16 }, (_, p) => (p === 14 ? [6 / 16, 0.8, 0] : [0.5, 0.5, 0.5])) } },
      commands: [down(0, 14), upFx(1024, 14)],
      tailFrom: 6144,
    },
    {
      name: "pad_delay_modes",
      frames: 6144,
      bpm: 600,
      pads: KIT,
      events: [hit(0, 1), hit(100, 3)],
      fx: { padFx: { params: Array.from({ length: 16 }, (_, p) => (p === 14 ? [3 / 16, 0.7, 0.5] : [0.5, 0.5, 0.5])) } },
      commands: [down(0, 14), { frame: 2560, cmd: { type: "padFx.param", pad: 14, index: 2, value: 1 } }, upFx(3072, 14)],
      tailFrom: 4096,
    },
    {
      name: "pad_reverb_tail",
      frames: 12288,
      bpm: 600,
      pads: KIT,
      events: [hit(0, 1)],
      commands: [down(0, 15), upFx(2048, 15)],
      tailFrom: 8192,
    },
  );
  return out;
}

const flexPad = (frame: number, pad: number) => ({ frame, cmd: { type: "flex.pad", pad } });

function flexCases(): FxCase[] {
  const out: FxCase[] = [];
  const names = [
    "Chop 8ths", "Chop Shuffle", "Stutter 16th", "Stutter Build", "Baby Scratch", "Chirp Scratch", "Transform Scratch",
    "Tape Stop", "Spin Back", "Reverse Beats", "Reverse Bar", "Half Time", "Double Time", "Gate 16ths", "Gate Triplets",
  ];
  names.forEach((name, k) => {
    out.push({
      name: `flex_${slug(name)}`,
      frames: 11264,
      bpm: 1000,
      pads: KIT,
      events: beat(11264, 331),
      commands: [flexPad(1024, k + 1)],
    });
  });
  out.push(
    {
      name: "flex_loop_mix_half",
      frames: 9216,
      bpm: 1000,
      pads: KIT,
      events: beat(9216, 331),
      fx: { flexBeat: { mode: "loop", mix: 0.5 } },
      commands: [flexPad(512, 3), { frame: 6144, cmd: { type: "flex.mix", value: 1 } }, flexPad(7680, 0)],
    },
    {
      name: "flex_retrigger",
      frames: 8192,
      bpm: 1000,
      pads: KIT,
      events: beat(8192, 331),
      fx: { flexBeat: { mode: "loop" } },
      commands: [flexPad(0, 11), flexPad(3072, 9), { frame: 5120, cmd: { type: "flex.mode", mode: "oneshot" } }],
    },
    {
      name: "flex_quantize_playing",
      frames: 8192,
      bpm: 1000,
      playing: true,
      pads: KIT,
      events: beat(8192, 331),
      commands: [flexPad(1280, 3), flexPad(5376, 13)],
    },
    {
      name: "flex_mix_zero",
      frames: 4096,
      bpm: 1000,
      pads: KIT,
      events: beat(4096, 331),
      fx: { flexBeat: { mix: 0 } },
      commands: [flexPad(0, 3)],
      same: true,
    },
  );
  return out;
}

const comp = (frame: number, set: Record<string, unknown>) => ({ frame, cmd: { type: "comp.set", ...set } });

function compCases(): FxCase[] {
  const base = { pads: KIT, bpm: 600, frames: 4096, events: beat(4096) };
  return [
    { name: "comp_default_bypassed", ...base, same: true },
    { name: "comp_engaged_zero", ...base, fx: { compressor: { bypass: false } }, same: true },
    { name: "comp_amount", ...base, fx: { compressor: { bypass: false, amount: 0.6 } } },
    { name: "comp_full", ...base, fx: { compressor: { bypass: false, amount: 1, inBoost: 1, attack: 0, release: 1 } } },
    { name: "comp_fast", ...base, fx: { compressor: { bypass: false, amount: 0.8, attack: 1, release: 0 } } },
    { name: "comp_color", ...base, fx: { compressor: { bypass: false, color: true, amount: 0.4 } } },
    {
      name: "comp_switches",
      ...base,
      frames: 6144,
      events: beat(6144),
      commands: [comp(0, { bypass: false, amount: 0.7 }), comp(1536, { bypass: true }), comp(2560, { bypass: false, color: true }), comp(4096, { amount: 0.2, inBoost: 0.8 })],
    },
  ];
}

const knobCmd = (frame: number, cmd: Record<string, unknown>) => ({ frame, cmd: { ...cmd, type: `knobFx.${cmd.type}` } });

function busCases(): FxCase[] {
  return [
    {
      name: "knob_off_on_bypass",
      frames: 6144,
      bpm: 600,
      pads: KIT,
      events: beat(6144),
      fx: { knobFx: { type: "Reverb Medium", pads: Array(128).fill(true) } },
      commands: [
        knobCmd(0, { type: "on", on: true }),
        knobCmd(1536, { type: "on", on: false }),
        knobCmd(2560, { type: "on", on: true }),
        knobCmd(3584, { type: "bypass", bypass: true }),
        knobCmd(4608, { type: "bypass", bypass: false }),
      ],
    },
    {
      name: "knob_pad_mask",
      frames: 6144,
      bpm: 600,
      pads: KIT,
      events: beat(6144, 256),
      fx: { knobFx: { on: true, type: "Delay" } },
      commands: [knobCmd(0, { type: "pad", pad: 1, on: true }), knobCmd(2048, { type: "pad", pad: 2 }), knobCmd(3072, { type: "all", on: true }), knobCmd(4096, { type: "all", on: false })],
    },
    {
      name: "knob_unrouted",
      frames: 3072,
      bpm: 600,
      pads: KIT,
      events: beat(3072),
      fx: { knobFx: { on: true, type: "Reverb Large", pads: [false, false, false, false, true] } },
      same: true,
    },
    {
      name: "knob_mix_zero",
      frames: 3072,
      bpm: 600,
      pads: KIT,
      events: beat(3072),
      fx: { knobFx: { on: true, type: "Ensemble", pads: Array(128).fill(true) } },
      commands: [knobCmd(0, { type: "param", index: 2, value: 0 })],
      same: true,
    },
    {
      name: "knob_param_moves",
      frames: 6144,
      bpm: 600,
      pads: KIT,
      events: beat(6144),
      fx: knobOn("Delay"),
      commands: [knobCmd(1024, { type: "param", index: 3, value: 0 }), knobCmd(1024, { type: "param", index: 0, value: 0.2 }), knobCmd(3072, { type: "param", index: 0, value: 0.05 }), knobCmd(4096, { type: "param", index: 1, value: 0.9 })],
    },
    {
      name: "knob_filter_sweep",
      frames: 4096,
      bpm: 600,
      pads: KIT,
      events: beat(4096),
      fx: knobOn("LP Filter"),
      commands: [0, 512, 1024, 1536, 2048, 2560, 3072, 3584].map((f, k) => knobCmd(f, { type: "param", index: 0, value: 0.1 + k * 0.1 })),
    },
    {
      name: "knob_load_mid_render",
      frames: 4096,
      bpm: 600,
      pads: KIT,
      events: beat(4096),
      fx: knobOn("Delay"),
      commands: [knobCmd(1536, { type: "load", name: "Flanger" }), knobCmd(2560, { type: "param", index: 3, value: 1 })],
    },
    {
      name: "knob_delay_tail",
      frames: 9216,
      bpm: 600,
      pads: KIT,
      events: [hit(0, 1)],
      fx: knobOn("Tape Delay"),
      tailFrom: 6144,
    },
    {
      name: "knob_reverb_freeze",
      frames: 9216,
      bpm: 600,
      pads: KIT,
      events: [hit(0, 3)],
      fx: knobOn("Reverb Small", [0, 1, 1, 0.8, 0.6, 0]),
      tailFrom: 6144,
    },
    {
      name: "knob_spring_tail",
      frames: 9216,
      bpm: 600,
      pads: KIT,
      events: [hit(0, 1)],
      fx: knobOn("Spring Reverb"),
      tailFrom: 6144,
    },
  ];
}

function syncedCases(): FxCase[] {
  return [
    { name: "sync_pumper_playing", frames: 6144, bpm: 300, playing: true, pads: KIT, events: beat(6144), fx: knobOn("Pumper") },
    {
      name: "sync_pad_phaser_playing",
      frames: 4096,
      bpm: 300,
      playing: true,
      pads: KIT,
      events: beat(4096),
      commands: [down(0, 3), down(0, 4), down(0, 5, 0.5)],
    },
  ];
}

function chainCases(): FxCase[] {
  return [
    {
      name: "chain_all",
      frames: 8192,
      bpm: 600,
      pads: KIT,
      events: beat(8192),
      fx: {
        knobFx: { on: true, type: "Reverb Large", pads: [true, true, false, false, true] },
        compressor: { bypass: false, amount: 0.5, color: true },
        flexBeat: { mode: "loop", mix: 0.8 },
      },
      commands: [down(512, 1), down(1024, 9, 0.7), upFx(4096, 1), flexPad(2048, 2), flexPad(6144, 0)],
    },
    {
      name: "chain_delay_into_comp",
      frames: 6144,
      bpm: 600,
      pads: { ...KIT, 4: { sample: "sine", loop: true, noteOn: true } },
      events: [...beat(2048), hit(0, 4, 90), { frame: 2000, pad: 4, up: true }],
      fx: { knobFx: { on: true, type: "Diff Delay", pads: Array(128).fill(true) }, compressor: { bypass: false, amount: 1, inBoost: 0.5 } },
      commands: [down(0, 14, 0.8), upFx(2048, 14), down(2048, 12)],
      tailFrom: 4608,
    },
  ];
}

/** Which parameter slots an effect has (null slots are left alone). */
export type Slots = (effect: string | number) => boolean[];

/** Each effect running while every parameter moves, through bypass and off/on, into its tail. */
function liveCases(slots: Slots): FxCase[] {
  const out: FxCase[] = [];
  const moves = (frame: number, value: number, has: boolean[], cmd: (index: number) => Record<string, unknown>) =>
    has.flatMap((h, index) => (h ? [{ frame, cmd: { ...cmd(index), value: index % 2 ? 1 - value : value } }] : []));
  for (const name of KNOB_NAMES) {
    const has = slots(name);
    const param = (index: number) => ({ type: "knobFx.param", index });
    out.push({
      name: `knob_${slug(name)}_live`,
      frames: 6144,
      bpm: 600,
      playing: true,
      pads: KIT,
      events: beat(3584, 256),
      fx: knobOn(name),
      commands: [
        ...moves(768, 0.8, has, param),
        knobCmd(1536, { type: "bypass", bypass: true }),
        knobCmd(2048, { type: "bypass", bypass: false }),
        knobCmd(2560, { type: "on", on: false }),
        knobCmd(3072, { type: "on", on: true }),
        ...moves(3328, 0.3, has, param),
      ],
    });
  }
  PAD_FX_NAMES.forEach((name, pad) => {
    const has = slots(pad);
    const param = (index: number) => ({ type: "padFx.param", pad, index });
    out.push({
      name: `pad_${slug(name)}_live`,
      frames: 6144,
      bpm: 600,
      playing: true,
      pads: KIT,
      events: beat(4352, 256),
      commands: [
        down(0, pad, 0.8),
        ...moves(1024, 0.85, has, param),
        { frame: 1792, cmd: { type: "padFx.pressure", pad, pressure: 0.4 } },
        upFx(2560, pad),
        down(3072, pad),
        ...moves(3584, 0.2, has, param),
        upFx(4096, pad),
      ],
    });
  });
  return out;
}

export function fxCases(knobDefaults: (name: string) => number[], slots: Slots): FxCase[] {
  return [
    ...knobCases(knobDefaults),
    ...padCases(),
    ...flexCases(),
    ...compCases(),
    ...busCases(),
    ...syncedCases(),
    ...chainCases(),
    ...liveCases(slots),
  ];
}
