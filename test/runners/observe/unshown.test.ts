import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

// Row 032-1424: a listing of a folder that the run also wrote is in no field. A test that leaves a
// folder from `mkdtemp` there finds it in the next run.
describe("observedInputs: made-up folders beside which the test saw nothing unsaid", {
  timeout: 60_000,
}, () => {
  const make = 'const d = fs.mkdtempSync("out/in/t-"); fs.writeFileSync(`${d}/f`, "x");';
  const again = 'fs.mkdirSync("out/in", { recursive: true });';
  const above = 'fs.mkdirSync("out", { recursive: true });';
  const child = (code: string) =>
    `execFileSync(process.execPath, ["-e", ${JSON.stringify(`require("fs").${code}`)}]);`;
  it.each([
    [make, true],
    [`${again}${make}`, true],
    [`${again}${make} fs.readdirSync(d);`, true],
    [`${again}${make} fs.mkdtempSync(d + "/u-"); fs.readdirSync(d);`, true],
    // This one is in `directories`.
    [`${make} fs.readdirSync("out/in");`, true],
    [`${again}${make} fs.readdirSync("out");`, true],
    [`${again}${make} fs.readdirSync("out/in");`, undefined],
    [`${again} fs.readdirSync("out/in"); ${make}`, undefined],
    [`${again}${make} await fs.promises.readdir("out/in");`, undefined],
    [`${again}${make} fs.opendirSync("out/in").closeSync();`, undefined],
    [`${again}${make} fs.globSync("out/in/*");`, undefined],
    [`${above}${make} fs.readdirSync("out", { recursive: true });`, undefined],
    [`${again}${make} await new Promise((r) => fs.glob("out/in/*", r));`, undefined],
    [`${again}${make} for await (const _ of fs.promises.glob("out/in/*"));`, undefined],
    [`${again}${make} fs.readdirSync(Buffer.from("out/in"));`, undefined],
    [`${again}${make} process.chdir("out"); fs.readdirSync("in"); process.chdir("..");`, undefined],
    [`${again}${make} fs.symlinkSync("out/in", "link"); fs.readdirSync("link");`, undefined],
    // The names come to the test by another folder.
    [`${make} fs.cpSync("out/in", "copy", { recursive: true });`, undefined],
    [`${make} await fs.promises.cp("out", "copy", { recursive: true });`, undefined],
    [`${make} fs.renameSync("out/in", "moved"); fs.renameSync("moved", "out/in");`, undefined],
    [`${make} fs.watch("out/in").close();`, undefined],
    // Not of the folder that lies around it.
    [`${make} fs.cpSync(d, "copy", { recursive: true }); fs.renameSync("copy", "moved");`, true],
    [`${make} fs.writeFileSync("a", ""); fs.renameSync("a", "out/b");`, true],
    // Nobody knows what these looked at, also if one of them says so.
    [`${make} ${child('readdirSync("out/in")')}`, undefined],
    [`${make} ${child('existsSync("x")')}`, undefined],
    [`${make} execFileSync("ls", ["out/in"]);`, undefined],
    [`${make} execSync("true");`, undefined],
    [`${make} spawnSync("true");`, undefined],
    [`${make} await new Promise((r) => exec("true", r));`, undefined],
    [`${make} await new Worker("1", { eval: true }).terminate();`, undefined],
    [`${make} await new Worker("1", { eval: true, env: SHARE_ENV }).terminate();`, undefined],
  ])("%s", (body, unshown) => {
    const seen = observe({
      "main.mjs": `import fs from "node:fs"; import { exec, execFileSync, execSync, spawnSync } from "node:child_process"; import { SHARE_ENV, Worker } from "node:worker_threads"; ${body} fs.existsSync(d + "/f"); process.stdout.write(d);`,
      "out/in/old": "x",
    });
    expect(seen.inputs[0]?.temporary).toContain(seen.stdout);
    expect(seen.inputs[0]?.unshown).toBe(unshown);
  });

  it("is not there without such a folder", () => {
    const seen = observe({
      "main.mjs": 'import fs from "node:fs"; fs.mkdirSync("out"); fs.existsSync("out/f");',
    });
    expect(seen.inputs[0]).not.toHaveProperty("unshown");
  });
});
