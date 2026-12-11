// Reads projects mpc-rs saved (crates/mpc-core/examples/roundtrip.rs) with term-mpc's own loader.
// usage: node --experimental-strip-types scripts/golden/roundtrip.mts <term-mpc-dir> <fixtures/projects> <saved-dir>
// For each fixture: the file saved as read must load exactly as the original does, and the
// edited one exactly as the original with the same edits made in term-mpc's model.
import assert from "node:assert";
import { readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { open } from "./term.mts";

const [termDir, fixturesArg, savedArg] = process.argv.slice(2);
if (!termDir || !fixturesArg || !savedArg) {
  console.error("usage: roundtrip.mts <term-mpc-dir> <fixtures/projects> <saved-dir>");
  process.exit(2);
}
const term = open(termDir);
const { readProject } = await term.mod("model.ts");
const { insertSorted } = await term.mod("engine/reclog.ts");
const fixtures = resolve(fixturesArg);
const saved = resolve(savedArg);

function edit(p: any): void {
  p.name = "Edited in mpc-rs";
  p.bpm = 97.25;
  p.kitVolumeDb = -Infinity;
  p.pads[5].volumeDb = -Infinity;
  insertSorted(p.sequences[100].events, { tick: 480, pad: 17, vel: 90, dur: 120 });
  p.sequences[2].bars = 3;
  p.song = [3, 1, 4];
}

let failed = 0;
const names = readdirSync(fixtures, { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name).sort();
for (const name of names) {
  const original = readProject(join(fixtures, name, "project.json"));
  const plain = readProject(join(saved, name, "plain", "project.json"));
  const edited = readProject(join(saved, name, "edited", "project.json"));
  try {
    assert.ok(plain.loaded && edited.loaded, "term-mpc could not read the saved file");
    assert.ok(!plain.migrated && !edited.migrated, "saved files are version 3");
    assert.deepStrictEqual(plain.project, original.project, "saved as read");
    assert.deepStrictEqual(plain.extra, original.extra, "app settings");
    const want = structuredClone(original.project);
    edit(want);
    assert.deepStrictEqual(edited.project, want, "saved with edits");
    console.log(`ok    ${name}`);
  } catch (err) {
    failed++;
    console.log(`FAIL  ${name}: ${(err as Error).message.split("\n").slice(0, 12).join("\n")}`);
  }
}
console.log(`${names.length - failed}/${names.length} projects read back by term-mpc ${term.source.commit.slice(0, 12)}`);
process.exit(failed > 0 ? 1 : 0);
