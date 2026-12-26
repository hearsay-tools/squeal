import { mkdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import type { SelectPlan } from "../../src/core/ci/select-types.js";
import { decodeBundle, type ResultsBundle } from "../../src/core/store/transfer-bundle.js";
import { nextPush } from "./carry-kit.js";
import { ci, committed, recordVitest, scratch } from "./fixture.js";

/*
 * Spec 018 D40, Testing D40 (row 018-93): pushes of one pull request with
 * the project's own Vitest. Push 1 runs everything and exports with
 * `--with-input-hashes`; each later push amends the commit, so the earlier
 * one leaves the repository as an overwritten `refs/pull/<N>/merge` does,
 * runs what `ci select` (row 018-91) picks against the earlier export, and
 * exports with `--carry --select`. A failure is never carried and is
 * selected again on the next push; a plan that selects nothing exports
 * with no part, and one given a part that ran reads it (review 0.1.789
 * B1). Inside the repository, so Vitest resolves.
 */

const NAMES = ["a", "b", "c", "d"];

/** The fixture; `d`'s data fails its test on push 1 unless `failing` says otherwise. */
function fixture(dir: string, failing: readonly string[] = ["d"]): string {
  return committed(dir, {
    "package.json": JSON.stringify({ name: "ci-carry-fixture", private: true, type: "module" }),
    "vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { include: ["test/**/*.test.ts"] } });\n`,
    ...Object.fromEntries(
      NAMES.flatMap((name) => [
        [`data/${name}.txt`, failing.includes(name) ? "fail\n" : `${name}\n`],
        [
          `test/${name}.test.ts`,
          `import { readFileSync } from "node:fs";\nimport { expect, it } from "vitest";\nit("reads ${name}", () => {\n  expect(readFileSync(new URL("../data/${name}.txt", import.meta.url), "utf8")).not.toBe("fail\\n");\n  expect(process.env.CARRY_FAIL).not.toBe("${name}");\n});\n`,
        ],
      ]),
    ),
  });
}

const read = (file: string): ResultsBundle => {
  const bundle = decodeBundle(readFileSync(file));
  if (typeof bundle === "string") throw new Error(bundle);
  return bundle;
};

const tests = (bundle: ResultsBundle) => bundle.testFiles.map((f) => f.path);

async function select(root: string, previous: string, plan: string): Promise<SelectPlan> {
  const run = await ci(["select", "--export", previous, "--out", plan], root);
  expect(run.code, run.said).toBe(0);
  return JSON.parse(readFileSync(plan, "utf8")) as SelectPlan;
}

const selected = (plan: SelectPlan) => plan.projects.flatMap((p) => p.selected.map((f) => f.path));
const kept = (plan: SelectPlan) => plan.projects.flatMap((p) => p.kept);

describe("ci export --carry over a pull request's pushes (018 D40)", () => {
  it("carries verified passes after the earlier commit is gone, never a failure", {
    timeout: 300_000,
  }, async () => {
    const root = fixture(scratch("ci-carry"));
    const dir = dirname(root);
    const at = (name: string) => join(dir, name);

    // Push 1: every file runs; d fails, so the export leaves it out.
    expect((await recordVitest(root, at("parts1"))).code).toBe(1);
    const one = await ci(
      ["export", "--parts", at("parts1"), "--with-input-hashes", "--out", at("push1.json.gz")],
      root,
    );
    expect(one.code, one.said).toBe(0);
    const push1 = read(at("push1.json.gz"));
    expect(tests(push1)).toEqual(["test/a.test.ts", "test/b.test.ts", "test/c.test.ts"]);
    expect(push1.header.carry).toBeUndefined();
    expect(push1.header.wholeSets).toBe(true);
    expect(push1.carryState?.blobs["data/d.txt"]).toMatch(/^[0-9a-f]{40}$/);

    // Push 2: a's data changes, d is fixed; c is kept but runs anyway, and fails.
    nextPush({ root }, { "data/a.txt": "a2\n", "data/d.txt": "d\n" });
    const plan2 = await select(root, at("push1.json.gz"), at("plan2.json"));
    expect(plan2.exports[0]?.viaCarryState).toBe(true);
    expect(selected(plan2)).toEqual(["test/a.test.ts", "test/d.test.ts"]);
    expect(kept(plan2)).toEqual(["test/b.test.ts", "test/c.test.ts"]);
    const files2 = ["test/a.test.ts", "test/c.test.ts", "test/d.test.ts"];
    const ran2 = await recordVitest(root, at("parts2"), files2, { CARRY_FAIL: "c" });
    expect(ran2.code).toBe(1);
    const two = await ci(
      ["export", "--carry", at("push1.json.gz"), "--select", at("plan2.json")].concat([
        "--parts",
        at("parts2"),
        "--out",
        at("push2.json.gz"),
      ]),
      root,
    );
    expect(two.code, two.said).toBe(0);
    expect(two.said).toContain("carried 1 test file from --carry");
    const push2 = read(at("push2.json.gz"));
    expect(push2.header.carry).toBe(true);
    expect(push2.header.wholeSets).toBeUndefined();
    expect(tests(push2)).toEqual(["test/a.test.ts", "test/b.test.ts", "test/d.test.ts"]);
    expect(push2.carryState).toBeDefined();

    // Push 3: an unrelated file; push 2's commit is gone; c failed there, so it runs again.
    nextPush({ root }, { "notes.md": "n\n" });
    const plan3 = await select(root, at("push2.json.gz"), at("plan3.json"));
    expect(plan3.exports[0]?.viaCarryState).toBe(true);
    expect(selected(plan3)).toEqual(["test/c.test.ts"]);
    expect(kept(plan3)).toEqual(["test/a.test.ts", "test/b.test.ts", "test/d.test.ts"]);
    expect((await recordVitest(root, at("parts3"), ["test/c.test.ts"])).code).toBe(0);
    const three = await ci(
      ["export", "--carry", at("push2.json.gz"), "--select", at("plan3.json")].concat([
        "--parts",
        at("parts3"),
        "--out",
        at("push3.json.gz"),
      ]),
      root,
    );
    expect(three.code, three.said).toBe(0);
    expect(tests(read(at("push3.json.gz")))).toEqual(NAMES.map((n) => `test/${n}.test.ts`));

    // Push 4: nothing to run; the export takes no part and carries all four.
    nextPush({ root }, { "notes.md": "m\n" });
    const plan4 = await select(root, at("push3.json.gz"), at("plan4.json"));
    expect(plan4.shards).toEqual([]);
    expect(selected(plan4)).toEqual([]);
    const four = await ci(
      ["export", "--carry", at("push3.json.gz"), "--select", at("plan4.json")].concat([
        "--out",
        at("push4.json.gz"),
      ]),
      root,
    );
    expect(four.code, four.said).toBe(0);
    const push4 = read(at("push4.json.gz"));
    expect(tests(push4)).toEqual(NAMES.map((n) => `test/${n}.test.ts`));
    expect(push4.environments.map((e) => e.project)).toEqual(
      read(at("push3.json.gz")).environments.map((e) => e.project),
    );

    // D41: a carry export is no full-suite evidence.
    const proof = await ci(
      ["proof", "--against", "HEAD", "--export", at("push4.json.gz"), "--json"],
      root,
    );
    expect(proof.said).toContain("carry export, not full-suite evidence; refused");
  });

  it("reads a part given beside a plan that selected nothing: its failure is never carried", {
    timeout: 300_000,
  }, async () => {
    const root = fixture(scratch("ci-carry-empty"), []);
    const dir = dirname(root);
    const at = (name: string) => join(dir, name);
    const all = NAMES.map((n) => `test/${n}.test.ts`);

    expect((await recordVitest(root, at("parts1"))).code).toBe(0);
    const one = await ci(
      ["export", "--parts", at("parts1"), "--with-input-hashes", "--out", at("push1.json.gz")],
      root,
    );
    expect(one.code, one.said).toBe(0);

    // Push 2: nothing changed that a test reads; the plan selects nothing.
    nextPush({ root }, { "notes.md": "n\n" });
    const plan = await select(root, at("push1.json.gz"), at("plan.json"));
    expect(plan.full).toBe(false);
    expect(plan.shards).toEqual([]);
    expect(kept(plan)).toEqual(all);
    const carry = ["export", "--carry", at("push1.json.gz"), "--select", at("plan.json")];

    // The recipe's empty download: no part, every file carried.
    mkdirSync(at("empty"));
    const empty = await ci([...carry, "--parts", at("empty"), "--out", at("empty.json.gz")], root);
    expect(empty.code, empty.said).toBe(0);
    expect(tests(read(at("empty.json.gz")))).toEqual(all);

    // A run beside the plan anyway (a positional filter, so D39 stands aside); a fails.
    const ran = await recordVitest(root, at("parts2"), ["test/a.test.ts"], { CARRY_FAIL: "a" });
    expect(ran.code).toBe(1);
    const two = await ci([...carry, "--parts", at("parts2"), "--out", at("push2.json.gz")], root);
    expect(two.code, two.said).toBe(0);
    expect(two.said).toContain("carried 3 test files from --carry");
    const push2 = read(at("push2.json.gz"));
    expect(tests(push2)).toEqual(["test/b.test.ts", "test/c.test.ts", "test/d.test.ts"]);
    expect(push2.results.filter((r) => r.testPath === "test/a.test.ts")).toEqual([]);

    // Push 3: a runs again.
    nextPush({ root }, { "notes.md": "m\n" });
    const plan3 = await select(root, at("push2.json.gz"), at("plan3.json"));
    expect(selected(plan3)).toEqual(["test/a.test.ts"]);
    expect(kept(plan3)).toEqual(["test/b.test.ts", "test/c.test.ts", "test/d.test.ts"]);
  });
});
