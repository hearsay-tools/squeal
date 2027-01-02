import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

// Row 032-1424: a test that leaves `out/run-<time>` behind finds the last one beside its own. What
// it asked there says whether that matters to it.
describe("observedInputs: names beside a folder that the test made", { timeout: 60_000 }, () => {
  const row = (body: string) =>
    observe({
      "main.mjs": `import fs from "node:fs"; import { execFileSync } from "node:child_process"; ${body} fs.existsSync("out/new/none");`,
      "out/one": "x",
      "out/two/f": "x",
      "out/two/m.mjs": "",
    }).inputs[0];
  const make = 'fs.mkdirSync("out/new");';
  it.each([
    [make, []],
    [`fs.mkdirSync("out", { recursive: true }); ${make}`, []],
    [`${make} fs.mkdirSync("out/new/in"); fs.readdirSync("out/new");`, []],
    [`${make} const d = fs.mkdtempSync("out/t-"); fs.writeFileSync(d + "/f", "");`, []],
    [`fs.statSync("out/one"); ${make}`, ["out/one"]],
    [`fs.existsSync("out/two"); ${make}`, ["out/two"]],
    [`fs.existsSync("out/three"); ${make}`, ["out/three"]],
    [`fs.readFileSync("out/two/f"); ${make}`, ["out/two"]],
    [`fs.readdirSync("out/two"); ${make}`, ["out/two"]],
    [`fs.openSync("out/one"); ${make}`, ["out/one"]],
    [`${make} await import("./out/two/m.mjs");`, ["out/two"]],
    [`${make} await import("./out/three.mjs").catch(() => {});`, ["out/three.mjs"]],
    [`try { fs.mkdirSync("out/two"); } catch {} ${make}`, ["out/two"]],
    [`fs.mkdirSync("out/two", { recursive: true }); ${make}`, ["out/two"]],
    [`await fs.promises.mkdir("out/two").catch(() => {}); ${make}`, ["out/two"]],
    [`${make} fs.writeFileSync("out/w", ""); fs.rmSync("out/two/f");`, ["out/two", "out/w"]],
  ])("%s", (body, beside) => {
    const seen = row(body);
    expect(seen?.made).toContain("out/new");
    expect(seen?.beside).toEqual(beside);
  });

  it.each([
    `${make} fs.readdirSync("out");`,
    `fs.mkdirSync("out", { recursive: true }); ${make} fs.readdirSync("out");`,
    `${make} fs.readdirSync(".", { recursive: true });`,
    `${make} fs.globSync("out/*");`,
    `${make} fs.cpSync("out", "copy", { recursive: true });`,
    `${make} execFileSync("ls", ["out"]);`,
    `${make} for (let i = 0; i < 65; i++) fs.existsSync("out/" + i);`,
  ])("nobody knows: %s", (body) => {
    const seen = row(body);
    expect(seen?.made).toContain("out/new");
    expect(seen).not.toHaveProperty("beside");
  });
});
