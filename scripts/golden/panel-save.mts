// Reads a project the panel saved (crates/mpc-app/src/panel/engine/tests/term_mpc.rs) with
// term-mpc's own loader, then saves and reads it again in term-mpc.
// usage: node --experimental-strip-types scripts/golden/panel-save.mts <term-mpc-dir> <fixture project.json> <saved-dir>
import assert from "node:assert";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { open } from "./term.mts";

const [termDir, fixtureArg, savedArg] = process.argv.slice(2);
if (!termDir || !fixtureArg || !savedArg) {
  console.error("usage: panel-save.mts <term-mpc-dir> <fixture project.json> <saved-dir>");
  process.exit(2);
}
const term = open(termDir);
const { readProject, saveProject } = await term.mod("model.ts");
const saved = join(resolve(savedArg), "project.json");
const original = readProject(resolve(fixtureArg));
const panel = readProject(saved);
const raw = JSON.parse(readFileSync(saved, "utf8"));

let failed = 0;
function check(name: string, f: () => void): void {
  try {
    f();
    console.log(`ok    ${name}`);
  } catch (err) {
    failed++;
    console.log(`FAIL  ${name}: ${(err as Error).message.split("\n").slice(0, 12).join("\n")}`);
  }
}

check("term-mpc loads the panel's file as version 3", () => {
  assert.ok(panel.loaded, "not loaded");
  assert.ok(!panel.migrated, "migrated");
  assert.strictEqual(panel.project.pads.length, original.project.pads.length);
  assert.deepStrictEqual(panel.project.sequences, original.project.sequences, "sequences");
  assert.deepStrictEqual(panel.project.library, original.project.library, "library");
});

check("term-mpc reads the takeover modes the panel set", () => {
  assert.deepStrictEqual(panel.project.takeover, raw.takeover);
  assert.strictEqual(panel.project.takeover.fader, "scaled");
});

check("app settings reach term-mpc, the unknown one included", () => {
  for (const key of ["midi", "touch", "zzOther"]) assert.ok(key in panel.extra, `app.${key} missing`);
  assert.strictEqual(panel.extra.zzOther, "left alone");
});

check("the panel's file keeps the top-level keys it does not know", () => {
  for (const key of ["zzFuture", "takeover", "record"]) assert.ok(key in raw, `${key} missing`);
});

check("app settings survive a save in term-mpc", () => {
  const again = `${saved}.term-mpc.json`;
  saveProject(again, panel.project, panel.extra);
  const back = readProject(again);
  assert.ok(back.loaded);
  assert.deepStrictEqual(back.extra, panel.extra);
  assert.deepStrictEqual(back.project, panel.project);
  const kept = Object.keys(JSON.parse(readFileSync(again, "utf8")));
  const dropped = ["zzFuture", "takeover", "record"].filter((k) => !kept.includes(k));
  if (dropped.length > 0) console.log(`note  term-mpc's own save drops top-level keys it does not model: ${dropped.join(", ")}`);
  const rec = JSON.parse(readFileSync(again, "utf8")).record ?? {};
  if (!("channels" in rec)) console.log("note  term-mpc's own save drops record.channels (the panel's input channels)");
});

console.log(`${failed === 0 ? "ok" : "FAIL"}  panel-saved project read by term-mpc ${term.source.commit.slice(0, 12)}`);
process.exit(failed > 0 ? 1 : 0);
