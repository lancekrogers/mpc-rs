// Writes golden renders from term-mpc's own engine.
// usage: node --experimental-strip-types scripts/golden/golden.mts <term-mpc-dir> <out-dir>
// Imports the engine modules directly: no sink, no audio device, nothing written into term-mpc.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { CASES, type Case, type Event, KIT_SAMPLES, SR, type Stereo, syntheticSamples } from "./cases.mts";

const [termDir, outArg] = process.argv.slice(2);
if (!termDir || !outArg) {
  console.error("usage: golden.mts <term-mpc-dir> <out-dir>");
  process.exit(2);
}
const term = resolve(termDir);
const out = resolve(outArg);
const repo = resolve(new URL("../..", import.meta.url).pathname);
const mod = (p: string) => import(pathToFileURL(join(term, "src", p)).href);

const git = (...args: string[]) => execFileSync("git", ["-C", term, ...args], { encoding: "utf8" }).trim();
const commit = git("rev-parse", "HEAD");
const dirty = git("status", "--porcelain") !== "";
if (dirty && !process.argv.includes("--allow-dirty")) {
  console.error(`term-mpc checkout has local changes; commit them or pass --allow-dirty`);
  process.exit(1);
}

const { Engine, BLOCK } = await mod("engine/engine.ts");
const { installFx } = await mod("engine/fx/index.ts");
const { renderOffline } = await mod("engine/render.ts");
const { newProject, validPad } = await mod("model.ts");
const { readWav } = await mod("audiofile.ts");
const { SR: TERM_SR } = await mod("engine/dsp.ts");
if (TERM_SR !== SR) throw new Error(`term-mpc runs at ${TERM_SR} Hz, cases assume ${SR}`);

const synthetic = syntheticSamples();
const samples: Record<string, Stereo> = { ...synthetic };
for (const [id, path] of Object.entries(KIT_SAMPLES)) {
  const a = readWav(join(repo, path));
  if (!a) throw new Error(`${path}: not a 44.1 kHz WAV`);
  samples[id] = { l: a.l, r: a.r };
}

/** Feeds the case's hits to the engine at exact frames, in the same block loop renderOffline uses. */
class Hits {
  private events: Event[];
  constructor(events: Event[]) {
    this.events = events.map((e, i) => ({ e, i })).sort((a, b) => a.e.frame - b.e.frame || a.i - b.i).map((x) => x.e);
  }
  block(start: number, frames: number, sink: any): void {
    for (const e of this.events) {
      if (e.frame < start || e.frame >= start + frames) continue;
      if (e.up) sink.padUp(e.frame - start, e.pad);
      else sink.padDown(e.frame - start, e.pad, e.vel ?? 127);
    }
  }
  state() {
    return { tick: 0, playing: false, recording: false, countIn: false, sequence: 0, queued: -1, songPos: 0, armed: false, bpm: 120, length: 3840, noteRepeat: false, seqRecall: false, cmdId: 0 };
  }
}

function project(c: Case, pads: Case["pads"]) {
  const p = newProject("golden");
  p.bpm = c.bpm ?? 120;
  p.kitVolumeDb = c.kitVolumeDb ?? 0;
  p.mainVolume = c.mainVolume ?? 1;
  p.metronome = "off";
  p.countIn = false;
  for (const [i, raw] of Object.entries(pads)) p.pads[Number(i)] = validPad(raw);
  return p;
}

function used(pads: Case["pads"]): string[] {
  return [...new Set(Object.values(pads).map((p) => p.sample as string))].sort();
}

function render(c: Case, pads: Case["pads"], fx: boolean): Stereo {
  const e = new Engine();
  if (fx) installFx(e);
  e.setSequencer(new Hits(c.events));
  for (const id of used(pads)) e.apply({ type: "loadSample", id, l: samples[id].l, r: samples[id].r });
  e.apply({ type: "setProject", project: project(c, pads) });
  const l = new Float32Array(c.frames);
  const r = new Float32Array(c.frames);
  const bl = new Float32Array(BLOCK);
  const br = new Float32Array(BLOCK);
  for (let done = 0; done < c.frames; done += BLOCK) {
    for (const ch of c.changes ?? []) if (ch.frame === done) e.apply({ type: "setPad", pad: ch.pad, params: ch.set });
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
const peak = (a: Stereo) => maxDiff(a, { l: new Float32Array(a.l.length), r: new Float32Array(a.r.length) });

function interleaved(a: Stereo): Buffer {
  const buf = Buffer.alloc(a.l.length * 8);
  for (let i = 0; i < a.l.length; i++) {
    buf.writeFloatLE(a.l[i], i * 8);
    buf.writeFloatLE(a.r[i], i * 8 + 4);
  }
  return buf;
}

/** The driver must agree with renderOffline itself: the Basic Kit's own sequence, rendered both ways. */
function checkAgainstRenderOffline(): void {
  const kit = JSON.parse(readFileSync(join(repo, "kits/basic/project.json"), "utf8"));
  const pads: Case["pads"] = Object.fromEntries(kit.pads.map((p: object, i: number) => [i, p]));
  const p = project({ name: "", frames: 0, pads, events: [] }, pads);
  p.sequences[0] = { bars: kit.sequences[0].bars, bpm: 120, events: kit.sequences[0].events, automation: [] };
  const ref = renderOffline(p, Object.entries(samples), { sequence: 0 });
  const fpt = (60 * SR) / (120 * 960);
  const events: Event[] = kit.sequences[0].events.map((e: { tick: number; pad: number; vel: number }) => ({
    frame: Math.ceil(e.tick * fpt - 1e-6),
    pad: e.pad,
    vel: e.vel,
  }));
  const mine = render({ name: "", frames: ref.frames, pads, events }, pads, true);
  const d = maxDiff(mine, ref);
  if (d !== 0) throw new Error(`driver differs from renderOffline by ${d}`);
}

checkAgainstRenderOffline();
mkdirSync(join(out, "cases"), { recursive: true });
mkdirSync(join(out, "samples"), { recursive: true });
for (const [id, s] of Object.entries(synthetic)) writeFileSync(join(out, "samples", `${id}.f32`), interleaved(s));

const index = [];
for (const c of CASES) {
  if (c.frames % 256 !== 0) throw new Error(`${c.name}: frames must be a multiple of 256`);
  if ((c.changes ?? []).some((ch) => ch.frame % BLOCK !== 0)) throw new Error(`${c.name}: changes must fall on block starts`);
  const withFx = render(c, c.pads, true);
  const bare = render(c, c.pads, false);
  if (maxDiff(withFx, bare) !== 0) throw new Error(`${c.name}: the effect slots change the render`);
  const p = peak(withFx);
  if (!c.silent && p < 1e-3) throw new Error(`${c.name}: render is silent`);
  if (c.silent && p !== 0) throw new Error(`${c.name}: expected silence, peak ${p}`);
  const plain = Object.fromEntries(Object.entries(c.pads).map(([i, pad]) => [i, { sample: pad.sample }]));
  const fullVel = c.events.map((e) => (e.up ? e : { ...e, vel: 127 }));
  const baseline = render({ ...c, events: fullVel, changes: undefined, bpm: undefined, kitVolumeDb: undefined, mainVolume: undefined }, plain, true);
  const effect = maxDiff(withFx, baseline);
  if (!c.name.startsWith("sine_default") && !c.name.startsWith("kit_bank") && !c.name.startsWith("poly") && effect < 1e-3) {
    throw new Error(`${c.name}: indistinguishable from default pads (${effect})`);
  }
  const sampleFiles = Object.fromEntries(
    used(c.pads).map((id) => [id, id in synthetic ? `samples/${id}.f32` : KIT_SAMPLES[id]]),
  );
  const json = {
    name: c.name,
    frames: c.frames,
    bpm: c.bpm ?? 120,
    kitVolumeDb: c.kitVolumeDb ?? 0,
    mainVolume: c.mainVolume ?? 1,
    samples: sampleFiles,
    pads: c.pads,
    events: c.events,
    changes: c.changes ?? [],
  };
  writeFileSync(join(out, "cases", `${c.name}.json`), JSON.stringify(json, null, 1) + "\n");
  writeFileSync(join(out, "cases", `${c.name}.f32`), interleaved(withFx));
  index.push({ name: c.name, frames: c.frames, peak: Number(p.toPrecision(6)), vsDefault: Number(effect.toPrecision(6)) });
}

const doc = {
  source: dirty ? { project: "term-mpc", commit, dirty: true } : { project: "term-mpc", commit },
  sampleRate: SR,
  block: BLOCK,
  format: "raw little-endian f32, stereo interleaved",
  samples: "synthetic samples in samples/*.f32; kit samples are paths from the repository root",
  cases: index,
};
writeFileSync(join(out, "index.json"), JSON.stringify(doc, null, 1) + "\n");
console.log(`${index.length} cases from term-mpc ${commit.slice(0, 12)} -> ${outArg}`);
