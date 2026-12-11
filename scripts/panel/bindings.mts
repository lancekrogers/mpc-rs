// Exports term-mpc's control table (src/ui/bindings.ts) as JSON for the panel's table test.
// usage: node --experimental-strip-types scripts/panel/bindings.mts <term-mpc-dir> <out.json>
import { writeFileSync } from "node:fs";
import { open } from "../golden/term.mts";

const [termDir, out] = process.argv.slice(2);
if (!termDir || !out) {
  console.error("usage: bindings.mts <term-mpc-dir> <out.json>");
  process.exit(2);
}
const term = open(termDir);
const { BINDINGS } = await term.mod("ui/bindings.ts");
const fields = ["id", "group", "label", "shiftLabel", "short", "keys", "shiftKeys", "turn", "action", "shiftAction", "turnAction", "arg", "modifier", "panel", "help"];
const bindings = BINDINGS.map((b: Record<string, unknown>) => Object.fromEntries(fields.filter((f) => b[f] !== undefined).map((f) => [f, b[f]])));
writeFileSync(out, `${JSON.stringify({ source: term.source, bindings }, null, 1)}\n`);
console.log(`${bindings.length} controls -> ${out}`);
