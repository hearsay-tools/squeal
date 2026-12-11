import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { fill, run, temp } from "./ci-evidence-kit.js";

/*
 * Row 018-107 (c): the hook's wrappers keep the source text of what they
 * wrap, so code that reads a function's parameters from its text (a test of
 * which `fs` arguments are paths, a fixture's parameter names) sees what it
 * sees unrecorded. `Function.prototype.toString` itself still reads as
 * native.
 */

const SCRIPT = `import fs from "node:fs";
import childProcess from "node:child_process";
const text = (fn) => Function.prototype.toString.call(fn);
const seen = {};
for (const name of ["symlinkSync", "readFileSync", "openSync", "readSync", "closeSync", "mkdtemp"]) {
  seen["fs." + name] = text(fs[name]);
}
seen["fs.promises.readFile"] = text(fs.promises.readFile);
seen.spawnSync = text(childProcess.spawnSync);
seen.spawn = text(childProcess.ChildProcess.prototype.spawn);
seen.toString = text(Function.prototype.toString);
seen.named = fs.symlinkSync.name + "/" + fs.symlinkSync.length;
seen.own = String(function own(a, b) { return a + b; });
process.stdout.write(JSON.stringify(seen));
`;

describe("the hook's wrappers keep the wrapped function's source text (row 018-107 (c))", () => {
  it("as unrecorded", () => {
    const root = join(temp(), "root");
    fill(root, { "script.mjs": SCRIPT });
    const plain = JSON.parse(run(root, {}));
    expect(plain.toString).toBe("function toString() { [native code] }");
    expect(plain["fs.symlinkSync"]).toMatch(/^function symlinkSync\(target, path/);
    expect(JSON.parse(run(root, { evidence: temp() }))).toEqual(plain);
  });
});
