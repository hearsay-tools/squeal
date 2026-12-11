import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { pathToFileURL } from "node:url";
import { describe, expect, it } from "vitest";
import { CI_RECORD_VARIABLE, ciHook } from "../../../src/runners/vitest/ci-record.js";
import { fill, temp } from "./ci-evidence-kit.js";

/*
 * Row 018-107 (c), cause group G4: the hook writes its own files (the
 * inspector watch's marker, its evidence) through `fs` taken before any
 * wrapper. A child whose command preloads a recorder of its own with
 * `--require` gets the hooks as `--require` too, ahead of it, so that
 * recorder sees none of the hook's files, as unrecorded it sees none.
 */

/** A recorder the child's command preloads: each `fs` write call's path, printed at exit. */
const SPY = `const fs = require("node:fs");
const seen = [];
for (const name of ["mkdirSync", "writeFileSync", "appendFileSync", "rmSync", "renameSync", "openSync"]) {
  const fn = fs[name];
  fs[name] = function (...args) { seen.push(name + " " + String(args[0])); return fn.apply(this, args); };
}
const write = fs.writeSync;
process.on("exit", () => write(1, JSON.stringify(seen)));
`;

const SCRIPT = `import { execFileSync } from "node:child_process";
process.stdout.write(execFileSync(process.execPath, ["--require", "./spy.cjs", "child.cjs"], { encoding: "utf8" }));
`;

describe("the hook's own files (row 018-107 (c))", () => {
  it("are never seen by a recorder the child's command preloads", () => {
    const root = join(temp(), "root");
    fill(root, { "script.mjs": SCRIPT, "spy.cjs": SPY, "child.cjs": "" });
    const out = temp();
    const raw = join(out, "raw");
    const evidence = join(out, "evidence");
    for (const dir of [raw, evidence]) mkdirSync(dir);
    const hook = ciHook() as string;
    const settings = {
      raw,
      evidence: { out: evidence, root, skip: [], format: "sha1" },
      hooks: [hook],
    };
    const env: NodeJS.ProcessEnv = {
      ...process.env,
      [CI_RECORD_VARIABLE]: JSON.stringify(settings),
    };
    delete env.NODE_OPTIONS;
    const args = [`--import=${pathToFileURL(hook).href}`, "script.mjs"];
    const printed = execFileSync(process.execPath, args, { cwd: root, env, encoding: "utf8" });
    expect(JSON.parse(printed).filter((call: string) => call.includes(out))).toEqual([]);
  });

  // The hook's own modules load before its evidence starts (cost, row 018-107): a process
  // that reads nothing of the project records nothing, also when the hook lies below the root.
  it("are not the evidence of a process that reads nothing", () => {
    const hook = ciHook() as string;
    const root = dirname(dirname(dirname(dirname(dirname(hook)))));
    const evidence = temp();
    const settings = { evidence: { out: evidence, root, skip: [], format: "sha1" }, hooks: [hook] };
    const env: NodeJS.ProcessEnv = {
      ...process.env,
      [CI_RECORD_VARIABLE]: JSON.stringify(settings),
    };
    delete env.NODE_OPTIONS;
    delete env.SQUEAL_OBSERVE;
    const child = 'require("node:child_process").execFileSync(process.execPath, ["-e", "1"])';
    const args = [`--import=${pathToFileURL(hook).href}`, "-e", child];
    execFileSync(process.execPath, args, { cwd: root, env });
    const read = readdirSync(evidence).flatMap((name) =>
      readFileSync(join(evidence, name), "utf8")
        .split("\n")
        .filter(Boolean)
        .flatMap((line) => Object.keys((JSON.parse(line) as { e?: object }).e ?? {})),
    );
    expect(relative(root, hook)).toBe("src/runners/vitest/ci-runtime/vitest-ci.cjs");
    expect(read).toEqual([]);
  });
});
