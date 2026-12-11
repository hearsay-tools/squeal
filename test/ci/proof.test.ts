import { afterEach, describe, expect, it } from "vitest";
import { type ProofOptions, prove } from "../../src/core/ci/proof-git.js";
import type { ExportedTestFile, ResultsBundle } from "../../src/core/store/transfer-bundle.js";
import { type ProofRepo, proofRepo } from "./proof-repo.js";

/*
 * Spec 018 D41 (row 018-90): `ci proof` on a scratch repository: whole-tree
 * equality without ignores, `ci.proof.ignore` and `--ignore` with D35's `!`,
 * and the guard (`squeal.config.json`, `inputs` at both commits, an
 * export's reads) that no ignore glob passes.
 */

const repos: ProofRepo[] = [];
afterEach(() => {
  for (const repo of repos.splice(0)) repo.cleanup();
});

const BASE_FILES = {
  "src/a.ts": "export const a = 1;\n",
  "docs/x.md": "x\n",
  "docs/probes/p.mjs": "p\n",
};

function setup(config: unknown = {}, files: Record<string, string> = {}) {
  const repo = proofRepo({
    ...BASE_FILES,
    ...files,
    "squeal.config.json": JSON.stringify(config),
  });
  repos.push(repo);
  const run = (head: string, options: Partial<ProofOptions> = {}) =>
    prove({
      root: repo.root,
      cwd: repo.root,
      head,
      against: [repo.base],
      ignore: [],
      configIgnore: true,
      exports: [],
      ...options,
    });
  return { repo, run };
}

describe("ci proof without ignore globs (018 D41)", () => {
  it("proves a commit with the same tree, and names the guard inputs-only", async () => {
    const { repo, run } = setup();
    const head = repo.commit({});
    const report = await run(head);
    expect(report).toMatchObject({
      proven: true,
      head,
      matchedCommit: repo.base,
      guardCoverage: "inputs-only",
      ignoredChangedPaths: [],
      treeDiffPaths: [],
      diffCount: 0,
    });
    expect(report.warnings.join("\n")).toContain("the guard covers declared inputs only");
  });

  it("proves nothing when any path differs", async () => {
    const { repo, run } = setup();
    const head = repo.commit({ "docs/x.md": "changed\n" });
    expect(await run(head)).toMatchObject({
      proven: false,
      matchedCommit: null,
      comparedCommit: repo.base,
      treeDiffPaths: ["docs/x.md"],
      diffCount: 1,
    });
  });
});

describe("ci proof's ignore globs (018 D41, D35 negations)", () => {
  const config = { ci: { proof: { ignore: ["docs/**", "!docs/probes/**"] } } };

  it("leaves out paths ci.proof.ignore ignores", async () => {
    const { repo, run } = setup(config);
    const head = repo.commit({ "docs/x.md": "changed\n", "docs/new.md": "n\n" });
    expect(await run(head)).toMatchObject({
      proven: true,
      matchedCommit: repo.base,
      ignoredChangedPaths: ["docs/new.md", "docs/x.md"],
    });
  });

  it("keeps a path a later ! glob re-includes", async () => {
    const { repo, run } = setup(config);
    const head = repo.commit({ "docs/x.md": "changed\n", "docs/probes/p.mjs": "q\n" });
    expect(await run(head)).toMatchObject({
      proven: false,
      treeDiffPaths: ["docs/probes/p.mjs"],
      ignoredChangedPaths: ["docs/x.md"],
    });
  });

  it("adds --ignore to the config's list, and --no-config-ignore leaves the config out", async () => {
    const { repo, run } = setup(config);
    const head = repo.commit({ "docs/probes/p.mjs": "q\n", "src/a.ts": "b\n" });
    // A --ignore glob cannot undo the config's !: each list is evaluated on its own.
    expect(await run(head, { ignore: ["src/**"] })).toMatchObject({
      proven: false,
      treeDiffPaths: ["docs/probes/p.mjs"],
    });
    expect(await run(head, { ignore: ["src/**", "docs/**"] })).toMatchObject({ proven: true });
    const docs = repo.commit({ "docs/x.md": "again\n" });
    expect(
      await run(docs, { ignore: ["src/**", "docs/probes/**"], configIgnore: false }),
    ).toMatchObject({ proven: false, treeDiffPaths: ["docs/x.md"] });
    expect(
      await run(docs, { ignore: ["src/**", "docs/**", "!docs/x.md"], configIgnore: false }),
    ).toMatchObject({ proven: false, treeDiffPaths: ["docs/x.md"] });
    expect(await run(docs, { ignore: ["src/**", "docs/**"], configIgnore: false })).toMatchObject({
      proven: true,
    });
  });
});

describe("ci proof's guard (018 D41)", () => {
  it("never ignores squeal.config.json", async () => {
    const { repo, run } = setup({ ci: { proof: { ignore: ["**"] } } });
    const head = repo.commit({
      "squeal.config.json": JSON.stringify({ ci: { proof: { ignore: ["**", "!x"] } } }),
    });
    expect(await run(head, { ignore: ["**"] })).toMatchObject({
      proven: false,
      treeDiffPaths: ["squeal.config.json"],
    });
  });

  it("never ignores a path inputs declare, per rule with D35's !", async () => {
    const inputs = { "test/a.test.ts": ["docs/**", "!docs/notes/**"] };
    const { repo, run } = setup({ inputs }, { "docs/notes/n.md": "n\n" });
    const notes = repo.commit({ "docs/notes/n.md": "changed\n" });
    expect(await run(notes, { ignore: ["docs/**"] })).toMatchObject({
      proven: true,
      ignoredChangedPaths: ["docs/notes/n.md"],
    });
    const declared = repo.commit({ "docs/x.md": "changed\n" });
    expect(await run(declared, { ignore: ["docs/**"] })).toMatchObject({
      proven: false,
      treeDiffPaths: ["docs/x.md"],
    });
    // A map's test-file glob is guarded too.
    const test = repo.commit({ "docs/x.md": "x\n", "test/a.test.ts": "t\n" });
    expect(await run(test, { ignore: ["**"] })).toMatchObject({
      proven: false,
      treeDiffPaths: ["test/a.test.ts"],
    });
  });

  it("guards the inputs of the --against commit as well as of --head", async () => {
    const { repo, run } = setup({ inputs: ["docs/guarded.md"] }, { "docs/guarded.md": "g\n" });
    const head = repo.commit({ "squeal.config.json": "{}", "docs/guarded.md": "changed\n" });
    const report = await run(head, { ignore: ["**"] });
    expect(report.proven).toBe(false);
    expect(report.treeDiffPaths).toEqual(["docs/guarded.md", "squeal.config.json"]);
  });

  it("refuses a candidate whose inputs cannot load, and proves nothing at a broken --head config", async () => {
    const { repo, run } = setup({ inputs: ["/abs/**"] });
    const head = repo.commit({ "squeal.config.json": "{}" });
    const report = await run(head, { ignore: ["**"] });
    expect(report.proven).toBe(false);
    expect(report.candidates).toEqual([
      expect.objectContaining({ status: "refused", reason: expect.stringContaining("inputs") }),
    ]);
    const broken = repo.commit({ "squeal.config.json": "{" });
    const none = await run(broken, { against: [head], ignore: ["**"] });
    expect(none).toMatchObject({ proven: false, candidates: [] });
    expect(none.warnings.join("\n")).toContain("not valid JSON");
  });
});

function testFile(path: string, more: Partial<ExportedTestFile> = {}): ExportedTestFile {
  return {
    project: "p",
    path,
    key: "k",
    closure: { paths: [path], complete: false, method: "m" },
    observed: {},
    ...more,
  } as ExportedTestFile;
}

const READS: Partial<ResultsBundle> = {
  testFiles: [
    testFile("test/a.test.ts", {
      closure: {
        paths: ["test/a.test.ts", "docs/closure.md", "docs/listed/"],
        complete: false,
        method: "m",
      },
      observed: {
        observed: ["docs/observed.md"],
        observedDirect: ["docs/direct.md"],
        observedModules: ["docs/module.mjs"],
      },
    }),
  ],
  observedStartup: [{ project: "p", paths: ["docs/startup.md"] }],
  environments: [
    {
      project: "p",
      hash: "h",
      descriptor: { files: [["docs/descriptor.json", null]] },
    } as unknown as ResultsBundle["environments"][number],
  ],
};

describe("ci proof's guard from an export (018 D41)", () => {
  it.each([
    "docs/closure.md",
    "docs/observed.md",
    "docs/direct.md",
    "docs/module.mjs",
    "docs/startup.md",
    "docs/descriptor.json",
    "docs/listed/new/deep.md",
  ])("never ignores %s, which the export's tests read", async (path) => {
    const { repo, run } = setup();
    repo.publish(repo.base, READS);
    const head = repo.commit({ [path]: "read\n", "docs/x.md": "changed\n" });
    expect(await run(head, { ignore: ["docs/**"] })).toMatchObject({
      proven: false,
      guardCoverage: "inputs+export",
      treeDiffPaths: [path],
      ignoredChangedPaths: ["docs/x.md"],
    });
  });

  it("proves a change no test reads, with the guard inputs+export and no warning", async () => {
    const { repo, run } = setup();
    repo.publish(repo.base, READS);
    const head = repo.commit({ "docs/x.md": "changed\n" });
    const report = await run(head, { ignore: ["docs/**"] });
    expect(report).toMatchObject({ proven: true, guardCoverage: "inputs+export" });
    expect(report.warnings).toEqual([]);
  });

  it("takes the export from shared.ref, and from --export as a file or a ref", async () => {
    const shared = setup({ shared: { ref: "refs/ci/sq" } });
    shared.repo.publish(shared.repo.base, READS, "refs/ci/sq");
    const head = shared.repo.commit({ "docs/closure.md": "read\n" });
    expect(await shared.run(head, { ignore: ["docs/**"] })).toMatchObject({
      proven: false,
      guardCoverage: "inputs+export",
    });

    const { repo, run } = setup();
    const changed = repo.commit({ "docs/closure.md": "read\n" });
    repo.exportFile("given.json.gz", repo.base, READS);
    expect(await run(changed, { ignore: ["docs/**"], exports: ["given.json.gz"] })).toMatchObject({
      proven: false,
      guardCoverage: "inputs+export",
      treeDiffPaths: ["docs/closure.md"],
    });
    repo.publish(repo.base, READS, "refs/other");
    expect(
      await run(changed, { ignore: ["docs/**"], exports: [`refs/other/${repo.base}`] }),
    ).toMatchObject({ proven: false, guardCoverage: "inputs+export" });
  });

  it("warns of an --export it cannot read and goes on inputs-only", async () => {
    const { repo, run } = setup();
    const head = repo.commit({ "docs/x.md": "changed\n" });
    const report = await run(head, { ignore: ["docs/**"], exports: ["missing.json.gz"] });
    expect(report).toMatchObject({ proven: true, guardCoverage: "inputs-only" });
    expect(report.warnings.join("\n")).toContain(
      "missing.json.gz is neither a file nor a ref here",
    );
  });
});

describe("ci proof's full-suite evidence (018 D41)", () => {
  it("refuses a carry export, from --export and from the results ref", async () => {
    const carry: Partial<ResultsBundle> = {};
    const { repo, run } = setup();
    const head = repo.commit({ "docs/x.md": "changed\n" });
    const header = (commit: string) => ({
      header: {
        squealVersion: "0.0.0",
        keyFormat: 1,
        commit,
        dirty: false,
        createdAt: 1,
        source: { kind: "local" as const },
        carry: true,
      },
    });
    repo.exportFile("carry.json.gz", repo.base, { ...carry, ...header(repo.base) });
    const given = await run(head, { ignore: ["docs/**"], exports: ["carry.json.gz"] });
    expect(given).toMatchObject({
      proven: false,
      candidates: [{ status: "refused", reason: "its export is a carry export" }],
    });
    expect(given.warnings.join("\n")).toContain("carry export, not full-suite evidence");
    repo.publish(repo.base, header(repo.base));
    expect(await run(head, { ignore: ["docs/**"] })).toMatchObject({
      proven: false,
      candidates: [{ status: "refused", reason: "its export is a carry export" }],
    });
  });

  it("skips an --against commit this clone lacks and proves by the next", async () => {
    const { repo, run } = setup();
    const head = repo.commit({});
    const missing = "0".repeat(40);
    const report = await run(head, { against: [missing, "no-such-ref", repo.base] });
    expect(report).toMatchObject({ proven: true, matchedCommit: repo.base });
    expect(report.candidates.map((c) => c.status)).toEqual([
      "unavailable",
      "unavailable",
      "proven",
    ]);
  });

  it("matches the first proven commit in --against order, and reports the closest when none is", async () => {
    const { repo, run } = setup();
    const one = repo.commit({ "src/a.ts": "1\n" });
    const two = repo.commit({ "src/a.ts": "2\n", "src/b.ts": "b\n" });
    const head = repo.commit({ "src/a.ts": "1\n", "src/b.ts": null });
    expect(await run(head, { against: [two, one, repo.base] })).toMatchObject({
      proven: true,
      matchedCommit: one,
    });
    const other = repo.commit({ "src/a.ts": "3\n" });
    expect(await run(other, { against: [two, one] })).toMatchObject({
      proven: false,
      comparedCommit: one,
      treeDiffPaths: ["src/a.ts"],
      diffCount: 1,
    });
  });
});
