// Time Correct and ERASE + pad on the project fixtures' sequences, by term-mpc's own seqedit.
// usage: node --experimental-strip-types scripts/golden/seqedit.mts <term-mpc-dir> <fixtures/projects> <out.json>
import { readdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { open } from "./term.mts";

const [termDir, projectsArg, outArg] = process.argv.slice(2);
if (!termDir || !projectsArg || !outArg) {
  console.error("usage: seqedit.mts <term-mpc-dir> <fixtures/projects> <out.json>");
  process.exit(2);
}
const term = open(termDir);
const { readProject } = await term.mod("model.ts");
const { timeCorrect, erasePad } = await term.mod("seqedit.ts");

const OPS = [
  { q: "1/16", pads: null, shift: 0, swing: 50 },
  { q: "1/8", pads: null, shift: 0, swing: 66 },
  { q: "1/16", pads: [0, 2], shift: -37, swing: 75 },
  { q: "1/8T", pads: null, shift: 15, swing: 70 },
  { q: "1/32", pads: [1], shift: 240, swing: 58 },
];

const cases = [];
const dir = resolve(projectsArg);
for (const name of readdirSync(dir).sort()) {
  const p = readProject(join(dir, name, "project.json")).project;
  p.sequences.forEach((seq: any, i: number) => {
    if (seq.events.length === 0) return;
    const tickPad = (s: any) => s.events.map((e: any) => [e.tick, e.pad, e.vel, e.dur]);
    for (const op of OPS) {
      cases.push({ project: name, seq: i, op, events: tickPad(timeCorrect(seq, op.pads, op.q, op.shift, op.swing, p.timeSig)) });
    }
    const pad = seq.events[0].pad;
    cases.push({ project: name, seq: i, op: { erasePad: pad }, events: tickPad(erasePad(seq, pad)) });
  });
}
writeFileSync(resolve(outArg), JSON.stringify({ source: term.source, cases }) + "\n");
console.log(`${cases.length} sequence edits from term-mpc ${term.source.commit.slice(0, 12)} -> ${outArg}`);
