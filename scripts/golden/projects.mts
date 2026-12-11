// Writes project fixtures with term-mpc's own model code.
// usage: node --experimental-strip-types scripts/golden/projects.mts <term-mpc-dir> <out-dir>
// Each fixture folder holds `project.json` (the input) and `term-mpc.json`: what term-mpc
// writes after reading it (its validated read, saved with its own saveProject).
import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { open } from "./term.mts";

const [termDir, outArg] = process.argv.slice(2);
if (!termDir || !outArg) {
  console.error("usage: projects.mts <term-mpc-dir> <out-dir>");
  process.exit(2);
}
const term = open(termDir);
const out = resolve(outArg);
const { newProject, validPad, saveProject, readProject } = await term.mod("model.ts");

type Raw = Record<string, any>;

function full(): Raw {
  const p = newProject("Full project – ünïcode ✓");
  p.bpm = 93.5;
  p.bpmMode = "seq";
  p.timeSig = [7, 8];
  p.q = "1/8T";
  p.swing = 61.5;
  p.rtSwing = 58;
  p.recQuantize = true;
  p.metronome = "record";
  p.metroVolume = 0.3;
  p.countIn = true;
  p.fullLevel = true;
  p.kitVolumeDb = -4.5;
  p.mainVolume = 0.8;
  p.fader = "cutoff";
  p.faderOn = false;
  p.sixteenLevels = { on: true, type: "tune", pad: 17 };
  p.knobFx.on = true;
  p.knobFx.params[2] = 0.1 + 0.2;
  p.knobFx.pads[40] = true;
  p.padFx.params[3][1] = 0.123456789;
  p.padFx.latch = true;
  p.flexBeat.mix = 0.25;
  p.compressor.amount = 0.7;
  p.record.thresholdDb = -40;
  p.takeover.fader = "instant";
  p.library = [
    { id: "kick", path: "samples/kick.wav" },
    { id: "loop", path: "./samples/loop take.wav" },
    { id: "far", path: "/elsewhere/far.wav" },
  ];
  p.pads[0] = validPad({ sample: "kick", start: 0.000001, end: 0.987654321, volumeDb: -Infinity, pan: -17 });
  p.pads[1] = validPad({ sample: "kick", warp: 150, warpMode: "pitch", semi: -7, fine: 33, offset: 1e-7, poly: "mono" });
  p.pads[2] = validPad({
    sample: "loop",
    warp: "seq",
    beats: 2.5,
    loop: true,
    loopLock: false,
    loopPoint: 0.25,
    noteOn: true,
    chop: { on: true, type: "manual", threshold: 33.3, points: [0, 0.1 + 0.2, 0.5, 0.75] },
  });
  p.pads[35] = validPad({ sample: "far", filterType: "bpf4", cutoff: 40, reso: 100, fenvDepth: 90, fenvDecayFrom: "start", muteGroup: 3, padLink: 4 });
  p.pads[127] = validPad({ sample: "kick", mute: true, reverse: true, ampAttack: 12, ampDecay: 99, ampDecayFrom: "start", velSens: 0 });
  p.sequences[0] = {
    bars: 4,
    bpm: 101.25,
    events: [
      { tick: 0, pad: 0, vel: 100, dur: 240 },
      { tick: 0, pad: 2, vel: 7, dur: 1, slice: 2 },
      { tick: 1235, pad: 35, vel: 127, dur: 960 },
    ],
    automation: [{ tick: 480, pad: 0, param: "cutoff", value: 64.5 }],
  };
  p.sequences[5] = { bars: 1, bpm: 300, events: [{ tick: 5000, pad: 1, vel: 50, dur: 240 }], automation: [] };
  p.sequences[64] = { bars: 2048, bpm: 30, events: [{ tick: 2048 * 3360 - 1, pad: 127, vel: 1, dur: 2048 * 3360 - 1 }], automation: [] };
  p.song = [0, 5, 5, 127, 3];
  return p;
}

/** Malformed values, unknown keys at every level, odd key order: term-mpc's validation decides. */
function messy(): Raw {
  return {
    zzz: [1, "x", { deep: null }],
    library: [
      { path: "samples/kick.wav", id: "kick", note: "an unknown key in a library entry" },
      { id: "", path: "x.wav" },
      { id: "snare" },
      "not an entry",
      { id: "hat", path: "samples/hihat.wav", hash: 123 },
    ],
    version: 3,
    name: "a name that is longer than sixty-four characters and ends in an emoji 🥁🥁",
    futureFeature: { a: 1, b: [true, false] },
    pads: [
      {
        sample: "kick",
        volumeDb: -80,
        pan: -900,
        semi: 2.5,
        fine: -2.5,
        warp: 300,
        start: 0.9,
        end: 0.1,
        mystery: "keep me",
        chop: { points: [0.5, 0.5, -1, 2, "x", 0.25], type: "bogus", extraChop: true, threshold: 101 },
      },
      "garbage",
      { sample: "nope" },
      { sample: "", volumeDb: null },
      { sample: "hat", volumeDb: "-inf", cutoff: -5, filterType: "notch", warp: "seq", beats: 0 },
      { sample: "hat", warp: 49.5, poly: "stereo", ampDecayFrom: "middle", velSens: 127.5 },
    ],
    sequences: [
      {
        seqNote: "keep",
        bars: 1,
        bpm: 9999,
        events: [
          { tick: 999999, pad: 1 },
          { tick: 900, pad: 300, vel: 0 },
          { tick: 2000.6, pad: 2, dur: 0.4, slice: 20, color: "red" },
          { pad: 1 },
          null,
          { tick: 10, pad: 0, slice: -3 },
          { tick: 900, pad: 4, vel: 64.5 },
          { tick: -5, pad: -1 },
        ],
        automation: [
          { tick: 0, pad: 0, param: "bogus", value: 1 },
          { tick: -5, pad: 3, param: "cutoff", value: 64.5, why: "x" },
          { tick: 100, pad: 3, param: "pan", value: "x" },
          { tick: 99999999, pad: 200, param: "volume", value: -12.25 },
        ],
      },
      "junk",
      { bars: 3000, events: "x", bpm: 0 },
      { bars: 0.4 },
    ],
    song: [1, -1, 500, "a", 2.5, 127, 128],
    bpm: "fast",
    timeSig: [0, 3],
    q: "1/5",
    swing: 99,
    rtSwing: 10,
    metronome: "loud",
    metroVolume: 2,
    countIn: "yes",
    kitVolumeDb: -100,
    mainVolume: -1,
    knobFx: { on: "x", params: [2, -1], type: "Nope" },
    fader: "nonsense",
    app: { introSeen: true, nested: { keep: [1, 2.5] } },
  };
}

/** The shape term-mpc's version 2 app saved. */
function v2(): Raw {
  const patterns = Array.from({ length: 8 }, () => Array.from({ length: 16 }, () => new Array<boolean>(32).fill(false)));
  for (const step of [0, 6, 8, 14, 31]) patterns[0][0][step] = true;
  patterns[1][15][3] = true;
  patterns[7][5][17] = true;
  return {
    version: 2,
    bpm: 87.5,
    swing: 0.3,
    metronome: true,
    patternLen: 32,
    chain: [0, 1, 0, 9, 2.5, 7],
    recLength: "seq",
    inputIndex: 1,
    inputName: "Line In",
    introSeen: false,
    kit: {
      pads: [0, 1, 2, 3, 4, -1, 2.6, 3, 0, 1, 2, 3, 0, 1, 2, 3],
      start: [0.25, 0.9],
      end: [1, 0.1],
      tune: [1, 0, 0.53],
      filter: [0.5, 0, 0.999],
      level: [0.5, 0, 4, 1.3],
      mute: [false, true],
      reverse: [true],
      noteOn: [false, false, true],
    },
    patterns,
    library: ["samples/kick.wav", "samples/snare.wav", 7, "recordings/kick.wav", "odd/.wav"],
  };
}

/** Version 1: one kit row per bank in `pads`, `mute`, `vel`, and `seq` grids. */
function v1(): Raw {
  const seq = [Array.from({ length: 16 }, (_, g) => Array.from({ length: 16 }, (_, i) => g === 3 && i % 4 === 0))];
  return {
    version: 1,
    bpm: 140,
    pads: [[0, 1, 0, 1]],
    mute: [[false, false, true]],
    vel: [[1, 0.25]],
    seq,
    library: ["samples/clap.wav", "samples/tick.wav"],
  };
}

const NEG_INF = (_k: string, v: unknown) => (v === -Infinity ? "-inf" : v);

function write(name: string, raw: Raw | null, copyFrom?: string): void {
  const dir = join(out, name);
  mkdirSync(dir, { recursive: true });
  const file = join(dir, "project.json");
  if (copyFrom) copyFileSync(copyFrom, file);
  else if (name === "full") saveProject(file, raw, { introSeen: true, custom: { nested: [1, 2] } });
  else writeFileSync(file, JSON.stringify(raw, NEG_INF, name === "messy" ? 1 : undefined));
  const { project, extra } = readProject(file);
  saveProject(join(dir, "term-mpc.json"), project, extra);
}

write("starter-beat", null, join(term.dir, "content/demos/Starter Beat/project.json"));
write("dusty-kit", null, join(term.dir, "content/kits/Dusty Kit/project.json"));
write("full", full());
write("messy", messy());
write("v2-state", v2());
write("v1-state", v1());
writeFileSync(join(out, "source.json"), JSON.stringify(term.source, null, 1) + "\n");
console.log(`6 projects from term-mpc ${term.source.commit.slice(0, 12)} -> ${outArg}`);
