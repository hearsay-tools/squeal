// 025-66: ff-ci setup and the scorecard that reads its cell.json, including pre-repair runs.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, expect, it } from "vitest";

// These standalone benchmark scripts have no TypeScript declarations.
const { cellValues } = await import("../../bench/summarize.mjs" as string);
const { ciImport } = await import("../../bench/ci-import.mjs" as string);
const tmp = mkdtempSync(join(tmpdir(), "ff-ci-"));
afterAll(() => rmSync(tmp, { recursive: true, force: true }));

function score(ci: unknown) {
  const cell = { daemonRss: {}, store: {}, phases: { sessions: [], upstream: { ci } } };
  writeFileSync(join(tmp, "cell.json"), JSON.stringify(cell));
  return cellValues(tmp).v as Record<string, number | null>;
}

type Options = { cwd?: string; env?: { CI?: string } };
async function fixture(fail?: string, part?: string, project = "squeal-bench-project") {
  const work = mkdtempSync(join(tmp, "work-"));
  const up = join(work, "upstream");
  const main = join(work, "wt0");
  mkdirSync(up);
  writeFileSync(join(up, "package.json"), JSON.stringify({ name: project }));
  const calls: string[] = [];
  const wait = async (ms: number) => {
    calls.push(`wait ${ms}`);
    await Promise.resolve();
    calls.push("settled");
  };
  async function run(cmd: string, args: string[], opts: Options = {}) {
    const step = cmd === "cp" ? "copy" : args[1] === "ci" ? args[2] : args[1];
    if (!step) throw new Error("missing command");
    calls.push(step);
    if (step !== "copy") {
      expect([cmd, args[0]]).toEqual(["node", "bundle"]);
      expect(opts.cwd).toBe(step === "import" ? main : up);
      expect(opts.env?.CI).toBe(step === "record" ? "true" : undefined);
    }
    const output = args[args.indexOf("--out") + 1];
    if (step === "record" && output && part) {
      mkdirSync(output);
      writeFileSync(join(output, "part.json"), part);
    }
    if (step === "export" && output && fail !== "missing") writeFileSync(output, "export");
    return { ms: 500, code: fail === step ? 7 : 0, stdout: step, stderr: "" };
  }
  const ci: unknown = await ciImport({
    up,
    main,
    work,
    cli: ["node", "bundle"],
    env: {},
    run,
    wait,
  });
  rmSync(work, { recursive: true });
  return { ci, calls, values: score(ci) };
}

const skipped = { skipped: true };
const ok = { code: 0, ms: 500 };
const failed = { code: 1, ms: 200 };
const setup = ["copy", "wait 2200", "settled", "record"];
const part = JSON.stringify({
  format: "squeal-ci-part/6",
  header: { env: "private" },
  testFiles: [{ output: "private" }],
  evidence: { "src/m1.ts": "private" },
  touched: ["private", "src/core.ts", "test/m1.test.ts", "package.json", "src/m3.ts"],
  unstable: [],
});

it("settles after copy, before timing record, and retains the actual import report", async () => {
  const { ci, calls, values } = await fixture(undefined, part);
  expect(calls).toEqual([...setup, "export", "import"]);
  expect(ci).toMatchObject({ record: ok, export: ok, import: { ...ok, out: "import" } });
  expect(ci).not.toHaveProperty("part");
  expect(values).toMatchObject({ "cell.setupFailed": 0, "ff.import.s": 0.5 });
});

it("stops on copy failure without timing any CI step", async () => {
  const { ci, calls, values } = await fixture("copy");
  expect(calls).toEqual(["copy"]);
  expect(ci).toMatchObject({
    copy: { code: 7 },
    record: skipped,
    export: skipped,
    import: skipped,
  });
  expect(values).toMatchObject({ "cell.setupFailed": 1, "ff.import.s": null });
});

it("keeps a failed record without a part and counts no skipped step", async () => {
  const { ci, calls, values } = await fixture("record");
  expect(calls).toEqual(setup);
  expect(ci).toMatchObject({
    record: { code: 7, tail: "record" },
    part: { error: "part unavailable" },
    export: skipped,
    import: skipped,
  });
  expect(values).toMatchObject({ "cell.setupFailed": 1, "ff.import.s": null });
});

it("stops on a nonzero export even with a file and an unreadable part", async () => {
  const { ci, calls, values } = await fixture("export", "{invalid");
  expect(calls).toEqual([...setup, "export"]);
  expect(ci).toMatchObject({
    export: { code: 7, tail: "export" },
    import: skipped,
    part: { error: "part unavailable" },
  });
  expect(values).toMatchObject({ "cell.setupFailed": 1, "ff.import.s": null });
});

it("fails correctness for a missing export despite exit zero", async () => {
  const { ci, calls, values } = await fixture("missing", part);
  expect(calls).toEqual([...setup, "export"]);
  expect(ci).toMatchObject({
    export: { ...ok, error: "missing export" },
    import: skipped,
    part: { touched: 5 },
  });
  expect(values).toMatchObject({ "cell.setupFailed": 1, "ff.import.s": null });
});

it("keeps both failures and the actual import duration in old cells", () => {
  expect(score({ record: ok, export: failed, import: failed })).toMatchObject({
    "cell.setupFailed": 2,
    "ff.import.s": 0.2,
  });
});

it("retains bounded synthetic evidence after cleanup, even when import fails", async () => {
  const { ci, values } = await fixture("import", part);
  expect(ci).toMatchObject({
    import: { code: 7, out: "import" },
    part: {
      testFiles: 1,
      evidence: 1,
      touched: 5,
      examples: ["src/core.ts", "test/m1.test.ts", "package.json"],
      unstable: 0,
    },
  });
  expect(JSON.stringify(ci)).not.toContain("private");
  expect(values).toMatchObject({ "cell.setupFailed": 1, "ff.import.s": 0.5 });
});

it("keeps a withheld part distinct from zero touched inputs on export failure", async () => {
  const withheld = JSON.stringify({ ...JSON.parse(part), touched: "all" });
  expect((await fixture("export", withheld)).ci).toMatchObject({ part: { touched: "all" } });
  expect((await fixture("export", part, "other-project")).ci).not.toHaveProperty("part");
});
