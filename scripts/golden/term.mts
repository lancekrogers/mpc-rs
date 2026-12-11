// A term-mpc checkout to import modules from: refuses local changes unless --allow-dirty.
import { execFileSync } from "node:child_process";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

export interface Term {
  dir: string;
  source: { project: string; commit: string; dirty?: true };
  mod(path: string): Promise<any>;
}

export function open(termDir: string): Term {
  const dir = resolve(termDir);
  const git = (...args: string[]) => execFileSync("git", ["-C", dir, ...args], { encoding: "utf8" }).trim();
  const commit = git("rev-parse", "HEAD");
  const dirty = git("status", "--porcelain") !== "";
  if (dirty && !process.argv.includes("--allow-dirty")) {
    console.error("term-mpc checkout has local changes; commit them or pass --allow-dirty");
    process.exit(1);
  }
  return {
    dir,
    source: dirty ? { project: "term-mpc", commit, dirty: true } : { project: "term-mpc", commit },
    mod: (p: string) => import(pathToFileURL(join(dir, "src", p)).href),
  };
}
