// Reads takes mpc-rs stored (crates/mpc-core/examples/take.rs) with term-mpc's own loaders.
// usage: node --experimental-strip-types scripts/capture/take.mts <term-mpc-dir> <out-dir>
// The project must load, each pad must point at its WAV through the library, and term-mpc's
// readWav must read it directly (it returns null for anything but 44.1 kHz PCM or float).
import assert from "node:assert";
import { existsSync, readFileSync } from "node:fs";
import { isAbsolute, join, resolve } from "node:path";
import { open } from "../golden/term.mts";

const [termDir, outArg] = process.argv.slice(2);
if (!termDir || !outArg) {
  console.error("usage: take.mts <term-mpc-dir> <out-dir>");
  process.exit(2);
}
const term = open(termDir);
const { readFrom } = await term.mod("projects.ts");
const { readWav } = await term.mod("audiofile.ts");
const out = resolve(outArg);
const expect = JSON.parse(readFileSync(join(out, "expect.json"), "utf8"));
const dir = join(out, "project");

function risingHz(x: Float32Array, rate: number): number {
  const at: number[] = [];
  for (let i = 0; i + 1 < x.length; i++) if (x[i] < 0 && x[i + 1] >= 0) at.push(i + x[i] / (x[i] - x[i + 1]));
  return ((at.length - 1) * rate) / (at[at.length - 1] - at[0]);
}

const loaded = readFrom(dir);
assert.ok(loaded.loaded, "term-mpc could not read project.json");
let checked = 0;
for (const want of expect.pads) {
  const pad = loaded.project.pads[want.pad];
  assert.ok(pad.sample, `pad ${want.pad} has no sample`);
  const entry = loaded.project.library.find((e: any) => e.id === pad.sample);
  assert.ok(entry, `library entry ${pad.sample}`);
  assert.ok(isAbsolute(entry.path) && existsSync(entry.path), `file ${entry.path}`);
  assert.equal(entry.path, join(dir, want.path.slice(2)));
  assert.equal(pad.start, 0);
  assert.equal(pad.end, 1);
  assert.equal(pad.chop.on, false);
  const audio = readWav(entry.path);
  assert.ok(audio, `readWav refused ${entry.path}`);
  assert.equal(audio.frames, want.frames);
  let peak = 0;
  for (let i = 0; i < audio.frames; i++) {
    assert.equal(audio.l[i], audio.r[i]);
    peak = Math.max(peak, Math.abs(audio.l[i]));
  }
  let line = `ok    pad ${want.pad}: ${want.path} ${audio.frames} frames at 44.1 kHz, peak ${peak.toFixed(4)}`;
  if (want.hz) {
    const gain = 10 ** (-30 / 20);
    const first = audio.l.findIndex((v: number) => Math.abs(v) >= gain);
    assert.ok(first > 0 && first <= Math.ceil((want.preRoll * 44100) / 48000) + 2, `first loud frame ${first}`);
    const hz = risingHz(audio.l.subarray(first), 44100);
    assert.ok(Math.abs(hz - want.hz) < 0.01, `${hz} Hz`);
    assert.ok(Math.abs(peak - 0.5) < 1e-3, `peak ${peak}`);
    line += `, ${hz.toFixed(4)} Hz, threshold crossed at frame ${first}`;
  }
  console.log(line);
  checked++;
}
console.log(`${checked}/${expect.pads.length} takes read back by term-mpc ${term.source.commit.slice(0, 12)}`);
