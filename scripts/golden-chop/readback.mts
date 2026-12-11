// Reads the WAVs mpc-rs wrote (crates/mpc-core/examples/sample_wavs.rs) with term-mpc's loader.
// usage: node --experimental-strip-types scripts/golden-chop/readback.mts <term-mpc-dir> <wav-dir>
// Each file must load directly (no ffmpeg), hold the same frames, and be byte for byte what
// term-mpc's own encoder writes for the same floats.
import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { open } from "../golden/term.mts";

const [termDir, dirArg] = process.argv.slice(2);
if (!termDir || !dirArg) {
  console.error("usage: readback.mts <term-mpc-dir> <wav-dir>");
  process.exit(2);
}
const term = open(termDir);
const { readWav, encodeWav24 } = await term.mod("audiofile.ts");
const dir = resolve(dirArg);

const wavs = readdirSync(dir).filter((f) => f.endsWith(".wav")).sort();
if (wavs.length === 0) throw new Error(`no WAVs in ${dir}`);
for (const file of wavs) {
  const raw = readFileSync(join(dir, file.replace(/\.wav$/, ".f32")));
  const frames = raw.length / 8;
  const l = new Float32Array(frames);
  const r = new Float32Array(frames);
  for (let i = 0; i < frames; i++) {
    l[i] = raw.readFloatLE(i * 8);
    r[i] = raw.readFloatLE(i * 8 + 4);
  }
  const audio = readWav(join(dir, file));
  if (!audio) throw new Error(`${file}: term-mpc's loader refused it`);
  if (audio.frames !== frames) throw new Error(`${file}: ${audio.frames} frames, wrote ${frames}`);
  let worst = 0;
  for (let i = 0; i < frames; i++) {
    const cl = Math.max(-1, Math.min(1, l[i]));
    const cr = Math.max(-1, Math.min(1, r[i]));
    worst = Math.max(worst, Math.abs(audio.l[i] - cl), Math.abs(audio.r[i] - cr));
  }
  if (worst > 2 / 8388607) throw new Error(`${file}: read back off by ${worst}`);
  if (!encodeWav24(l, r).equals(readFileSync(join(dir, file)))) throw new Error(`${file}: bytes differ from term-mpc's encoder`);
  console.log(`ok ${file}: ${frames} frames, worst ${worst.toExponential(2)}`);
}
