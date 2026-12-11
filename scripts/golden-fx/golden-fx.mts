// Writes golden renders of the effects from term-mpc's own engine.
// usage: node --experimental-strip-types scripts/golden-fx/golden-fx.mts <term-mpc-dir> <out-dir>
// Imports the engine modules directly: no sink, no audio device, nothing written into term-mpc.
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { KIT_SAMPLES, SR, type Stereo, syntheticSamples } from "../golden/cases.mts";
import { open } from "../golden/term.mts";
import { type FxCase, fxCases } from "./cases.mts";

const [termDir, outArg] = process.argv.slice(2);
if (!termDir || !outArg) {
  console.error("usage: golden-fx.mts <term-mpc-dir> <out-dir>");
  process.exit(2);
}
const term = open(termDir);
const out = resolve(outArg);
const repo = resolve(new URL("../..", import.meta.url).pathname);

const { Engine, BLOCK } = await term.mod("engine/engine.ts");
const { installFx } = await term.mod("engine/fx/index.ts");
const { newProject, validPad, validProject, knobDefaults } = await term.mod("model.ts");
const { readWav } = await term.mod("audiofile.ts");
const { SR: TERM_SR } = await term.mod("engine/dsp.ts");
if (TERM_SR !== SR) throw new Error(`term-mpc runs at ${TERM_SR} Hz, cases assume ${SR}`);

const synthetic = syntheticSamples();
const samples: Record<string, Stereo> = { ...synthetic };
for (const [id, path] of Object.entries(KIT_SAMPLES)) {
  const a = readWav(join(repo, path));
  if (!a) throw new Error(`${path}: not a 44.1 kHz WAV`);
  samples[id] = { l: a.l, r: a.r };
}

/** Feeds the case's hits at exact frames and reports the transport the case asks for. */
class Hits {
  /** Tick reported at each block start frame. */
  ticks = new Map<number, number>();
  private c: FxCase;
  private engine: { currentFrame: number };
  constructor(c: FxCase, engine: { currentFrame: number }) {
    this.c = c;
    this.engine = engine;
  }
  block(start: number, frames: number, sink: any): void {
    for (const e of this.c.events) {
      if (e.frame < start || e.frame >= start + frames) continue;
      if (e.up) sink.padUp(e.frame - start, e.pad);
      else sink.padDown(e.frame - start, e.pad, e.vel ?? 127);
    }
  }
  state() {
    const bpm = this.c.bpm ?? 120;
    const tick = this.c.playing ? (this.engine.currentFrame * bpm * 960) / (60 * SR) : 0;
    if (this.c.playing) this.ticks.set(this.engine.currentFrame, tick);
    return { tick, playing: this.c.playing === true, recording: false, countIn: false, sequence: 0, queued: -1, songPos: 0, armed: false, bpm, length: 3840, noteRepeat: false, seqRecall: false, cmdId: 0 };
  }
}

function project(c: FxCase) {
  const p = newProject("golden-fx");
  p.bpm = c.bpm ?? 120;
  p.metronome = "off";
  p.countIn = false;
  for (const [i, raw] of Object.entries(c.pads)) p.pads[Number(i)] = validPad(raw);
  const fx = c.fx ?? {};
  const knob = { ...p.knobFx, ...(fx.knobFx ?? {}) };
  if (fx.knobFx?.type && !fx.knobFx.params) knob.params = knobDefaults(knob.type);
  p.knobFx = knob;
  p.padFx = { ...p.padFx, ...(fx.padFx ?? {}) };
  p.flexBeat = { ...p.flexBeat, ...(fx.flexBeat ?? {}) };
  p.compressor = { ...p.compressor, ...(fx.compressor ?? {}) };
  // The file form, so the Rust side reads exactly what term-mpc would load.
  const valid = validProject(JSON.parse(JSON.stringify(p)));
  valid.pads = p.pads;
  valid.bpm = p.bpm;
  return valid;
}

const used = (c: FxCase) => [...new Set(Object.values(c.pads).map((p) => p.sample as string))].sort();

function render(c: FxCase, withFx: boolean): { l: Float32Array; r: Float32Array; ticks: number[] } {
  const e = new Engine();
  if (withFx) installFx(e);
  const hits = new Hits(c, e);
  e.setSequencer(hits);
  for (const id of used(c)) e.apply({ type: "loadSample", id, l: samples[id].l, r: samples[id].r });
  e.apply({ type: "setProject", project: project(c) });
  const l = new Float32Array(c.frames);
  const r = new Float32Array(c.frames);
  const bl = new Float32Array(BLOCK);
  const br = new Float32Array(BLOCK);
  for (let done = 0; done < c.frames; done += BLOCK) {
    for (const k of c.commands ?? []) if (k.frame === done && withFx) e.apply(k.cmd);
    e.process(bl, br, BLOCK);
    l.set(bl, done);
    r.set(br, done);
  }
  const ticks = [];
  if (c.playing) {
    for (let f = 0; f < c.frames; f += BLOCK) {
      const t = hits.ticks.get(f);
      if (t === undefined) throw new Error(`${c.name}: no transport state for the block at ${f}`);
      ticks.push(t);
    }
  }
  return { l, r, ticks };
}

function maxDiff(a: { l: Float32Array; r: Float32Array }, b: { l: Float32Array; r: Float32Array }, from = 0): number {
  let m = 0;
  for (let i = from; i < a.l.length; i++) m = Math.max(m, Math.abs(a.l[i] - b.l[i]), Math.abs(a.r[i] - b.r[i]));
  return m;
}

function peak(a: { l: Float32Array; r: Float32Array }, from = 0): number {
  let m = 0;
  for (let i = from; i < a.l.length; i++) {
    if (!Number.isFinite(a.l[i]) || !Number.isFinite(a.r[i])) throw new Error(`non-finite output at ${i}`);
    m = Math.max(m, Math.abs(a.l[i]), Math.abs(a.r[i]));
  }
  return m;
}

function interleaved(a: { l: Float32Array; r: Float32Array }): Buffer {
  const buf = Buffer.alloc(a.l.length * 8);
  for (let i = 0; i < a.l.length; i++) {
    buf.writeFloatLE(a.l[i], i * 8);
    buf.writeFloatLE(a.r[i], i * 8 + 4);
  }
  return buf;
}

const fxIndex = await term.mod("engine/fx/index.ts");
/** Every parameter table, so the Rust side can prove the same names, ranges and defaults. */
const tables = {
  // Hardware model names stay out of the fixtures; their count and order are what a project stores.
  knobFx: fxIndex.KNOB_FX.map((fx: any) =>
    fx.name !== "Vintage Emulator"
      ? fx
      : { ...fx, params: fx.params.map((p: any) => (p?.choices ? { ...p, choices: p.choices.map((_: string, i: number) => `#${i}`) } : p)) },
  ),
  padFx: fxIndex.PAD_FX,
  compressor: [fxIndex.COMPRESSOR],
  flexBeat: [fxIndex.FLEX_BEAT],
  flexPads: fxIndex.FLEX_PADS,
};

const cases = fxCases(
  (name) => knobDefaults(name),
  (fx) => {
    const spec = typeof fx === "number" ? fxIndex.PAD_FX[fx] : fxIndex.KNOB_FX.find((k: any) => k.name === fx);
    return spec.params.map((p: unknown) => p != null);
  },
);
const names = new Set<string>();
mkdirSync(join(out, "cases"), { recursive: true });
mkdirSync(join(out, "samples"), { recursive: true });
for (const [id, s] of Object.entries(synthetic)) writeFileSync(join(out, "samples", `${id}.f32`), interleaved(s));

const index = [];
let bytes = 0;
for (const c of cases) {
  if (names.has(c.name)) throw new Error(`${c.name}: duplicate name`);
  names.add(c.name);
  if (c.frames % BLOCK !== 0) throw new Error(`${c.name}: frames must be a multiple of ${BLOCK}`);
  if ((c.commands ?? []).some((k) => k.frame % BLOCK !== 0)) throw new Error(`${c.name}: commands must fall on block starts`);
  const fx = render(c, true);
  const bare = render(c, false);
  const p = peak(fx);
  if (c.silent && p !== 0) throw new Error(`${c.name}: expected silence, peak ${p}`);
  if (!c.silent && p < 1e-3) throw new Error(`${c.name}: render is silent`);
  const effect = maxDiff(fx, bare);
  if (c.same && effect !== 0) throw new Error(`${c.name}: expected the render without effects, differs by ${effect}`);
  if (!c.same && effect < 1e-3) throw new Error(`${c.name}: the effect changes the render by only ${effect}`);
  const tail = c.tailFrom === undefined ? null : peak(fx, c.tailFrom);
  if (tail !== null) {
    if (c.events.some((e) => e.frame >= c.tailFrom! - 2048)) throw new Error(`${c.name}: input must end before the tail`);
    if (tail < 1e-4) throw new Error(`${c.name}: no tail after frame ${c.tailFrom} (${tail})`);
    if (peak(bare, c.tailFrom) >= tail) throw new Error(`${c.name}: the tail is not the effect's`);
  }
  const pj = project(c);
  const json = {
    name: c.name,
    frames: c.frames,
    bpm: c.bpm ?? 120,
    kitVolumeDb: 0,
    mainVolume: 1,
    samples: Object.fromEntries(used(c).map((id) => [id, id in synthetic ? `samples/${id}.f32` : KIT_SAMPLES[id]])),
    pads: c.pads,
    events: c.events,
    changes: [],
    fx: { knobFx: pj.knobFx, padFx: pj.padFx, flexBeat: pj.flexBeat, compressor: pj.compressor },
    commands: c.commands ?? [],
    ticks: fx.ticks,
  };
  writeFileSync(join(out, "cases", `${c.name}.json`), JSON.stringify(json) + "\n");
  const raw = interleaved(fx);
  bytes += raw.length;
  writeFileSync(join(out, "cases", `${c.name}.f32`), raw);
  index.push({
    name: c.name,
    frames: c.frames,
    peak: Number(p.toPrecision(6)),
    vsBare: Number(effect.toPrecision(6)),
    ...(tail === null ? {} : { tail: Number(tail.toPrecision(6)) }),
  });
}

const doc = {
  source: term.source,
  sampleRate: SR,
  block: BLOCK,
  format: "raw little-endian f32, stereo interleaved",
  samples: "synthetic samples in samples/*.f32; kit samples are paths from the repository root",
  vsBare: "largest difference from the same render with no effects installed",
  cases: index,
};
writeFileSync(join(out, "index.json"), JSON.stringify(doc, null, 1) + "\n");
writeFileSync(join(out, "specs.json"), JSON.stringify(tables, null, 1) + "\n");
console.log(`${index.length} cases, ${(bytes / 1e6).toFixed(1)} MB, from term-mpc ${term.source.commit.slice(0, 12)} -> ${outArg}`);
