// Sequencer golden cases: offline renders of stored sequences, and scripted sessions on
// term-mpc's engine (commands applied before 256-frame blocks).

export type Cmd = { type: string; [key: string]: unknown };
export type Note = { tick: number; pad: number; vel: number; dur: number; slice?: number };

export interface SessionCase {
  name: string;
  /** Pad index -> term-mpc pad fields (sample is a library id). */
  pads: Record<number, Record<string, unknown>>;
  /** Project fields set on top of term-mpc's new project. */
  project?: Record<string, unknown>;
  /** Sequence index -> fields. */
  sequences?: Record<number, { bars?: number; bpm?: number; events?: Note[]; automation?: object[] }>;
  /** Offline: renderOffline of this sequence. Otherwise a session of `blocks` blocks. */
  offline?: number;
  blocks?: number;
  /** Commands applied before block `at`, in order. */
  steps?: { at: number; cmd: Cmd }[];
}

export const LIBRARY: Record<string, string> = {
  click: "fixtures/golden/samples/click.f32",
  sine: "fixtures/golden/samples/sine.f32",
  noise: "fixtures/golden/samples/noise.f32",
  kick: "kits/basic/samples/kick.wav",
  snare: "kits/basic/samples/snare.wav",
  hihat: "kits/basic/samples/hihat.wav",
  clap: "kits/basic/samples/clap.wav",
};

/** Short synthetic sounds keep the renders sparse (silent runs are not stored). */
const PADS = {
  0: { sample: "click" },
  1: { sample: "click", semi: -12, pan: -50 },
  2: { sample: "noise", end: 0.2 },
  3: { sample: "click", pan: 60, volumeDb: -4 },
  4: { sample: "sine", noteOn: true, loop: true, ampDecay: 20 },
  5: { sample: "noise", end: 0.1, reverse: true, pan: -40 },
};

const KIT = {
  1: { sample: "kick" },
  2: { sample: "snare" },
  3: { sample: "hihat" },
  5: { sample: "clap", pan: -40 },
};

const n = (tick: number, pad = 0, vel = 100, dur = 240): Note => ({ tick, pad, vel, dur });
const at = (block: number, type: string, fields: Record<string, unknown> = {}) => ({ at: block, cmd: { type, ...fields } });
const down = (block: number, pad: number, vel = 100) => at(block, "padDown", { pad, vel });
const up = (block: number, pad: number) => at(block, "padUp", { pad });

/** 2/4 at 300 BPM: a 1920-tick bar is 17640 frames, just under 69 blocks. */
const SHORT = { bpm: 300, timeSig: [2, 4] };

function grid(step: number, len: number, pads: number[], vel = (i: number) => 60 + ((i * 37) % 68)): Note[] {
  const out: Note[] = [];
  for (let t = 0, i = 0; t < len; t += step, i++) out.push(n(t, pads[i % pads.length], vel(i)));
  return out;
}

export const CASES: SessionCase[] = [
  {
    name: "off_one_hit",
    pads: PADS,
    project: { bpm: 240 },
    sequences: { 0: { bars: 1, events: [n(0, 1, 127)] } },
    offline: 0,
  },
  {
    name: "off_grid_kit",
    pads: KIT,
    project: { bpm: 280, timeSig: [2, 4] },
    sequences: { 0: { bars: 1, events: grid(240, 1920, [1, 3, 2, 3, 5]) } },
    offline: 0,
  },
  {
    name: "off_three_four_decimal",
    pads: PADS,
    project: { bpm: 193.5, timeSig: [3, 4] },
    sequences: { 0: { bars: 1, events: [...grid(240, 2880, [0]), n(17, 1), n(1441, 2), n(2879, 3)] } },
    offline: 0,
  },
  {
    name: "off_seq_bpm_warp_offset",
    pads: { ...PADS, 6: { sample: "sine", warp: "seq", beats: 1 }, 7: { sample: "click", offset: 40 } },
    project: { bpm: 90, bpmMode: "seq" },
    sequences: { 1: { bars: 1, bpm: 247.25, events: [n(0, 6), n(960, 7), n(1920, 6, 80), n(2400, 1), n(2880, 7)] } },
    offline: 1,
  },
  {
    name: "off_rt_swing",
    pads: PADS,
    project: { bpm: 260, rtSwing: 66 },
    sequences: { 0: { bars: 1, events: [...grid(240, 3840, [0, 3]), n(100, 1), n(359, 2), n(3700, 5)] } },
    offline: 0,
  },
  {
    name: "off_rt_swing_triplet_q",
    pads: PADS,
    project: { bpm: 260, rtSwing: 70, q: "1/8T" },
    sequences: { 0: { bars: 1, events: grid(320, 3840, [0, 3, 2]) } },
    offline: 0,
  },
  {
    name: "off_note_on_durations",
    pads: PADS,
    project: { bpm: 250 },
    sequences: { 0: { bars: 1, events: [n(0, 4, 100, 30), n(480, 4, 90, 700), n(1440, 4, 120, 1), n(2400, 4, 70, 3000), n(2410, 1)] } },
    offline: 0,
  },
  {
    name: "off_past_end_and_mute",
    pads: { ...PADS, 2: { sample: "snare", mute: true } },
    project: { bpm: 300 },
    sequences: { 0: { bars: 1, events: [n(0, 1), n(960, 2), n(1920, 3), n(3839, 0), n(3840, 1), n(9000, 5)] } },
    offline: 0,
  },
  {
    name: "off_automation",
    pads: { ...PADS, 4: { sample: "sine", ampDecay: 0 } },
    project: { bpm: 300 },
    sequences: {
      0: {
        bars: 1,
        events: grid(480, 3840, [4]),
        automation: [
          { tick: 0, pad: 4, param: "volume", value: -6 },
          { tick: 700, pad: 4, param: "pan", value: 35 },
          { tick: 1300, pad: 4, param: "semi", value: 7 },
          { tick: 1900, pad: 4, param: "cutoff", value: 40 },
          { tick: 1900, pad: 4, param: "reso", value: 60 },
          { tick: 2500, pad: 4, param: "volume", value: -18 },
          { tick: 3100, pad: 4, param: "fine", value: -30 },
        ],
      },
    },
    offline: 0,
  },
  {
    name: "rec_armed_overdub",
    pads: PADS,
    project: SHORT,
    sequences: { 0: { bars: 1, events: [n(0, 1)] } },
    blocks: 220,
    steps: [
      at(0, "record", { on: true }),
      at(0, "play"),
      down(10, 0, 90),
      down(23, 2, 60),
      up(25, 2),
      down(40, 3),
      down(68, 5, 127),
      down(75, 0, 30),
      down(110, 2),
      down(137, 0, 77),
      down(139, 3),
      at(180, "stop"),
      down(190, 0),
    ],
  },
  {
    name: "rec_quantize_edges",
    pads: PADS,
    project: { ...SHORT, recQuantize: true, q: "1/8" },
    sequences: { 0: { bars: 1 } },
    blocks: 160,
    steps: [at(0, "record"), at(0, "play"), down(6, 0), down(19, 1), down(66, 2), down(68, 3), down(137, 5), at(150, "stop")],
  },
  {
    name: "rec_count_in_metronome",
    pads: PADS,
    project: { ...SHORT, countIn: true, metronome: "off", metroVolume: 0.8 },
    sequences: { 0: { bars: 1 } },
    blocks: 220,
    steps: [at(0, "record", { on: true }), at(0, "play"), down(20, 1), down(68, 0), down(70, 2), down(100, 3), at(200, "stop")],
  },
  {
    name: "count_in_record_off",
    pads: PADS,
    project: { ...SHORT, countIn: true, metronome: "on", metroVolume: 0.6, mainVolume: 0.8 },
    sequences: { 0: { bars: 1, events: [n(0, 1), n(960, 2)] } },
    blocks: 150,
    steps: [at(0, "record", { on: true }), at(0, "play"), at(30, "record", { on: false }), down(40, 3), at(140, "stop")],
  },
  {
    name: "punch_in_out_recall",
    pads: PADS,
    project: SHORT,
    sequences: { 0: { bars: 1, events: [n(0, 1), n(960, 1)] } },
    blocks: 300,
    steps: [
      at(0, "play"),
      down(12, 0),
      down(30, 3),
      at(40, "record"),
      down(45, 2),
      at(55, "record"),
      down(60, 5),
      down(80, 0, 50),
      down(100, 3, 70),
      at(140, "seqRecall"),
      at(160, "stop"),
      at(170, "play", { continue: true }),
      at(260, "stop"),
    ],
  },
  {
    name: "note_on_held_over_loop",
    pads: PADS,
    project: SHORT,
    sequences: { 0: { bars: 1 } },
    blocks: 260,
    steps: [at(0, "record", { on: true }), at(0, "play"), down(50, 4, 110), up(80, 4), down(130, 4, 70), at(150, "stop"), at(160, "play"), up(170, 4), at(250, "stop")],
  },
  {
    name: "rec_offset_at_pass_edges",
    pads: PADS,
    project: SHORT,
    sequences: { 0: { bars: 1 } },
    blocks: 220,
    steps: [
      at(0, "seqConfig", { recOffset: 1500 }),
      at(0, "record", { on: true }),
      at(0, "play"),
      down(70, 0),
      down(72, 1),
      down(140, 2),
      at(150, "seqConfig", { recQuantize: true, q: "1/16" }),
      down(206, 3),
      down(208, 5),
      at(215, "stop"),
    ],
  },
  {
    name: "erase_held",
    pads: PADS,
    project: SHORT,
    sequences: { 0: { bars: 1, events: [...grid(120, 1920, [0, 3]), n(500, 1), n(1500, 1)] } },
    blocks: 220,
    steps: [at(0, "play"), at(10, "eraseHold", { pad: 3, on: true }), at(50, "eraseHold", { pad: 3, on: false }), at(80, "eraseHold", { pad: 1, on: true }), at(150, "eraseHold", { pad: 1, on: false }), at(200, "stop")],
  },
  {
    name: "app_sequence_with_and_without_seen",
    pads: PADS,
    project: SHORT,
    sequences: { 0: { bars: 1, events: [n(0, 1)] } },
    blocks: 220,
    steps: [
      at(0, "record", { on: true }),
      at(0, "play"),
      down(10, 0),
      down(20, 2),
      at(30, "setSequence", { index: 0, sequence: { bars: 1, bpm: 120, events: [n(0, 1), n(480, 3)], automation: [] }, seen: 1 }),
      down(40, 5),
      at(100, "setSequence", { index: 0, sequence: { bars: 1, bpm: 120, events: [n(960, 3)], automation: [] } }),
      down(120, 0),
      at(210, "stop"),
    ],
  },
  {
    name: "rt_swing_record",
    pads: PADS,
    project: { ...SHORT, rtSwing: 66, q: "1/16" },
    sequences: { 0: { bars: 1 } },
    blocks: 160,
    steps: [at(0, "record", { on: true }), at(0, "play"), down(5, 0), down(8, 3), down(31, 2), down(44, 1), at(150, "stop")],
  },
  {
    name: "note_repeat_record",
    pads: PADS,
    project: { ...SHORT, swing: 62 },
    sequences: { 0: { bars: 1, events: [n(480, 0)] } },
    blocks: 260,
    steps: [
      at(0, "noteRepeat", { on: true, division: "1/16" }),
      at(0, "record", { on: true }),
      at(0, "play"),
      down(20, 0, 80),
      up(100, 0),
      at(110, "noteRepeat", { on: true, division: "1/8T" }),
      down(120, 3, 90),
      up(160, 3),
      at(170, "stop"),
      down(180, 2),
      up(230, 2),
    ],
  },
  {
    name: "note_repeat_through_count_in",
    pads: PADS,
    project: { ...SHORT, countIn: true },
    sequences: { 0: { bars: 1 } },
    blocks: 170,
    steps: [at(0, "noteRepeat", { on: true, division: "1/8" }), at(0, "record", { on: true }), at(0, "play"), down(30, 0), up(120, 0), at(160, "stop")],
  },
  {
    name: "tempo_queue_seq_bpm_locate",
    pads: { ...PADS, 6: { sample: "sine", warp: "seq", beats: 1 } },
    project: { bpm: 280, bpmMode: "seq", timeSig: [2, 4] },
    sequences: {
      0: { bars: 1, bpm: 280, events: [n(0, 6, 90), ...grid(480, 1920, [1, 0])] },
      1: { bars: 1, bpm: 233.5, events: [n(0, 6, 70), ...grid(240, 1920, [3, 0, 2])] },
    },
    blocks: 330,
    steps: [
      at(0, "play"),
      at(20, "selectSequence", { index: 1 }),
      at(120, "bpm", { bpm: 211.25 }),
      at(140, "seqConfig", { bpmMode: "gbl", bpm: 299.5 }),
      at(170, "locate", { delta: -480 }),
      at(230, "selectSequence", { index: 0 }),
      at(300, "stop"),
      at(305, "locate", { tick: 960 }),
      at(306, "play", { continue: true }),
    ],
  },
  {
    name: "metronome_three_four",
    pads: PADS,
    project: { bpm: 290, timeSig: [3, 4], metronome: "on", metroVolume: 0.9, mainVolume: 0.75 },
    sequences: { 0: { bars: 1, events: [n(0, 1), n(1440, 2)] } },
    blocks: 200,
    steps: [at(0, "play"), at(120, "seqConfig", { metronome: "record" }), at(150, "record", { on: true }), at(190, "stop")],
  },
  {
    name: "automation_recorded",
    pads: { ...PADS, 4: { sample: "sine", noteOn: true, ampDecay: 5 } },
    project: SHORT,
    sequences: { 0: { bars: 1, events: grid(480, 1920, [4]).map((e) => ({ ...e, dur: 120 })) } },
    blocks: 220,
    steps: [
      at(0, "record", { on: true }),
      at(0, "play"),
      at(10, "automate", { pad: 4, param: "volume", value: -9 }),
      at(30, "automate", { pad: 4, param: "pan", value: -50 }),
      at(50, "automate", { pad: 4, param: "semi", value: 5 }),
      at(69, "record", { on: false }),
      at(100, "automate", { pad: 4, param: "volume", value: -30 }),
      at(160, "stop"),
    ],
  },
];
