import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { ciCommand } from "../../src/cli/ci.js";
import { type CliIo, main } from "../../src/cli/main.js";
import { type ProofRepo, proofRepo } from "../ci/proof-repo.js";

/*
 * Spec 018 D41 (row 018-90): `squeal ci proof`'s command line: usage errors
 * exit 2, both verdicts exit 0 unless `--exit-code`, `--github-output`'s
 * keys, and `--json`'s `squeal-ci-proof/1`. `test/ci/proof.test.ts` tests
 * the comparison and the guard.
 */

const repos: ProofRepo[] = [];
afterEach(() => {
  for (const repo of repos.splice(0)) repo.cleanup();
});

function capture(cwd: string, env: Record<string, string | undefined> = {}) {
  let out = "";
  let err = "";
  const io: CliIo = {
    stdout: (t) => {
      out += t;
    },
    stderr: (t) => {
      err += t;
    },
    cwd,
    env: { ...process.env, GITHUB_OUTPUT: undefined, ...env },
  };
  return { io, out: () => out, err: () => err };
}

function setup() {
  const repo = proofRepo({
    "src/a.ts": "a\n",
    "docs/x.md": "x\n",
    "squeal.config.json": JSON.stringify({ ci: { proof: { ignore: ["docs/**"] } } }),
  });
  repos.push(repo);
  return repo;
}

describe("squeal ci proof's usage (018 D41)", () => {
  it.each([
    [[], "names no --against commit"],
    [["--against"], "--against takes a value"],
    [["--against", "x", "--head", "a", "--head", "b"], "--head is given more than once"],
    [["--against", "x", "--ignore", "!"], "--ignore:"],
    [["--against", "x", "--ignore", "/abs"], "--ignore:"],
    [["--against", "x", "--keep", "3"], 'unknown argument "--keep"'],
  ])("exits 2 for %j, also with --exit-code", async (args, text) => {
    for (const extra of [[], ["--exit-code"]]) {
      const c = capture("/");
      expect(await ciCommand(["proof", ...args, ...extra], c.io)).toBe(2);
      expect(c.err()).toContain(text);
      expect(c.err()).toContain("usage: squeal ci proof");
    }
  });

  it("is in ci's own usage and in the CLI help", async () => {
    const c = capture("/");
    expect(await ciCommand([], c.io)).toBe(2);
    expect(c.err()).toContain("usage: squeal ci proof");
    const help = capture("/");
    expect(await main(["ci", "--help"], help.io)).toBe(0);
    expect(help.out() + help.err()).toContain(
      "squeal ci proof [--head <commit>] --against <commit>...",
    );
  });
});

describe("squeal ci proof's exit codes and outputs (018 D41)", () => {
  it("exits 0 proven and not proven, 1 not proven with --exit-code, and writes $GITHUB_OUTPUT", async () => {
    const repo = setup();
    const outputs = join(repo.root, "..", "github-output");
    writeFileSync(outputs, "earlier=1\n");
    const env = { GITHUB_OUTPUT: outputs };
    repo.commit({ "docs/x.md": "changed\n" });
    const proven = capture(repo.root, env);
    const args = ["proof", "--against", repo.base, "--github-output"];
    expect(await ciCommand([...args, "--exit-code"], proven.io)).toBe(0);
    expect(proven.out()).toContain(
      `has the tree of ${repo.base.slice(0, 8)} apart from 1 ignored path`,
    );
    expect(readFileSync(outputs, "utf8")).toBe(
      `earlier=1\nproven=true\nmatched_commit=${repo.base}\ndiff_count=0\n`,
    );

    repo.commit({ "src/a.ts": "b\n" });
    writeFileSync(outputs, "");
    const not = capture(repo.root, env);
    expect(await ciCommand(args, not.io)).toBe(0);
    expect(not.out()).toContain("Not proven: 1 path differ");
    expect(not.out()).toContain("  src/a.ts");
    expect(readFileSync(outputs, "utf8")).toBe("proven=false\nmatched_commit=\ndiff_count=1\n");
    expect(await ciCommand([...args, "--exit-code"], capture(repo.root, env).io)).toBe(1);
  });

  it("fails open: outside a repository, nothing to compare, or no GITHUB_OUTPUT, exit 0", async () => {
    const outside = capture("/");
    expect(await ciCommand(["proof", "--against", "HEAD", "--github-output"], outside.io)).toBe(0);
    expect(outside.err()).toContain("not inside a git worktree; nothing proven");
    expect(outside.err()).toContain("GITHUB_OUTPUT is not set; wrote no outputs");
    const repo = setup();
    const missing = capture(repo.root);
    expect(await ciCommand(["proof", "--against", "f".repeat(40)], missing.io)).toBe(0);
    expect(missing.out()).toContain("no --against commit could be compared");
    expect(missing.out()).toContain(`${"f".repeat(40)}: unavailable, not a commit here`);
  });

  it("prints squeal-ci-proof/1 with --json", async () => {
    const repo = setup();
    const head = repo.commit({ "docs/x.md": "changed\n" });
    const c = capture(repo.root);
    expect(await ciCommand(["proof", "--head", head, "--against", repo.base, "--json"], c.io)).toBe(
      0,
    );
    expect(JSON.parse(c.out())).toEqual({
      format: "squeal-ci-proof/1",
      proven: true,
      head,
      matchedCommit: repo.base,
      comparedCommit: repo.base,
      guardCoverage: "inputs-only",
      ignoredChangedPaths: ["docs/x.md"],
      treeDiffPaths: [],
      diffCount: 0,
      candidates: [{ against: repo.base, commit: repo.base, status: "proven", diffCount: 0 }],
      warnings: [expect.stringContaining("the guard covers declared inputs only")],
    });
    expect(c.err()).toContain("the guard covers declared inputs only");
  });
});
