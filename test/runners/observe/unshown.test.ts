import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

// Row 032-1424: a listing of a folder that the run also wrote is in no field. A test that leaves a
// folder from `mkdtemp` there finds it in the next run.
describe("observedInputs: made-up folders that no left-out listing shows", {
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
    [`${again}${make} ${child('readdirSync("out/in")')}`, undefined],
    [
      `${make} ${child('mkdirSync("out/in",{recursive:true})')} fs.readdirSync("out/in");`,
      undefined,
    ],
  ])("%s", (body, unshown) => {
    const seen = observe({
      "main.mjs": `import fs from "node:fs"; import { execFileSync } from "node:child_process"; ${body} fs.existsSync(d + "/f"); process.stdout.write(d);`,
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
