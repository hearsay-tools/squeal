import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

/*
 * Row 032-886: a test makes a folder, loads it and removes it. Node looks for more names than
 * it finds. Only of these is it known that the test saw nothing there.
 */
const run = (...lines: string[]) =>
  observe(
    {
      "keep/x": "",
      "lib/box/index.js": "",
      "main.cjs": [
        'const fs = require("node:fs");',
        'const { execFileSync } = require("node:child_process");',
        "const load = (d) => require(__dirname + '/' + d);",
        "const make = (d) => { fs.mkdirSync(d, { recursive: true }); fs.writeFileSync(d + '/index.js', ''); };",
        ...lines,
      ].join("\n"),
    },
    "main.cjs",
  );
const row = (seen: ReturnType<typeof run>) => seen.inputs[0];
const beside = (d: string) => [`${d}.js`, `${d}.json`, `${d}.node`];

describe("observedInputs: names that a load looked for in vain", { timeout: 60_000 }, () => {
  it("are absent, and reads as before", () => {
    const seen = run('make("t/box"); load("t/box"); fs.rmSync("t", { recursive: true });');
    const names = [...beside("t/box"), "t/box/package.json"];
    expect(row(seen)?.absent).toEqual(names);
    expect(row(seen)?.paths).toEqual(expect.arrayContaining(names));
    expect(row(seen)?.temporary).toBeUndefined();
  });

  it("have a name as random as the folder that `mkdtemp` made", () => {
    const seen = run(
      'const d = fs.mkdtempSync("s-"); make(d); load(d); make(d + "/in"); load(d + "/in");',
      "process.stdout.write(d);",
    );
    const d = seen.stdout;
    expect(row(seen)?.absent).toEqual(
      expect.arrayContaining([...beside(d), `${d}/package.json`, ...beside(`${d}/in`)]),
    );
    expect(row(seen)?.temporary).toEqual(expect.arrayContaining([d, ...beside(d)]));
  });

  it.each([
    ["that is there", 'load("lib/box");', "lib/box/index.js"],
    ["of another read", 'load("lib/box"); fs.existsSync("lib/box.js");', "lib/box.js"],
    [
      "of a child's read",
      'load("lib/box"); execFileSync(process.execPath, ["-e", "try{fs.readFileSync(\'lib/box.js\')}catch{}"]);',
      "lib/box.js",
    ],
    [
      "that a child made and the test read",
      'load("lib/box"); execFileSync("cp", ["lib/box/index.js", "lib/box.json"]); fs.readFileSync("lib/box.json");',
      "lib/box.json",
    ],
  ])("are not absent if one is a name %s", (_, lines, name) => {
    const seen = row(run(lines));
    expect(seen?.paths).toContain(name);
    expect(seen?.absent).not.toContain(name);
    expect(seen?.absent).toContain("lib/box.node");
  });

  it("are rewritten if the run wrote one", () => {
    const seen = row(run('load("lib/box"); fs.writeFileSync("lib/box.js", "");'));
    expect(seen?.rewritten).toEqual(["lib/box.js"]);
    expect(seen?.absent).not.toContain("lib/box.js");
  });
});
