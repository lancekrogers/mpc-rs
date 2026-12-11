// Reads a project whose pad 1 plays a sample the panel moved into samples/drums
// (crates/mpc-app/src/panel/engine/tests/browser_files.rs) with term-mpc's folder loader.
// usage: node --experimental-strip-types scripts/golden/panel-folder.mts <term-mpc-dir> <saved-dir>
import assert from "node:assert";
import { existsSync } from "node:fs";
import { join, resolve } from "node:path";
import { open } from "./term.mts";

const [termDir, savedArg] = process.argv.slice(2);
if (!termDir || !savedArg) {
  console.error("usage: panel-folder.mts <term-mpc-dir> <saved-dir>");
  process.exit(2);
}
const term = open(termDir);
const { readFrom } = await term.mod("projects.ts");
const { readWav } = await term.mod("audiofile.ts");
const dir = resolve(savedArg);
const read = readFrom(dir);
assert.ok(read.loaded && !read.migrated, "term-mpc did not read the project as version 3");
const id = read.project.pads[0].sample;
const entry = read.project.library.find((e: { id: string }) => e.id === id);
assert.ok(entry, `pad 1's sample ${id} is not in the library`);
assert.strictEqual(entry.path, join(dir, "samples/drums/loose.wav"));
assert.ok(existsSync(entry.path), "the file is not there");
const wav = readWav(entry.path);
assert.ok(wav && wav.l.length === 2205, "term-mpc cannot read the moved sample");
console.log(`ok    a sample in samples/drums is read by term-mpc ${term.source.commit.slice(0, 12)}`);
