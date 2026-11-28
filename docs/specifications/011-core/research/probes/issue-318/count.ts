import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import os from "node:os";
import { transformSync, version as esbuildVersion } from "esbuild";
import { countFile } from "../../../../../../src/core/code/count/index.js";

const paths = execFileSync("rg", ["--files", "src"], { encoding: "utf8" }).trim().split("\n").sort();
const sizes = paths.map((path) => ({ path, lines: readFileSync(path, "utf8").split("\n").length - 1 }));
console.log(JSON.stringify({ kind: "environment", node: process.version, esbuild: esbuildVersion, cpus: os.availableParallelism(), load: os.loadavg() }));
for (const [scope, subset] of [["all", sizes], ["ts", sizes.filter((x) => x.path.endsWith(".ts"))], ["js-ts", sizes.filter((x) => /\.[cm]?[jt]sx?$/.test(x.path))]] as const) {
  console.log(JSON.stringify({ kind: "sizes", scope, files: subset.length, over300: subset.filter((x) => x.lines > 300).length, over500: subset.filter((x) => x.lines > 500).length }));
}
if (os.loadavg()[0] > os.availableParallelism()) {
  console.log("Parser probe skipped: one-minute load exceeds CPU count.");
  process.exit(0);
}
let parsed = 0;
let over20 = 0;
let atLeast20 = 0;
let over40 = 0;
for (const path of paths.filter((path) => /\.[cm]?[jt]sx?$/.test(path))) {
  const text = readFileSync(path, "utf8");
  const result = await countFile(text, "typescript");
  parsed++;
  for (const fn of result.functions) {
    if (fn.complexity >= 20) atLeast20++;
    if (fn.complexity > 20) over20++;
    if (fn.complexity > 40) {
      over40++;
      console.log(JSON.stringify({ kind: "complex", path, name: fn.qualifiedName, line: fn.range.startLine, cc: fn.complexity }));
    }
  }
  if (result.errors.length) {
    let syntax: string;
    try { transformSync(text, { loader: "ts", sourcefile: path }); syntax = "accepted"; }
    catch (error) { syntax = String(error); }
    console.log(JSON.stringify({ kind: "parse", path, errors: result.errors, esbuildSyntax: syntax, excerpts: result.errors.map((r) => text.split("\n").slice(r.startLine - 1, Math.min(r.endLine + 1, r.startLine + 3)).join("\n")) }));
  }
}
console.log(JSON.stringify({ kind: "totals", parsed, atLeast20, over20, over40, load: os.loadavg() }));
for (const name of ["unique", "values"]) {
  const input = `function f(size, ${name}) { while (size < ${name}.length) size *= 2; }`;
  const counted = await countFile(input, "typescript");
  transformSync(input, { loader: "ts" });
  console.log(JSON.stringify({ kind: "minimal", input, errors: counted.errors, esbuildSyntax: "accepted" }));
}
