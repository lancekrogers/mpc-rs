// Writes the chop and sample-edit goldens from term-mpc's own modules.
// usage: node --experimental-strip-types scripts/golden-chop/chop.mts <term-mpc-dir> <out-dir> [--allow-dirty]
// Imports term-mpc's modules directly: no sink, no audio device, nothing written into term-mpc.
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { open } from "../golden/term.mts";
import { CASES, type Case, MONO, SR, type Stereo, syntheticSamples } from "./cases.mts";

const [termDir, outArg] = process.argv.slice(2);
if (!termDir || !outArg) {
  console.error("usage: chop.mts <term-mpc-dir> <out-dir> [--allow-dirty]");
  process.exit(2);
}
const term = open(termDir);
const out = resolve(outArg);

const { Engine, BLOCK } = await term.mod("engine/engine.ts");
const { installFx } = await term.mod("engine/fx/index.ts");
const { newProject, validPad, libraryId } = await term.mod("model.ts");
const { readWav, encodeWav24 } = await term.mod("audiofile.ts");
const { SR: TERM_SR } = await term.mod("engine/dsp.ts");
const chop = await term.mod("chop.ts");
const edit = await term.mod("sampleedit.ts");
if (TERM_SR !== SR) throw new Error(`term-mpc runs at ${TERM_SR} Hz, cases assume ${SR}`);

const samples = syntheticSamples();
const audio = (id: string) => ({ ...samples[id], frames: samples[id].l.length });

function f32(a: Float32Array): Buffer {
  return Buffer.from(a.buffer, a.byteOffset, a.byteLength);
}
function interleaved(a: Stereo): Buffer {
  const buf = Buffer.alloc(a.l.length * 8);
  for (let i = 0; i < a.l.length; i++) {
    buf.writeFloatLE(a.l[i], i * 8);
    buf.writeFloatLE(a.r[i], i * 8 + 4);
  }
  return buf;
}
const write = (rel: string, data: Buffer | string) => {
  mkdirSync(join(out, rel, ".."), { recursive: true });
  writeFileSync(join(out, rel), data);
};
const json = (rel: string, v: unknown) => write(rel, JSON.stringify(v, null, 1) + "\n");

for (const [id, s] of Object.entries(samples)) {
  if (MONO.has(id) && s.l.some((v, i) => v !== s.r[i])) throw new Error(`${id} is not mono`);
  write(`samples/${id}.f32`, MONO.has(id) ? f32(s.l) : interleaved(s));
}

// ---- chop points ----

const WINDOWS: [number, number][] = [[0, 1], [0.1, 0.8], [0.8, 0.1], [0.3, 0.3001], [0.25, 0.5]];
const THRESHOLDS = [0, 5, 10, 15, 25, 35, 50, 75, 90, 100];
const threshold = [];
for (const id of ["ramps", "clicks8", "clicks30", "clicksMany", "clicksFade", "silence", "swell", "steps", "noise"]) {
  for (const [start, end] of WINDOWS) {
    for (const t of THRESHOLDS) threshold.push({ sample: id, start, end, threshold: t, points: chop.chopThreshold(audio(id), start, end, t) });
  }
}
const counts = threshold.filter((c) => c.sample !== "silence").map((c) => c.points.length);
if (!counts.some((n) => n >= 16) || !counts.some((n) => n === 1) || new Set(counts).size < 6) throw new Error(`threshold cases do not spread: ${counts}`);

const LISTS = [[0], [0, 0.5], [0, 0.2, 0.45, 0.8], [0, 0.25, 0.5, 0.75], chop.chopRegions(16), [0, 0.1, 0.10000000001, 0.3], [0, 1 / 3, 2 / 3]];
const RAW = [[0.5, 0.2, 0.2, 1, -1, 0.7], [], [0.3, 0.3 + 5e-10, 0.3 + 2e-9, 0], Array.from({ length: 20 }, (_, i) => (i * 7) % 20 / 20), [0.9999999, 1e-12]];
const ops = [];
for (const raw of RAW) ops.push({ op: "clean", points: raw, out: chop.cleanPoints(raw) });
for (const n of [1, 2, 3, 4, 8, 16, 17, 0]) ops.push({ op: "regions", count: n, out: chop.chopRegions(n) });
for (const p of LISTS) {
  for (let i = 0; i <= p.length; i++) {
    ops.push({ op: "split", points: p, i, out: chop.splitSlice(p, i) });
    ops.push({ op: "merge", points: p, i, out: chop.mergeSlice(p, i) });
    ops.push({ op: "remove", points: p, i, out: chop.removeSlice(p, i) });
    ops.push({ op: "bounds", points: p, i, out: chop.sliceBounds(p, i) });
    for (const at of [-0.5, 0, 0.05, 0.3, 0.33, 0.6, 0.9999999, 1, 2]) {
      ops.push({ op: "setStart", points: p, i, at, out: chop.setSliceStart(p, i, at) });
      ops.push({ op: "setEnd", points: p, i, at, out: chop.setSliceEnd(p, i, at) });
    }
  }
  for (const at of [0, 0.15, 0.5, 0.75, 0.999, 1, 0.2]) ops.push({ op: "add", points: p, at, out: chop.addSlicePoint(p, at) });
}
for (const [f, s, e] of [[1000, 0.1, 0.6], [1000, 0.6, 0.1], [44100, 0.123456, 0.987654], [7, 0.5, 0.5], [3, 0, 1], [44101, 1 / 3, 2 / 3]]) {
  ops.push({ op: "window", frames: f, start: s, end: e, out: chop.windowFrames(f, s, e) });
}
const rechops = [];
const base = { on: true, type: "manual", threshold: 30, points: [0, 0.4] };
for (const type of ["threshold", "regions4", "regions8", "regions16", "manual"]) {
  for (const t of [20, 80]) rechops.push({ sample: "clicks8", start: 0.05, end: 0.95, chop: base, type, threshold: t, out: chop.rechop(base, audio("clicks8"), 0.05, 0.95, type, t) });
}
const edited = chop.editedChop({ on: false, type: "threshold", threshold: 40, points: [0, 0.5] }, [0.7, 0.2, 0]);
json("data/chop.json", { threshold, ops, rechops, edited });

// ---- sample edits ----

const EDIT_PADS = [
  { start: 0, end: 1, loopPoint: 0 },
  { start: 0.1, end: 0.6, loopPoint: 0.35 },
  { start: 0.7, end: 0.2, loopPoint: 0.9 },
  { start: 0.123, end: 0.877, loopPoint: 0.05 },
  { start: 0.5, end: 0.5, loopPoint: 0.5 },
];
const edits = [];
/** FNV-1a 64 over the interleaved f32 bytes: exact equality without storing every result. */
const saveAudio = (a: Stereo) => {
  let h = 0xcbf29ce484222325n;
  for (const byte of interleaved(a)) h = BigInt.asUintN(64, (h ^ BigInt(byte)) * 0x100000001b3n);
  const ends = a.l.length ? [a.l[0], a.r[0], a.l[a.l.length - 1], a.r[a.r.length - 1]] : [];
  return { fnv: h.toString(16).padStart(16, "0"), ends };
};
for (const id of ["steps", "noise"]) {
  for (const pad of EDIT_PADS) {
    const t = edit.trimSample(audio(id), pad);
    edits.push({ op: "trim", sample: id, pad, out: saveAudio(t.audio), frames: t.audio.frames, patch: t.pad });
    const q = edit.normalizeSample(audio(id), pad);
    edits.push({ op: "normalize", sample: id, pad, out: saveAudio(q.audio), frames: q.audio.frames, patch: q.pad });
    for (const points of [[0, 0.3, 0.7], chop.chopRegions(16)]) {
      for (const slice of [0, 1, points.length - 1, points.length + 2]) {
        const x = edit.extractSlice(audio(id), pad, points, slice);
        edits.push({ op: "extract", sample: id, pad, points, slice, out: saveAudio(x.audio), frames: x.audio.frames });
      }
    }
  }
}
const silent = edit.normalizeSample({ l: new Float32Array(10), r: new Float32Array(10), frames: 10 }, { start: 0, end: 1 });
if (silent.audio.l.some((v: number) => v !== 0)) throw new Error("normalize changed silence");

const peaks = [];
for (const [from, to, cols, ch] of [[0, 4096, 10, undefined], [100, 104, 8, undefined], [0, 0, 5, undefined], [500, 1500, 33, "l"], [4000, 4096, 7, "r"], [4050, 5000, 13, undefined]] as const) {
  const p = edit.peaks(audio("steps"), from, to, cols, ch);
  peaks.push({ from, to, columns: cols, channel: ch ?? null, min: Array.from(p.min), max: Array.from(p.max) });
}
const zooms = [];
for (const [frames, at, zoom, min] of [[10000, 5000, 0, 64], [10000, 5000, 100, 100], [10000, 0, 100, 100], [10000, 10000, 100, 100], [10000, 5000, 50, 100], [44100, 1234.5, 37, 64], [50, 25, 80, 64], [0, 0, 50, 64], [999, 998.5, 63.3, 1]]) {
  zooms.push({ frames, at, zoom, minSpan: min, out: edit.zoomRange(frames, at, zoom, min) });
}
const scratch = join(process.env.TERM_MPC_TEST_SCRATCH ?? "/tmp/mpc-rs-golden-chop/scratch", "no-such-dir");
if (existsSync(scratch)) throw new Error(`${scratch} exists`);
const NAMES = ["Loop 1", "  kick  ", "../../etc/x", "...hidden", "", "kick ★★ snare", "a/b\\c:d", "x".repeat(80), "﻿bom", "\u0085nel", "é", "tab\tname", "😀 emoji"];
const names = NAMES.map((name) => ({ name, out: basename(edit.samplePath(scratch, name)) }));
const ids = [
  ["/rec/take.wav", []],
  ["/rec/take.wav", ["take", "take-2"]],
  ["rec/.wav", []],
  ["a.b.wav", []],
  ["file.", []],
  ["dir/", ["sample"]],
  ["noext", ["noext"]],
].map(([path, taken]) => ({ path, taken, out: libraryId(path as string, new Set(taken as string[])) }));
json("data/edits.json", { edits, peaks, zooms, names, ids });

// ---- WAV bytes ----

const special = [0, 1, -1, 0.5, -0.5, 1.5, -2, 1e-9, -1e-9, 0.25 / 8388607, -0.5 / 8388607, 1.5 / 8388607, 0.999999, -0.999999, 3 / 8388607 + 1e-12];
const wl = new Float32Array([...special, ...samples.steps.l.subarray(0, 300)]);
const wr = new Float32Array([...special.map((v) => -v), ...samples.noise.r.subarray(0, 300)]);
const bytes = encodeWav24(wl, wr);
write("wav/encoded.wav", bytes);
write("wav/source.f32", interleaved({ l: wl, r: wr }));
const tmpWav = join(process.env.TERM_MPC_TEST_SCRATCH ?? "/tmp/mpc-rs-golden-chop/scratch", "encoded.wav");
mkdirSync(join(tmpWav, ".."), { recursive: true });
writeFileSync(tmpWav, bytes);
const back = readWav(tmpWav);
if (!back || back.frames !== wl.length) throw new Error("term-mpc cannot read its own WAV");

// ---- renders ----

function project(c: Case, plain: boolean) {
  const p = newProject("golden-chop");
  p.bpm = c.bpm ?? 120;
  p.metronome = "off";
  p.countIn = false;
  p.fullLevel = !plain && (c.fullLevel ?? false);
  if (c.sixteenLevels && !plain) p.sixteenLevels = { ...c.sixteenLevels };
  for (const [i, raw] of Object.entries(c.pads)) p.pads[Number(i)] = validPad(raw);
  return p;
}

class Hits {
  private events: Case["events"];
  constructor(events: Case["events"]) {
    this.events = events;
  }
  block(start: number, frames: number, sink: any): void {
    for (const e of this.events) {
      if (e.live || e.frame < start || e.frame >= start + frames) continue;
      if (e.up) sink.padUp(e.frame - start, e.pad);
      else sink.padDown(e.frame - start, e.pad, e.vel ?? 127, e.slice);
    }
  }
  state() {
    return { tick: 0, playing: false, recording: false, countIn: false, sequence: 0, queued: -1, songPos: 0, armed: false, bpm: 120, length: 3840, noteRepeat: false, seqRecall: false, cmdId: 0 };
  }
}

function render(c: Case, plain: boolean, fx: boolean): Stereo {
  const events = plain ? c.events.map(({ slice: _, ...e }) => e) : c.events;
  const e = new Engine();
  if (fx) installFx(e);
  e.setSequencer(new Hits(events));
  for (const id of new Set(Object.values(c.pads).map((p) => p.sample as string))) e.apply({ type: "loadSample", id, l: samples[id].l, r: samples[id].r });
  e.apply({ type: "setProject", project: project(c, plain) });
  const l = new Float32Array(c.frames);
  const r = new Float32Array(c.frames);
  const bl = new Float32Array(BLOCK);
  const br = new Float32Array(BLOCK);
  for (let done = 0; done < c.frames; done += BLOCK) {
    for (const ev of events) {
      if (!ev.live || ev.frame !== done) continue;
      if (ev.up) e.apply({ type: "padUp", pad: ev.pad });
      else e.apply({ type: "padDown", pad: ev.pad, vel: ev.vel ?? 127, ...(ev.slice === undefined ? {} : { slice: ev.slice }) });
    }
    const n = Math.min(BLOCK, c.frames - done);
    e.process(bl, br, n);
    l.set(bl.subarray(0, n), done);
    r.set(br.subarray(0, n), done);
  }
  return { l, r };
}

function maxDiff(a: Stereo, b: Stereo): number {
  let m = 0;
  for (let i = 0; i < a.l.length; i++) m = Math.max(m, Math.abs(a.l[i] - b.l[i]), Math.abs(a.r[i] - b.r[i]));
  return m;
}

const index = [];
for (const c of CASES) {
  if (c.frames % BLOCK !== 0) throw new Error(`${c.name}: frames must be a multiple of ${BLOCK}`);
  if (c.events.some((e) => e.live && e.frame % BLOCK !== 0)) throw new Error(`${c.name}: live events must fall on block starts`);
  const withFx = render(c, false, true);
  if (maxDiff(withFx, render(c, false, false)) !== 0) throw new Error(`${c.name}: the effect slots change the render`);
  const silence = { l: new Float32Array(c.frames), r: new Float32Array(c.frames) };
  const peak = maxDiff(withFx, silence);
  if (peak < 1e-3) throw new Error(`${c.name}: render is silent`);
  const vsPlain = maxDiff(withFx, render(c, true, true));
  if (c.samePlain ? vsPlain !== 0 : vsPlain < 1e-3) throw new Error(`${c.name}: differs from the plain render by ${vsPlain}`);
  const slices = Object.fromEntries(Object.keys(c.pads).map((i) => [i, validPad(c.pads[Number(i)]).chop.points]));
  const used = [...new Set(Object.values(c.pads).map((p) => p.sample as string))].sort();
  json(`cases/${c.name}.json`, {
    name: c.name,
    frames: c.frames,
    bpm: c.bpm ?? 120,
    fullLevel: c.fullLevel ?? false,
    sixteenLevels: c.sixteenLevels ?? { on: false, type: "velocity", pad: 0 },
    samples: Object.fromEntries(used.map((id) => [id, `samples/${id}.f32`])),
    pads: c.pads,
    slices,
    events: c.events,
  });
  write(`cases/${c.name}.f32`, interleaved(withFx));
  index.push({ name: c.name, frames: c.frames, peak: Number(peak.toPrecision(6)), vsPlain: Number(vsPlain.toPrecision(6)) });
}

json("index.json", {
  source: term.source,
  sampleRate: SR,
  block: BLOCK,
  format: "raw little-endian f32; stereo interleaved, except the mono samples listed",
  mono: [...MONO].sort(),
  data: ["data/chop.json", "data/edits.json", "wav/encoded.wav"],
  cases: index,
});
console.log(`${index.length} render cases, ${threshold.length} threshold chops, ${ops.length} slice edits, ${edits.length} sample edits from term-mpc ${term.source.commit.slice(0, 12)} -> ${outArg}`);
