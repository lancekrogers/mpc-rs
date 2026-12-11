// Song and export golden cases: scripted song sessions on term-mpc's engine, offline song
// and sequence renders (renderOffline), and WAV exports (exportSong).

export type Cmd = { type: string; [key: string]: unknown };
export type Note = { tick: number; pad: number; vel: number; dur: number };

export interface SongCase {
  name: string;
  pads: Record<number, Record<string, unknown>>;
  project?: Record<string, unknown>;
  sequences?: Record<number, { bars?: number; bpm?: number; events?: Note[]; automation?: object[] }>;
  /** session: `blocks` blocks with `steps`; render: renderOffline(`render`); export: exportSong as `exportName`. */
  kind: "session" | "render" | "export";
  blocks?: number;
  steps?: { at: number; cmd: Cmd }[];
  render?: { song?: boolean; from?: number; sequence?: number; tailSeconds?: number };
  exportName?: string;
  /** Files already in the export folder. */
  existing?: string[];
  /** The render is meant to be silent (an empty song). */
  silent?: boolean;
}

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

const LOUD = {
  0: { sample: "kick", volumeDb: 6 },
  1: { sample: "snare", volumeDb: 6 },
  2: { sample: "clap", volumeDb: 6 },
  3: { sample: "hihat", volumeDb: 6 },
};

const n = (tick: number, pad = 0, vel = 100, dur = 240): Note => ({ tick, pad, vel, dur });
const at = (block: number, type: string, fields: Record<string, unknown> = {}) => ({ at: block, cmd: { type, ...fields } });
const down = (block: number, pad: number, vel = 100) => at(block, "padDown", { pad, vel });
const up = (block: number, pad: number) => at(block, "padUp", { pad });

/** 2/4 at 300 BPM: a 1920-tick bar is 17640 frames, just under 69 blocks. */
const SHORT = { bpm: 300, timeSig: [2, 4] };

/** Three sequences that sound different, of 1, 2 and 1 bars. */
const PARTS = {
  0: { bars: 1, events: [n(0, 0), n(480, 3), n(960, 1), n(1440, 3)] },
  1: { bars: 2, events: [n(0, 1, 120), n(720, 2), n(1920, 5), n(2880, 0, 70), n(3600, 2)] },
  2: { bars: 1, events: [n(0, 2), n(240, 0), n(960, 5), n(1680, 3)] },
};

const KIT_PARTS = {
  0: { bars: 1, events: [n(0, 1), n(480, 3), n(960, 2), n(1440, 3)] },
  1: { bars: 1, events: [n(0, 1), n(720, 1), n(960, 2), n(1680, 5)] },
};

export const CASES: SongCase[] = [
  {
    name: "ses_song_steps_loop",
    kind: "session",
    pads: PADS,
    project: { ...SHORT, song: [0, 1, 0, 2] },
    sequences: PARTS,
    blocks: 430,
    steps: [at(2, "playSong")],
  },
  {
    name: "ses_song_tempo_length_swing",
    kind: "session",
    pads: PADS,
    project: { bpm: 120, bpmMode: "seq", timeSig: [2, 4], rtSwing: 64, q: "1/8", song: [1, 0, 2, 0] },
    sequences: {
      0: { ...PARTS[0], bpm: 300 },
      1: { bars: 1, bpm: 241.7, events: [n(0, 0), n(240, 3), n(480, 1), n(720, 3), n(1200, 2)] },
      2: { bars: 2, bpm: 277.25, events: [n(0, 1), n(480, 0), n(1440, 3), n(2400, 5), n(3360, 0)] },
    },
    blocks: 440,
    steps: [at(0, "playSong", { once: true })],
  },
  {
    name: "ses_song_edited_while_playing",
    kind: "session",
    pads: PADS,
    project: { ...SHORT, song: [0, 1, 2] },
    sequences: PARTS,
    blocks: 760,
    steps: [
      at(0, "playSong"),
      at(100, "seqConfig", { song: [0, 2] }),
      at(150, "seqConfig", { song: [0, 2, 1, 0] }),
      at(330, "seqConfig", { song: [2] }),
      at(420, "seqConfig", { song: [] }),
      at(430, "selectSequence", { index: 1 }),
      at(560, "seqConfig", { song: [0, 1] }),
      at(600, "selectSequence", { index: 2 }),
    ],
  },
  {
    name: "ses_song_stop_continue",
    kind: "session",
    pads: PADS,
    project: { ...SHORT, song: [0, 1, 2, 0] },
    sequences: PARTS,
    blocks: 620,
    steps: [
      at(0, "playSong", { from: 1 }),
      at(40, "selectSequence", { index: 2 }),
      at(100, "stop"),
      at(110, "play", { continue: true }),
      at(260, "stop"),
      at(270, "playSong", { from: 2 }),
      at(300, "play"),
      at(330, "playSong", { from: 3 }),
      at(450, "selectSequence", { index: 1 }),
    ],
  },
  {
    name: "ses_song_once_and_empty",
    kind: "session",
    pads: PADS,
    project: { ...SHORT, song: [2, 1] },
    sequences: PARTS,
    blocks: 330,
    steps: [
      at(0, "playSong", { from: 99, once: true }),
      at(150, "seqConfig", { song: [] }),
      at(160, "playSong"),
      at(170, "play", { sequence: 2 }),
      at(200, "playSong", { from: 0, once: true }),
      at(250, "seqConfig", { song: [0] }),
      at(260, "playSong", { once: true }),
    ],
  },
  {
    name: "ses_song_single_step_tempo",
    kind: "session",
    pads: PADS,
    project: { ...SHORT, song: [2] },
    sequences: PARTS,
    blocks: 300,
    steps: [at(0, "playSong"), at(100, "bpm", { bpm: 263.5 }), at(280, "stop")],
  },
  {
    name: "ses_song_record_count_in",
    kind: "session",
    pads: PADS,
    project: { ...SHORT, countIn: true, song: [0, 1, 0] },
    sequences: PARTS,
    blocks: 420,
    steps: [
      at(0, "record", { on: true }),
      at(0, "playSong"),
      down(30, 3),
      down(80, 2),
      down(140, 5),
      down(210, 0),
      down(275, 1),
      at(330, "record", { on: false }),
      down(340, 1),
      at(400, "stop"),
    ],
  },
  {
    name: "ses_song_note_on_over_switch",
    kind: "session",
    pads: PADS,
    project: { ...SHORT, song: [0, 2, 0] },
    sequences: {
      0: { bars: 1, events: [n(0, 0), n(1500, 4, 110, 900)] },
      2: { bars: 1, events: [n(0, 4, 90, 3000), n(960, 1)] },
    },
    blocks: 260,
    steps: [at(0, "playSong", { once: true })],
  },
  {
    name: "off_song",
    kind: "render",
    pads: PADS,
    project: { ...SHORT, song: [0, 1, 0, 2] },
    sequences: PARTS,
    render: { song: true },
  },
  {
    name: "off_song_fractional_frames",
    kind: "render",
    pads: PADS,
    project: { bpm: 297, timeSig: [2, 4], song: [0, 2, 0, 2] },
    sequences: PARTS,
    render: { song: true },
  },
  {
    name: "off_song_from",
    kind: "render",
    pads: PADS,
    project: { ...SHORT, mainVolume: 0.6, metronome: "on", countIn: true, song: [0, 1, 0, 2] },
    sequences: PARTS,
    render: { song: true, from: 2 },
  },
  {
    name: "off_song_tempo_length_swing",
    kind: "render",
    pads: PADS,
    project: { bpm: 120, bpmMode: "seq", timeSig: [3, 4], rtSwing: 66, song: [1, 0, 0, 2] },
    sequences: {
      0: { bars: 1, bpm: 287.3, events: [n(0, 0), n(240, 3), n(480, 1), n(1680, 3), n(2640, 2)] },
      1: { bars: 1, bpm: 199.9, events: [n(0, 1), n(720, 0), n(1200, 5), n(2400, 3)] },
      2: { bars: 2, bpm: 300, events: [n(0, 1), n(2880, 0), n(5000, 3)] },
    },
    render: { song: true },
  },
  {
    name: "off_song_tail",
    kind: "render",
    pads: KIT,
    project: { ...SHORT, song: [0, 1] },
    sequences: { ...KIT_PARTS, 1: { bars: 1, events: [...KIT_PARTS[1].events, n(1900, 1, 127)] } },
    render: { song: true, tailSeconds: 4 },
  },
  {
    name: "off_sequence_tail",
    kind: "render",
    pads: KIT,
    project: { ...SHORT, song: [0] },
    sequences: KIT_PARTS,
    render: { sequence: 1, tailSeconds: 2 },
  },
  {
    name: "off_song_single",
    kind: "render",
    pads: PADS,
    project: { ...SHORT, song: [2] },
    sequences: PARTS,
    render: { song: true },
  },
  {
    name: "off_song_empty",
    kind: "render",
    pads: PADS,
    project: { ...SHORT, song: [] },
    sequences: PARTS,
    render: { song: true, tailSeconds: 4 },
    silent: true,
  },
  {
    name: "off_song_limiter",
    kind: "render",
    pads: LOUD,
    project: { ...SHORT, song: [0, 0] },
    sequences: { 0: { bars: 1, events: [0, 480, 960, 1440].flatMap((t) => [0, 1, 2, 3].map((pad) => n(t, pad, 127))) } },
    render: { song: true, tailSeconds: 4 },
  },
  {
    name: "off_resample",
    kind: "render",
    pads: PADS,
    project: { ...SHORT, song: [0, 1] },
    sequences: PARTS,
    render: { sequence: 1 },
  },
  {
    name: "exp_song",
    kind: "export",
    pads: KIT,
    project: { ...SHORT, song: [0, 1, 0] },
    sequences: KIT_PARTS,
    exportName: "My Song/1",
  },
  {
    name: "exp_song_loud",
    kind: "export",
    pads: LOUD,
    project: { ...SHORT, song: [0] },
    sequences: { 0: { bars: 1, events: [0, 960].flatMap((t) => [0, 1, 2, 3].map((pad) => n(t, pad, 127))) } },
    exportName: "loud",
  },
  {
    name: "exp_song_fx",
    kind: "export",
    pads: KIT,
    project: {
      ...SHORT,
      song: [0, 1, 0],
      knobFx: { on: true, bypass: false, type: "Pumper", pads: Array.from({ length: 128 }, (_, i) => i === 1 || i === 2) },
      compressor: { bypass: false, color: true, amount: 0.6 },
    },
    sequences: KIT_PARTS,
    exportName: "fx",
  },
  {
    name: "off_song_fx_tail",
    kind: "render",
    pads: PADS,
    project: {
      ...SHORT,
      song: [2, 0],
      knobFx: { on: true, bypass: false, type: "Tape Delay", pads: Array.from({ length: 128 }, () => true) },
      flexBeat: { mode: "loop", quantize: true, mix: 1 },
    },
    sequences: PARTS,
    render: { song: true, tailSeconds: 2 },
  },
  {
    name: "exp_song_empty",
    kind: "export",
    pads: KIT,
    project: { ...SHORT, song: [] },
    sequences: KIT_PARTS,
    exportName: "...",
    silent: true,
  },
  {
    name: "exp_song_name_taken",
    kind: "export",
    pads: KIT,
    project: { ...SHORT, song: [1] },
    sequences: KIT_PARTS,
    exportName: " take ",
    existing: ["take.wav"],
  },
];
