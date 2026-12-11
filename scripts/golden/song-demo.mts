// Exports a project's song with term-mpc's own exportSong and compares the WAV file with the
// one mpc-rs exported (crates/mpc-core/examples/export_song.rs) byte for byte.
// usage: node --experimental-strip-types scripts/golden/song-demo.mts <term-mpc-dir> <project-dir> <mpc-rs-wav> <out-dir>
import { existsSync, mkdirSync, mkdtempSync, readFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { open } from "./term.mts";

const [termDir, projectArg, mineArg, outArg] = process.argv.slice(2);
if (!termDir || !projectArg || !mineArg || !outArg) {
  console.error("usage: song-demo.mts <term-mpc-dir> <project-dir> <mpc-rs-wav> <out-dir>");
  process.exit(2);
}
const term = open(termDir);
const { readProject } = await term.mod("model.ts");
const { readWav } = await term.mod("audiofile.ts");
const { exportSong } = await term.mod("engine/render.ts");
const dir = resolve(projectArg);

const read = readProject(join(dir, "project.json"));
if (!read.loaded) throw new Error(`${dir}: term-mpc could not read the project`);
const p = read.project;
if (p.song.length === 0) throw new Error(`${dir}: no song`);
const fxOn = p.knobFx?.on === true || (p.padFx ?? []).some?.((f: { on?: boolean }) => f?.on === true);
if (fxOn) console.log("note: the project has effects on; mpc-rs has no effects yet");
const samples = p.library.map((e: { id: string; path: string }) => {
  const at = e.path.startsWith("./") ? join(dir, e.path) : existsSync(join(dir, e.path)) ? join(dir, e.path) : join(term.dir, e.path);
  const a = readWav(at);
  if (!a) throw new Error(`${e.path}: unreadable`);
  return [e.id, { l: a.l, r: a.r }];
});
mkdirSync(resolve(outArg), { recursive: true });
const out = mkdtempSync(join(resolve(outArg), "run-"));
const path = await exportSong(p, samples, p.name, out, { worker: false });
const theirs = readFileSync(path);
const mine = readFileSync(resolve(mineArg));
const same = Buffer.compare(theirs, mine) === 0;
let first = -1;
for (let i = 0; i < Math.min(theirs.length, mine.length) && !same; i++) if (theirs[i] !== mine[i]) { first = i; break; }
const secs = (theirs.length - 44) / 6 / 44100;
console.log(`${same ? "ok  " : "FAIL"}  ${basename(dir)}: song of ${p.song.length} entries, ${secs.toFixed(2)} s, ${theirs.length} bytes${same ? " identical" : `, mpc-rs ${mine.length} bytes, first difference at byte ${first}`} (term-mpc ${term.source.commit.slice(0, 12)})`);
process.exit(same ? 0 : 1);
