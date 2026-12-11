// Writes song and export golden fixtures from term-mpc's own code: scripted song sessions on
// its Engine, renderOffline of songs and sequences, exportSong WAV files, and song edits.
// usage: node --experimental-strip-types scripts/golden/song.mts <term-mpc-dir> <out-dir> <scratch-dir>
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { LIBRARY } from "./session-cases.mts";
import { CASES, type SongCase } from "./song-cases.mts";
import { open } from "./term.mts";

const [termDir, outArg, scratchArg] = process.argv.slice(2);
if (!termDir || !outArg || !scratchArg) {
  console.error("usage: song.mts <term-mpc-dir> <out-dir> <scratch-dir>");
  process.exit(2);
}
const term = open(termDir);
const out = resolve(outArg);
mkdirSync(resolve(scratchArg), { recursive: true });
// A new empty folder per run: export names never meet an earlier run's files.
const scratch = mkdtempSync(join(resolve(scratchArg), "run-"));
const repo = resolve(new URL("../..", import.meta.url).pathname);

const { Engine, BLOCK } = await term.mod("engine/engine.ts");
const { installFx } = await term.mod("engine/fx/index.ts");
const { renderOffline, exportSong, exportPath } = await term.mod("engine/render.ts");
const { readProject, newProject, defaultSequence, songInsert, songRemove, songToSequence, nextFreeSequence } = await term.mod("model.ts");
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
function build(c: SongCase) {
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

function session(c: SongCase, project: object, samples: [string, Stereo][]) {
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
    states.push([st.tick, st.playing, st.recording, st.countIn, st.armed, st.sequence, st.queued, st.bpm, st.songPos]);
  }
  return { audio: { l, r }, events, states };
}

const peak = (a: Stereo) => a.l.reduce((m, x, i) => Math.max(m, Math.abs(x), Math.abs(a.r[i])), 0);

/** Song edits through term-mpc's own functions. */
function edits() {
  const lists = [[], [4], [0, 1, 2], [3, 3, 7, 1]];
  const insert = [];
  const remove = [];
  for (const song of lists) {
    for (const cursor of [0, 1, 2, 3, 9]) {
      insert.push({ song, cursor, seq: 5, out: songInsert(song, cursor, 5) });
      remove.push({ song, cursor, out: songRemove(song, cursor) });
    }
  }
  const joins = [];
  const a = newProject("join");
  a.timeSig = [3, 4];
  a.sequences[0] = { ...defaultSequence(97.5), bars: 1, events: [{ tick: 0, pad: 0, vel: 100, dur: 240 }, { tick: 2879, pad: 1, vel: 90, dur: 9 }, { tick: 2880, pad: 2, vel: 80, dur: 240 }] };
  a.sequences[2] = {
    ...defaultSequence(150),
    bars: 2,
    events: [{ tick: 100, pad: 3, vel: 127, dur: 240, slice: 2 }, { tick: 0, pad: 4, vel: 50, dur: 480 }],
    automation: [{ tick: 50, pad: 3, param: "pan", value: 20 }, { tick: 9000, pad: 3, param: "pan", value: -20 }],
  };
  a.sequences[1] = { ...defaultSequence(), bars: 1, events: [{ tick: 10, pad: 9, vel: 9, dur: 9 }] };
  a.song = [2, 0, 2, 0];
  joins.push({ name: "join", project: a });
  const long = newProject("long");
  long.sequences[3] = { ...defaultSequence(88), bars: 128, events: [{ tick: 0, pad: 1, vel: 100, dur: 240 }, { tick: 128 * 3840 - 1, pad: 2, vel: 100, dur: 240 }] };
  long.song = Array(17).fill(3);
  joins.push({ name: "long", project: long });
  const empty = newProject("empty");
  joins.push({ name: "empty", project: empty });
  const names = ["My Song/1", "  a\u00e9\u{1f941}b//c  ", "...", "..x.y", "", "\ufeffz", "z".repeat(80), "a:*?b", "\u0085x\u0085", "\u2028 y\u3000"];
  const blank = join(scratch, "names");
  mkdirSync(blank, { recursive: true });
  return {
    names: names.map((name) => ({ name, file: basename(exportPath(blank, name)) })),
    insert,
    remove,
    free: joins.map((j) => nextFreeSequence(j.project, -1, j.project.song)),
    join: joins.map((j) => {
      const file = join(out, `edit_${j.name}.project.json`);
      writeFileSync(file, JSON.stringify(j.project) + "\n");
      const r = songToSequence(j.project);
      return { name: j.name, project: basename(file), index: r ? r.index : null, sequence: r ? r.project.sequences[r.index] : null };
    }),
  };
}

mkdirSync(out, { recursive: true });
const index = [];
for (const c of CASES) {
  const { project, ids } = build(c);
  const samples = ids.map((id) => [id, loadSample(LIBRARY[id])] as [string, Stereo]);
  let audio: Stereo | null = null;
  let events: object[] = [];
  let states: object[] = [];
  let musical: number | null = null;
  let file: string | null = null;
  if (c.kind === "session") ({ audio, events, states } = session(c, project, samples));
  else if (c.kind === "render") {
    const res = renderOffline(project, samples, c.render);
    audio = { l: res.l, r: res.r };
    musical = res.musicalFrames;
  } else {
    const dir = join(scratch, c.name);
    mkdirSync(dir, { recursive: true });
    for (const name of c.existing ?? []) writeFileSync(join(dir, name), "x");
    const path = await exportSong(structuredClone(project), samples, c.exportName, dir, { worker: false });
    file = basename(path);
    copyFileSync(path, join(out, `${c.name}.wav`));
    const wav = readWav(path);
    audio = wav ? { l: wav.l, r: wav.r } : { l: new Float32Array(0), r: new Float32Array(0) };
  }
  const p = peak(audio);
  if (c.silent ? p !== 0 : p < 1e-3) throw new Error(`${c.name}: render peak ${p}`);
  if (c.name.includes("limiter") || c.name.includes("loud")) {
    // 20 dB down the limiter stays out; 20 dB up again that mix would pass full scale.
    const quiet = peak(renderOffline({ ...project, kitVolumeDb: project.kitVolumeDb - 20 }, samples, { song: true }));
    if (!(p > 0.85 && p <= 1 && quiet * 10 > 1.2)) throw new Error(`${c.name}: the limiter did not engage (peak ${p}, 20 dB down ${quiet})`);
  }
  if (c.name.includes("record") && !events.some((e: any) => e.type === "note")) throw new Error(`${c.name}: nothing recorded`);
  if (c.name.startsWith("ses_") && !(states as any[]).some((s) => s[8] >= 0)) throw new Error(`${c.name}: the song never played`);
  const doc = { name: c.name, kind: c.kind, frames: audio.l.length, render: c.render ?? null, musical, export: c.exportName ?? null, existing: c.existing ?? [], file, steps: c.steps ?? [], events, states };
  writeFileSync(join(out, `${c.name}.json`), JSON.stringify(doc) + "\n");
  if (c.kind !== "export") writeFileSync(join(out, `${c.name}.audio`), encode(audio));
  index.push({ name: c.name, kind: c.kind, frames: audio.l.length, peak: Number(p.toPrecision(6)), events: events.length });
}
writeFileSync(join(out, "edits.json"), JSON.stringify(edits()) + "\n");
writeFileSync(
  join(out, "index.json"),
  JSON.stringify(
    {
      source: term.source,
      block: BLOCK,
      audio: "runs of [silent frames u32 LE][n u32 LE][n stereo frames, f32 LE interleaved]",
      states: "per block after it: [tick, playing, recording, countIn, armed, sequence, queued, bpm, songPos]",
      exports: "<case>.wav is the file term-mpc's exportSong wrote; `file` is the name it chose",
      cases: index,
    },
    null,
    1,
  ) + "\n",
);
console.log(`${index.length} song cases from term-mpc ${term.source.commit.slice(0, 12)} -> ${outArg}`);
