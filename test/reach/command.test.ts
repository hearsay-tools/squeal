import { createHash } from "node:crypto";
import { existsSync, lstatSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { countFile } from "../../src/core/code/count/index.js";
import { COVERAGE_RECORD_VERSION, encodeRecord } from "../../src/core/code/coverage/record.js";
import { isCodeStoreOpenFailure, openCodeStore } from "../../src/core/code/store/open.js";
import { blobHash } from "../../src/core/hash/blob.js";
import type { ReachReport } from "../../src/core/reach/report-types.js";
import { writeImportGraph } from "../../src/core/store/import-edges.js";
import { changeMarker, connectionOf } from "../../src/core/store/store.js";
import { ON as CODE_ON } from "../code/helpers.js";
import { fakeRepo, seedStore } from "../status/helpers.js";
import { A, B, closeStores, ON, open, records, run, seeded } from "./store-fixture.js";
import { ANSWER, answerRecord } from "./v8-payload.js";

/*
 * Row 015-109 (spec 015 D11): `squeal impact` from a real store: exit codes
 * 0, 1 and 2, `--json`, `--limit`, named paths, the proposals, and no write.
 */

afterEach(closeStores);

describe("squeal impact", () => {
  it("exits 2 on a usage error", async () => {
    const { repo } = seeded(ON);
    const bad = ["", " ", "-1", "1.5", "x", "1e2", "9007199254740993"];
    for (const args of [
      ["--nope"],
      ["--limit"],
      ["--limit", "0"],
      ["--limit=x"],
      ...bad.map((value) => ["--limit", value]),
      ["--offset"],
      ...bad.map((value) => ["--offset", value]),
      ...bad.map((value) => [`--offset=${value}`]),
      // Row 015-135: the cut flags.
      ["--cut"],
      ["--cut", ""],
      ["--cut=:src/one.ts"],
      ["--cut", "src/one.ts:"],
      ["--cut", "../elsewhere.ts"],
      ["--cut", "src/one.ts:../elsewhere.ts"],
      ["--cut", "."],
      ["--without-input"],
      ["--without-input", " "],
      ["--group", "tests"],
      ["--group", "=edit"],
      ["--group", "tests=soon"],
      ["--group=nightly=edit"],
    ]) {
      const r = await run(repo.main, args);
      expect(r.code, args.join(" ")).toBe(2);
      expect(r.stderr, args.join(" ")).toContain(
        "Usage: squeal impact [<path>...] [--cut <from>[:<to>] ...] [--without-input <glob> ...] [--group <name>=<moment> ...] [--limit <n>] [--offset <n>] [--json]",
      );
    }
  });

  it("names a lint group and an unknown group in --group's usage error (row 015-135)", async () => {
    const { repo } = seeded({
      ...ON,
      lint: { enabled: true },
      checks: [{ name: "style", lint: true, at: "commit" }],
    });
    const lint = await run(repo.main, ["--group", "style=edit"]);
    expect(lint.code).toBe(2);
    expect(lint.stderr).toContain('--group "style" is a lint group; it moves test groups only');
    const none = await run(repo.main, ["--group=nightly=edit"]);
    expect(none.stderr).toContain('--group "nightly" names no test group; the test groups are ');
    expect(none.stderr).toContain("tests");
  });

  it("names squeal start, not the warm-up's cost, while no daemon listed the worktree (015-116, P9)", async () => {
    const repo = fakeRepo();
    writeFileSync(join(repo.main, "squeal.config.json"), JSON.stringify(ON));
    open.push(seedStore(repo));
    const r = await run(repo.main, []);
    expect(r.code).toBe(0);
    expect(r.stdout).toBe(
      "Impact: no daemon has listed this worktree's test files yet, so Squeal cannot tell what an edit re-runs.\n" +
        "Proposal: squeal start lists them and looks up the results stored for their inputs, in any worktree of this repository, and runs no test. squeal impact then answers, or names what is still missing. squeal impact starts nothing.\n",
    );
    expect(r.stdout).not.toContain("warmup");
    writeFileSync(
      join(repo.main, "squeal.config.json"),
      JSON.stringify({ ...ON, baseline: { onStart: "lookup-then-run-missing" } }),
    );
    const runs = JSON.parse((await run(repo.main, ["--json"])).stdout) as ReachReport;
    expect(runs.proposals).toEqual([{ kind: "start", command: "squeal start", runsMissing: true }]);
  });

  it("exits 2 on malformed cut/group arguments even without a store (review 0.1.779 S1)", async () => {
    const repo = fakeRepo();
    for (const args of [
      ["--cut", "x:"],
      ["--cut", ":x"],
      ["--cut", "../elsewhere.ts"],
      ["--group", "tests=soon"],
      ["--group", "nightly=edit"],
    ]) {
      const r = await run(repo.main, args);
      expect(r.code, args.join(" ")).toBe(2);
      expect(r.stdout, args.join(" ")).toBe("");
      expect(r.stderr, args.join(" ")).toContain("Usage: squeal impact");
    }
  });

  it("exits 1 with no store", async () => {
    const repo = fakeRepo();
    const r = await run(repo.main, ["--json"]);
    expect(r.code).toBe(1);
    expect(JSON.parse(r.stdout)).toMatchObject({ available: false, reason: "no-store" });
  });

  it("proposes the warm-up while no test file has a recorded result", async () => {
    const { repo } = seeded(ON, { ran: false });
    const r = await run(repo.main, []);
    expect(r.code).toBe(0);
    expect(r.stdout).toBe(
      "Impact: no test file of this worktree has a recorded result, so Squeal cannot tell yet what an edit re-runs.\n" +
        "Proposal: squeal warmup runs every test file without a current result (2 test files listed). It costs about one run of the whole suite; with coverage on, each test file's coverage record costs about a tenth more CPU in each run. squeal impact starts nothing.\n",
    );
  });

  it("reads coverage records, edits and seconds, and writes nothing", async () => {
    const { repo, store } = seeded(ON);
    records(repo);
    const before = changeMarker(store);
    const r = await run(repo.main, ["--json"]);
    expect(r.code).toBe(0);
    expect(changeMarker(store)).toEqual(before);
    const report = JSON.parse(r.stdout) as ReachReport;
    expect(report).toMatchObject({
      v: 3,
      history: true,
      stale: null,
      suite: { testFiles: 2, seconds: 3, withoutSeconds: 0, withoutClosure: 0, leftOut: 0 },
      window: {
        from: Date.UTC(2026, 10, 2),
        to: Date.UTC(2026, 10, 3),
        edits: 2,
        rerunSeconds: 6,
        editMomentSeconds: 6,
      },
      coverage: "on",
      coverageSource: "current",
      edges: false,
      notRecorded: 0,
      proposals: [],
    });
    expect(report.files.map((f) => [f.path, f.seconds, f.edits, f.editSeconds])).toEqual([
      ["src/one.ts", 3, 2, 6],
      ["src/two.ts", 2, 1, 2],
    ]);
    expect(report.files[0]?.coverage).toMatchObject({ called: 1, loadedOnly: 2 });
    expect(report.testFiles.map((t) => [t.path, t.coverageFresh])).toEqual([
      [B, true],
      [A, true],
    ]);
  });

  it("reads an older key's coverage record as stale while coverage is off, and never makes the code store", async () => {
    const off = { complexity: { enabled: false }, coverage: { enabled: false } };
    const fresh = seeded(off);
    await run(fresh.repo.main, ["--json"]);
    expect(existsSync(join(fresh.repo.commonDir, "squeal", "code.sqlite"))).toBe(false);
    const { repo } = seeded(off);
    records(repo);
    const report = JSON.parse((await run(repo.main, ["--json"])).stdout) as ReachReport;
    expect(report).toMatchObject({
      coverage: "off",
      coverageSource: "stale",
      stale: { closures: 0, walks: 0, coverage: { testFiles: 2 } },
    });
    expect(report.files[0]?.coverage).toMatchObject({ called: 1, loadedOnly: 2 });
    expect(report.proposals).toContainEqual(
      expect.objectContaining({ kind: "coverage", stale: true }),
    );
    const text = (await run(repo.main, [])).stdout;
    expect(text).toContain(
      "Coverage is off; 2 test files read the newest coverage record stored at older inputs, a proxy: the code may have changed since.",
    );
  });

  it("lists --limit entries per part and gives a named file in full", async () => {
    const { repo } = seeded(ON);
    records(repo);
    const limited = JSON.parse((await run(repo.main, ["--json", "--limit", "1"])).stdout);
    // 015-118: the list by the window's edits takes --limit and --json as the other lists do.
    expect(limited).toMatchObject({ moreFiles: 1, moreTestFiles: 1, moreByEdits: 1 });
    expect(limited.files).toHaveLength(1);
    expect(limited.byEdits.map((e: { path: string }) => e.path)).toEqual(["src/one.ts"]);
    const named = await run(join(repo.main, "src"), ["one.ts"]);
    expect(named.code).toBe(0);
    expect(named.stdout).toContain(
      "src/one.ts: re-runs 100% of the suite: 2 test files, 3 s; 2 edits in the window re-ran 6 s, 100% of the window's re-run seconds\n" +
        "  routes: import 3 s (alone 3 s)\n" +
        "  coverage: loaded only 67%, called 33%\n" +
        "  test files:\n" +
        "    test/b.test.ts  2 s  import  loaded only\n" +
        "    test/a.test.ts  1 s  import  called\n",
    );
    expect(
      named.stdout.endsWith("For a code-aware audit and refactoring plan, run /squeal:optimize.\n"),
    ).toBe(true);
  });

  it("takes --offset <n> and --offset=<n>, and names a bad one (row 015-129)", async () => {
    const { repo } = seeded(ON);
    records(repo);
    const all = JSON.parse((await run(repo.main, ["--json"])).stdout) as ReachReport;
    const rest = JSON.parse((await run(repo.main, ["--json", "--offset", "1"])).stdout);
    // Without --limit, --json gives every entry from the offset on.
    expect(rest).toMatchObject({ offset: 1, moreFiles: 0, totalFiles: all.files.length });
    expect(rest.files).toEqual(all.files.slice(1));
    const page = JSON.parse((await run(repo.main, ["--json", "--offset=1", "--limit=1"])).stdout);
    expect(page).toMatchObject({ offset: 1, files: all.files.slice(1, 2) });
    const text = await run(repo.main, ["--offset", "1", "--limit", "1"]);
    expect(text.code).toBe(0);
    expect(text.stdout).not.toContain("  1. ");
    const bad = await run(repo.main, ["--offset", "-1"]);
    expect(bad.stderr).toBe(
      'squeal impact: --offset takes a whole number of entries, 0 or more, not "-1"\n\n' +
        `${"Usage: squeal impact [<path>...] [--cut <from>[:<to>] ...] [--without-input <glob> ...] [--group <name>=<moment> ...] [--limit <n>] [--offset <n>] [--json]"}\n`,
    );
  });

  it("names declared patterns of either shape, and every file of a named folder", async () => {
    const { repo } = seeded({ ...ON, inputs: { "test/b.test.ts": ["src/two.ts"] } });
    const named = JSON.parse((await run(repo.main, ["src", "--json"])).stdout).named;
    expect(named.map((f: { path: string }) => f.path)).toEqual(["src/one.ts", "src/two.ts"]);
    expect(named[1].tests).toEqual([
      expect.objectContaining({ path: B, mechanisms: ["declared", "import"] }),
    ]);
    const list = seeded({ ...ON, inputs: ["src/one.ts"] });
    const one = JSON.parse((await run(list.repo.main, ["src/one.ts", "--json"])).stdout).named[0];
    expect(one.tests.map((t: { mechanisms: string[] }) => t.mechanisms)).toEqual([
      ["declared", "import"],
      ["declared", "import"],
    ]);
    // No walk is stored, so nothing shows the closure's src/one.ts is not an import: dropping the rule saves nothing.
    const without = JSON.parse(
      (await run(list.repo.main, ["--json", "--without-input", "src/one.ts"])).stdout,
    );
    expect(without.simulation).toMatchObject({
      spec: { withoutInputs: ["src/one.ts"] },
      saved: { windowSeconds: 0 },
    });
  });

  it("reads real stored edges through the real reader: a barrel gateway and a setup path", async () => {
    const { repo, store } = seeded(ON);
    const files: Record<string, string> = {
      [A]: 'import { one } from "../src/index.js";\n',
      [B]: 'import { one } from "../src/one.js";\nimport { two } from "../src/two.js";\n',
      "src/index.ts": 'export * from "./one.js";\n',
      "src/one.ts": "export const one = 1;\n",
      "src/two.ts": "export const two = 2;\n",
      "vitest.config.ts":
        'import reporter from "./src/reporter.js";\nexport default { reporter };\n',
      "src/reporter.ts": "export default {};\n",
    };
    const edges: Record<string, string[]> = {
      [A]: ["src/index.ts"],
      [B]: ["src/one.ts", "src/two.ts"],
      "src/index.ts": ["src/one.ts"],
      "vitest.config.ts": ["src/reporter.ts"],
    };
    const hashes = new Map<string, string>();
    for (const [path, text] of Object.entries(files)) {
      const abs = join(repo.main, path);
      mkdirSync(dirname(abs), { recursive: true });
      writeFileSync(abs, text);
      const s = lstatSync(abs);
      const hash = blobHash(Buffer.from(text), "sha1");
      hashes.set(path, hash);
      store.fileHashes.upsertMany(repo.mainId, [
        { path, mtimeMs: s.mtimeMs, ctimeMs: s.ctimeMs, size: s.size, inode: s.ino, hash },
      ]);
    }
    store.testFiles.put({
      testFile: { project: "", path: A },
      closure: {
        testFile: { project: "", path: A },
        paths: [A, "src/index.ts", "src/one.ts"],
        complete: true,
        method: "static imports plus declared inputs",
      },
      updatedAt: 1,
      updatedBy: repo.mainId,
    });
    const conn = connectionOf(store);
    conn.transaction(() =>
      writeImportGraph(conn, {
        now: 1,
        // Each walk under the key its test file holds in this worktree (R2), with that key's environment.
        walks: [A, B].map((path) => ({
          testFile: { project: "", path },
          key: `key-${path}`,
          environment: "env-1",
          imports: Object.entries(files).map(([path, text]) => ({
            path,
            sha1: createHash("sha1").update(text).digest("hex"),
            static: edges[path] ?? [],
            dynamic: [],
          })),
        })),
        environments: [
          {
            project: "",
            hash: "env-1",
            files: ["vitest.config.ts", "src/reporter.ts"],
            roots: ["vitest.config.ts"],
            imports: Object.entries(files).map(([path, text]) => ({
              path,
              sha1: createHash("sha1").update(text).digest("hex"),
              static: edges[path] ?? [],
              dynamic: [],
            })),
          },
        ],
      }),
    );
    const report = JSON.parse((await run(repo.main, ["--json"])).stdout) as ReachReport;
    expect(report).toMatchObject({ edges: true, notRecorded: 0 });
    expect(report.files.find((e) => e.path === "src/reporter.ts")).toMatchObject({
      testFiles: 2,
      mechanisms: { setup: 3 },
      exclusive: { setup: 3 },
    });
    const one = JSON.parse((await run(repo.main, ["src/one.ts", "--json"])).stdout).named[0];
    expect(
      one.tests.map((t: { path: string; mechanisms: string[] }) => [t.path, t.mechanisms]),
    ).toEqual([
      [B, ["import"]],
      [A, ["import"]],
    ]);
    // A reaches src/one.ts only through the barrel: the barrel's edge is a cut that saves A's re-runs.
    expect(one.cuts).toContainEqual(
      expect.objectContaining({
        kind: "import-edge",
        from: "src/index.ts",
        to: "src/one.ts",
        testFiles: 1,
      }),
    );
    expect(report.cuts).toContainEqual(
      expect.objectContaining({ kind: "import-node", from: "src/index.ts", barrel: true }),
    );
    const cut = JSON.parse(
      (await run(repo.main, ["--json", "--cut", "src/index.ts:src/one.ts"])).stdout,
    ) as ReachReport;
    expect(cut.cuts).toEqual([]);
    // Two edits of src/one.ts no longer re-run A (1 s); B imports it directly.
    expect(cut.simulation).toMatchObject({
      spec: { cuts: [{ from: "src/index.ts", to: "src/one.ts" }] },
      saved: { windowSeconds: 2, editMomentSeconds: 2 },
      testFiles: 1,
    });
    const node = JSON.parse(
      (await run(join(repo.main, "src"), ["--json", "--cut=index.ts"])).stdout,
    ) as ReachReport;
    expect(node.simulation?.spec.cuts).toEqual([{ from: "src/index.ts", to: null }]);
    expect(node.simulation?.saved.windowSeconds).toBe(2);
  });

  it("reads a real record's called first-line function called, and its load-only control loaded only (R1 B1)", async () => {
    const { repo, store } = seeded(ON);
    writeFileSync(join(repo.main, "src/answer.mjs"), ANSWER);
    for (const path of [A, B]) {
      store.testFiles.put({
        testFile: { project: "", path },
        closure: {
          testFile: { project: "", path },
          paths: [path, "src/answer.mjs"],
          complete: true,
          method: "static imports plus declared inputs",
        },
        updatedAt: 1,
        updatedBy: repo.mainId,
      });
    }
    const code = openCodeStore(repo.commonDir, CODE_ON);
    if (isCodeStoreOpenFailure(code)) throw new Error(JSON.stringify(code));
    for (const [path, call] of [
      [A, true],
      [B, false],
    ] as const) {
      code.coverage.put(
        { resultKey: `key-${path}`, providerVersion: COVERAGE_RECORD_VERSION },
        encodeRecord(answerRecord(call).record),
        1,
      );
    }
    // The counter's count of the file: it finds `answer` on line 1, which only a two-entry record settles.
    const counted = await countFile(ANSWER, "javascript");
    code.counts.put(counted, 1);
    code.files.upsertMany(repo.mainId, [
      {
        path: "src/answer.mjs",
        blob: counted.blob,
        language: "javascript",
        counterVersion: counted.counterVersion,
        size: ANSWER.length,
        revision: 1,
      },
    ]);
    expect(counted.functions.map((f) => f.range.startLine)).toEqual([1]);
    code.close();
    const report = JSON.parse((await run(repo.main, ["--json"])).stdout) as ReachReport;
    expect(report.files[0]).toMatchObject({
      path: "src/answer.mjs",
      coverage: { called: 1, loadedOnly: 2 },
    });
    expect(report.testFiles.find((t) => t.path === A)).toMatchObject({ called: 1 });
  });

  it("with coverage off, reads called unknown and proposes coverage", async () => {
    const { repo } = seeded({ complexity: { enabled: true }, coverage: { enabled: false } });
    const r = await run(repo.main, []);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain(
      "Coverage is off, so called reads unknown: Squeal cannot tell which of these tests call the file; the route mechanisms are a proxy.",
    );
    expect(r.stdout).toContain(
      "  1. src/one.ts: 2 edits re-ran 6 s, 100% of the window's re-run seconds; one edit re-runs 2 test files, 3 s, 100% of the suite\n" +
        "     routes: import 3 s (alone 3 s); coverage: called: unknown\n",
    );
    expect(r.stdout).toContain(
      'Proposal: set `"coverage": { "enabled": true }` in squeal.config.json, then run squeal warmup',
    );
    // Spec 028 D5.3: Jest runs give coverage records too, so their files re-run as well.
    expect(r.stdout).toContain(
      "Cost: every Vitest, node:test and Jest file runs once more, because turning coverage on changes their keys",
    );
  });

  it("gives the no-record share with coverage on and no records", async () => {
    const { repo } = seeded(ON);
    const r = await run(repo.main, ["--json"]);
    expect(JSON.parse(r.stdout).proposals).toEqual([
      {
        kind: "records",
        command: "squeal run --all --force",
        retry: "squeal retry",
        testFiles: 2,
        share: 1,
        current: [A, B],
        noResult: [],
      },
    ]);
  });

  it("names squeal retry for a test file with no result at its current key (015-116, P7)", async () => {
    const { repo } = seeded(ON, { staleB: true });
    const r = await run(repo.main, []);
    expect(r.stdout).toContain(
      "2 test files have no coverage record at the current inputs, 100% of the suite's seconds, so their pairs read no record or an older inputs' record.\n" +
        "1 test file has no result at the current inputs: `squeal retry test/b.test.ts` runs it once.\n" +
        "1 test file has a result and no record: test/a.test.ts. Squeal re-runs a current result only in a forced checkpoint, squeal run --all --force, which re-runs every test file, about one run of the whole suite.\n",
    );
  });

  it("simulates --group on a manual group through the CLI when the automatic baseline is empty or unmeasured (review 0.1.779 B2)", async () => {
    // All-manual baseline: both A and B belong to manual group `nightly`.
    const manualOnly = seeded({
      ...ON,
      checks: [{ name: "nightly", runner: "vitest", tests: [A, B], at: "manual" }],
    });
    const manualJson = await run(manualOnly.repo.main, ["--json", "--group", "nightly=edit"]);
    expect(manualJson.code).toBe(0);
    const manualReport = JSON.parse(manualJson.stdout) as ReachReport;
    expect(manualReport.history).toBe(true);
    expect(manualReport.simulation).toMatchObject({
      before: { windowSeconds: 0, editMomentSeconds: 0 },
      after: { windowSeconds: 6, editMomentSeconds: 6 },
      saved: { windowSeconds: -6, editMomentSeconds: -6 },
    });
    expect(manualReport.proposals).toEqual([]);
    const manualText = await run(manualOnly.repo.main, ["--group", "nightly=edit"]);
    expect(manualText.code).toBe(0);
    expect(manualText.stdout).toContain("Simulation of --group nightly=edit, applied together:\n");
    expect(manualText.stdout).toContain("  the window's re-run seconds: 0 s -> 6 s, adds 6 s\n");

    // Unmeasured automatic baseline (A in `tests`, no result) + recorded manual group (B in `nightly`, 2 s).
    const mixed = seeded(
      { ...ON, checks: [{ name: "nightly", runner: "vitest", tests: [B], at: "manual" }] },
      { ran: false },
    );
    mixed.store.results.putMany([
      {
        check: { kind: "file", project: "", testPath: B },
        key: `key-${B}`,
        outcome: "pass",
        durationMs: 2000,
        location: null,
        fingerprint: null,
        summary: null,
        errors: [],
        provenance: {
          worktreeId: mixed.repo.mainId,
          revision: 1,
          commit: null,
          dirty: true,
          runId: "run-1",
          recordedAt: 1,
        },
      },
    ]);
    const mixedJson = await run(mixed.repo.main, ["--json", "--group", "nightly=edit"]);
    expect(mixedJson.code).toBe(0);
    const mixedReport = JSON.parse(mixedJson.stdout) as ReachReport;
    expect(mixedReport.history).toBe(true);
    expect(mixedReport.simulation).toMatchObject({
      before: { windowSeconds: 0, editMomentSeconds: 0 },
      after: { windowSeconds: 4, editMomentSeconds: 4 },
      saved: { windowSeconds: -4, editMomentSeconds: -4 },
    });
    expect(mixedReport.proposals).toEqual([
      { kind: "seconds", command: "squeal warmup", testFiles: 1 },
    ]);
  });
});
