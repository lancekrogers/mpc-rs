// Renders a project mpc-rs recorded and saved (crates/mpc-core/examples/record_take.rs) with
// term-mpc's own loader and offline renderer, and compares it with mpc-rs's render.
// usage: node --experimental-strip-types scripts/golden/crossrender.mts <term-mpc-dir> <saved-dir> <sequence>
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { open } from "./term.mts";

const [termDir, savedArg, seqArg] = process.argv.slice(2);
if (!termDir || !savedArg || !seqArg) {
  console.error("usage: crossrender.mts <term-mpc-dir> <saved-dir> <sequence>");
  process.exit(2);
}
const MAX_ABS = 1e-6;
const MAX_RMS = 1e-7;
const term = open(termDir);
const { readProject } = await term.mod("model.ts");
const { readWav } = await term.mod("audiofile.ts");
const { renderOffline } = await term.mod("engine/render.ts");
const saved = resolve(savedArg);
const sequence = Number(seqArg);

const read = readProject(join(saved, "project.json"));
if (!read.loaded || read.migrated) throw new Error("term-mpc did not read the saved project as version 3");
const p = read.project;
const samples = p.library.map((e: { id: string; path: string }) => {
  const a = readWav(join(saved, e.path));
  if (!a) throw new Error(`${e.path}: unreadable`);
  return [e.id, { l: a.l, r: a.r }];
});
const ref = renderOffline(p, samples, { sequence });
const buf = readFileSync(join(saved, "mpc-rs.f32"));
const mine = new Float32Array(buf.buffer, buf.byteOffset, buf.length / 4);
if (mine.length !== ref.frames * 2) throw new Error(`length: mpc-rs ${mine.length / 2} frames, term-mpc ${ref.frames}`);
let max = 0;
let sq = 0;
for (let i = 0; i < ref.frames; i++) {
  for (const [ch, x] of [ref.l[i], ref.r[i]].entries()) {
    const d = Math.abs(mine[i * 2 + ch] - x);
    max = Math.max(max, d);
    sq += d * d;
  }
}
const rms = Math.sqrt(sq / (ref.frames * 2));
const notes = p.sequences[sequence].events.length;
const ok = max <= MAX_ABS && rms <= MAX_RMS && notes > 0;
console.log(`${ok ? "ok  " : "FAIL"}  ${notes} recorded notes, ${ref.frames} frames: max ${max.toExponential(3)} rms ${rms.toExponential(3)} (term-mpc ${term.source.commit.slice(0, 12)})`);
process.exit(ok ? 0 : 1);
