// Writes sequencer golden fixtures from term-mpc's own engine: renderOffline of stored
// sequences, and scripted sessions (commands before 256-frame blocks, every emitted edit kept).
// usage: node --experimental-strip-types scripts/golden/sessions.mts <term-mpc-dir> <out-dir>
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { CASES, LIBRARY, type SessionCase } from "./session-cases.mts";
import { open } from "./term.mts";

const [termDir, outArg] = process.argv.slice(2);
if (!termDir || !outArg) {
  console.error("usage: sessions.mts <term-mpc-dir> <out-dir>");
  process.exit(2);
}
const term = open(termDir);
const out = resolve(outArg);
const repo = resolve(new URL("../..", import.meta.url).pathname);

const { Engine, BLOCK } = await term.mod("engine/engine.ts");
const { installFx } = await term.mod("engine/fx/index.ts");
const { renderOffline } = await term.mod("engine/render.ts");
const { readProject } = await term.mod("model.ts");
const { readWav } = await term.mod("audiofile.ts");

type Stereo = { l: Float32Array; r: Float32Array };

function loadSample(path: string): Stereo {
  if (path.endsWith(".f32")) {
    const b = readFileSync(join(repo, path));
    const f = new Float32Array(b.buffer, b.byteOffset, b.length / 4);
    const l = new Float32Array(f.length / 2);
    const r = new Float32Array(f.length / 2);
    for (let i = 0; i < l.length; i++) {
      l[i] = f[2 * i];
      r[i] = f[2 * i + 1];
    }
    return { l, r };
  }
  const a = readWav(join(repo, path));
  if (!a) throw new Error(`${path}: not a 44.1 kHz WAV`);
  return { l: a.l, r: a.r };
}

/** A sparse version 3 file: term-mpc (and mpc-rs) fill every field left out with its default. */
function build(c: SessionCase) {
  const ids = [...new Set(Object.values(c.pads).map((pad) => pad.sample as string))].sort();
  const top = Math.max(0, ...Object.keys(c.sequences ?? {}).map(Number));
  const raw = {
    version: 3,
    name: c.name,
    metronome: "off",
    countIn: false,
    ...c.project,
    library: ids.map((id) => ({ id, path: LIBRARY[id] })),
    pads: Array.from({ length: 1 + Math.max(...Object.keys(c.pads).map(Number)) }, (_, i) => c.pads[i] ?? {}),
    sequences: Array.from({ length: top + 1 }, (_, i) => ({ bars: 1, ...c.sequences?.[i] })),
  };
  const file = join(out, `${c.name}.project.json`);
  writeFileSync(file, JSON.stringify(raw) + "\n");
  const loaded = readProject(file);
  if (!loaded.loaded || loaded.migrated) throw new Error(`${c.name}: term-mpc does not read the project as written`);
  return { project: loaded.project, ids };
}

/** Runs of silent frames are skipped: [zeros u32][count u32][count stereo f32 frames], repeated. */
function encode(a: Stereo): Buffer {
  const parts: Buffer[] = [];
  let i = 0;
  const n = a.l.length;
  while (i < n) {
    let z = 0;
    while (i + z < n && a.l[i + z] === 0 && a.r[i + z] === 0) z++;
    let k = 0;
    while (i + z + k < n && !(a.l[i + z + k] === 0 && a.r[i + z + k] === 0)) k++;
    const b = Buffer.alloc(8 + k * 8);
    b.writeUInt32LE(z, 0);
    b.writeUInt32LE(k, 4);
    for (let j = 0; j < k; j++) {
      b.writeFloatLE(a.l[i + z + j], 8 + j * 8);
      b.writeFloatLE(a.r[i + z + j], 12 + j * 8);
    }
    parts.push(b);
    i += z + k;
  }
  return Buffer.concat(parts);
}

function session(c: SessionCase, project: object, samples: [string, Stereo][]) {
  const e = new Engine();
  installFx(e);
  for (const [id, s] of samples) e.apply({ type: "loadSample", id, l: s.l, r: s.r });
  e.apply({ type: "setProject", project: structuredClone(project) });
  const blocks = c.blocks ?? 0;
  const l = new Float32Array(blocks * BLOCK);
  const r = new Float32Array(blocks * BLOCK);
  const bl = new Float32Array(BLOCK);
  const br = new Float32Array(BLOCK);
  const events: object[] = [];
  const states: object[] = [];
  for (let k = 0; k < blocks; k++) {
    for (const s of c.steps ?? []) if (s.at === k) e.apply(structuredClone(s.cmd));
    e.process(bl, br, BLOCK);
    l.set(bl, k * BLOCK);
    r.set(br, k * BLOCK);
    for (const ev of e.drain()) if (["note", "auto", "erase"].includes(ev.type)) events.push({ block: k, ...ev });
    const st = e.status();
    states.push([st.tick, st.playing, st.recording, st.countIn, st.armed, st.sequence, st.queued, st.bpm]);
  }
  return { audio: { l, r }, events, states };
}

const peak = (a: Stereo) => a.l.reduce((m, x, i) => Math.max(m, Math.abs(x), Math.abs(a.r[i])), 0);

mkdirSync(out, { recursive: true });
const index = [];
for (const c of CASES) {
  const { project, ids } = build(c);
  const samples = ids.map((id) => [id, loadSample(LIBRARY[id])] as [string, Stereo]);
  let audio: Stereo;
  let events: object[] = [];
  let states: object[] = [];
  if (c.offline !== undefined) {
    const res = renderOffline(project, samples, { sequence: c.offline });
    audio = { l: res.l, r: res.r };
  } else {
    ({ audio, events, states } = session(c, project, samples));
  }
  const p = peak(audio);
  if (p < 1e-3) throw new Error(`${c.name}: render is silent`);
  if (c.name.startsWith("rec") && !events.some((e: any) => e.type === "note")) throw new Error(`${c.name}: nothing recorded`);
  const doc = {
    name: c.name,
    offline: c.offline ?? null,
    frames: audio.l.length,
    steps: c.steps ?? [],
    events,
    states,
  };
  writeFileSync(join(out, `${c.name}.json`), JSON.stringify(doc) + "\n");
  writeFileSync(join(out, `${c.name}.audio`), encode(audio));
  index.push({ name: c.name, frames: audio.l.length, peak: Number(p.toPrecision(6)), events: events.length });
}
writeFileSync(
  join(out, "index.json"),
  JSON.stringify(
    {
      source: term.source,
      block: BLOCK,
      audio: "runs of [silent frames u32 LE][n u32 LE][n stereo frames, f32 LE interleaved]",
      states: "per block after it: [tick, playing, recording, countIn, armed, sequence, queued, bpm]",
      cases: index,
    },
    null,
    1,
  ) + "\n",
);
console.log(`${index.length} sequencer cases from term-mpc ${term.source.commit.slice(0, 12)} -> ${outArg}`);
