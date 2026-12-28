import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { describe, expect, it } from "vitest";
import { type CliIo, main } from "../../src/cli/main.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import { rootVersion } from "../../src/harness/build.js";
import { TEST_VERSION } from "../fixed-version.js";
import { appendRevisions, check, fakeRepo, seedStore, state } from "../status/helpers.js";
import { seedLogin as seedWhyLogin } from "../status/why-seed.js";

const NOW = Date.UTC(2026, 9, 4, 12, 0, 0);
const CLI = resolve(import.meta.dirname, "../../src/cli/index.ts");
const TSX = pathToFileURL(createRequire(import.meta.url).resolve("tsx")).href;

function run(argv: string[], cwd: string, env: CliIo["env"] = {}) {
  let stdout = "";
  let stderr = "";
  const io: CliIo = {
    stdout: (text) => {
      stdout += text;
    },
    stderr: (text) => {
      stderr += text;
    },
    cwd,
    now: () => NOW,
    // A Codex shell's CODEX_SESSION_ID would add a line to status (spec 002 D6).
    env,
  };
  const code = main(argv, io);
  return { code, stdout, stderr };
}

/** Worktree `b` inherited `auth > login` from run `run-a1`, whose log is written. */
function seedLogin() {
  const repo = fakeRepo();
  const b = seedWhyLogin(repo, seedStore(repo));
  const runDir = join(repo.commonDir, "squeal", "runs", "run-a1");
  mkdirSync(runDir, { recursive: true });
  writeFileSync(
    join(runDir, "vitest.log"),
    "[stdout] src/auth.test.ts: logging in\n[stdout] src/other.test.ts: other file\n",
  );
  return { ...repo, b };
}

function seededRepo() {
  const repo = fakeRepo();
  const store = seedStore(repo);
  appendRevisions(store, repo.mainId, 3, { head: null, dirty: false });
  store.knownStates.upsertMany([
    state(repo.mainId, check("src/a.test.ts", "adds"), {
      outcome: "fail",
      summary: "expected 3, received 4",
      fingerprint: "AssertionError: expected 3, received 4",
      observedAt: 3,
    }),
  ]);
  return repo;
}

describe("squeal status", () => {
  it("prints the human status and exits 0", () => {
    const repo = seededRepo();

    const { code, stdout, stderr } = run(["status"], repo.main);

    expect(code).toBe(0);
    expect(stderr).toBe("");
    expect(stdout.split("\n").slice(0, 8)).toEqual([
      "Revision: 3",
      // Row 005-90: nothing is listed, so no counts; a stored failure is still counted.
      "Squeal is still starting in this worktree and has no results yet. `squeal status --wait 60000 <path>...` waits for the files you change.",
      // Row 011-26 (gh-45): what is not current, here that nothing is listed.
      "Known failures: 1 (1 test); the daemon has not listed this worktree's test files yet",
      "  FAIL  src/a.test.ts > adds",
      "        expected 3, received 4",
      "        observed at revision 3, current",
      // Review 001-417 B3: no stored result produced it.
      "        recorded at an unknown time and load: the result that produced it is no longer identifiable in the store",
      "Full-suite checkpoint: none completed at any revision (the counts are for revision 3; `squeal run --all` requests one)",
    ]);
  });

  it("names the Codex command in a Codex shell, where squeal is not on the PATH (defect 27)", () => {
    const repo = seededRepo();
    const env = { CODEX_SESSION_ID: "thread-1", PLUGIN_ROOT: "/opt/codex/squeal" };

    const { stdout } = run(["status"], repo.main, env);

    const command =
      "node --disable-warning=ExperimentalWarning /opt/codex/squeal/dist/cli/squeal.mjs";
    expect(stdout).toContain(
      `Full-suite checkpoint: none completed at any revision (the counts are for revision 3; \`${command} run --all\` requests one)`,
    );
    expect(stdout).not.toMatch(/`squeal /);
  });

  it("emits the versioned snapshot with --json", () => {
    const repo = seededRepo();

    const { code, stdout } = run(["status", "--json"], repo.main);

    expect(code).toBe(0);
    expect(JSON.parse(stdout)).toEqual(readStatus(repo.main, { now: () => NOW }));
    expect(JSON.parse(stdout)).toMatchObject({ schemaVersion: 1, available: true, revision: 3 });
  });

  it("reports an unavailable status on stdout and exits 1", () => {
    const repo = fakeRepo();

    const human = run(["status"], repo.main);
    const json = run(["status", "--json"], repo.main);

    expect(human.code).toBe(1);
    expect(human.stdout).toMatch(/^Status unavailable, no Squeal store at /);
    expect(json.code).toBe(1);
    expect(JSON.parse(json.stdout)).toMatchObject({ available: false, reason: "no-store" });
  });

  it("rejects unknown options", () => {
    const { code, stderr } = run(["status", "--yaml"], fakeRepo().main);

    expect(code).toBe(2);
    expect(stderr).toContain('squeal status: unknown option "--yaml"');
  });
});

describe("squeal why", () => {
  it("prints the history of one check", () => {
    const repo = seededRepo();

    const { code, stdout } = run(["why", "src/a.test.ts > adds"], repo.main);

    expect(code).toBe(0);
    expect(stdout).toContain("Check: src/a.test.ts > adds\n");
    expect(stdout).toContain("Known state: FAIL, current, observed at revision 3\n");
  });

  it("emits the report with --json, before or after the name", () => {
    const repo = seededRepo();

    const after = run(["why", "adds", "--json"], repo.main);
    const before = run(["why", "--json", "adds"], repo.main);

    expect(after.code).toBe(0);
    expect(JSON.parse(after.stdout)).toMatchObject({
      schemaVersion: 1,
      found: true,
      check: check("src/a.test.ts", "adds"),
    });
    expect(before.stdout).toBe(after.stdout);
  });

  it("prints the check's console lines from its run log with --include-logs", () => {
    const repo = seedLogin();

    const plain = run(["why", "auth > login"], repo.b.root);
    const logs = run(["why", "--include-logs", "auth > login"], repo.b.root);

    expect(plain.stdout).toContain("--include-logs prints the console lines of src/auth.test.ts");
    expect(plain.stdout).not.toContain("logging in");
    expect(logs.code).toBe(0);
    expect(logs.stdout).toContain(
      "Console of src/auth.test.ts in this log (1 line):\n  [stdout] src/auth.test.ts: logging in\n",
    );
    expect(logs.stdout).not.toContain("other file");
  });

  it("exits 1 when no check matches", () => {
    const repo = seededRepo();

    const { code, stdout } = run(["why", "nope"], repo.main);

    expect(code).toBe(1);
    expect(stdout).toBe('No check matches "nope" in this worktree.\n');
  });

  it("needs exactly one check name", () => {
    const repo = seededRepo();

    expect(run(["why"], repo.main)).toMatchObject({ code: 2 });
    expect(run(["why", "a", "b"], repo.main).stderr).toContain(
      "squeal why: expected one check name",
    );
  });
});

describe("squeal", () => {
  it("lists status and why in the help", () => {
    const { code, stdout } = run(["--help"], fakeRepo().main);

    expect(code).toBe(0);
    expect(stdout).toContain("squeal status [--full] [--notes] [--json]");
    expect(stdout).toContain("squeal why <check> [--include-logs] [--json]");
  });

  // Rows 011-406 and 011-407 (gh-169, gh-242): a folder's selection, and where the JSON is told.
  it("names the folder selection and the status JSON reference in the help", () => {
    const text = run(["--help"], fakeRepo().main).stdout.replace(/\s+/g, " ");

    expect(text).toContain("a folder: the listed test files under it;");
    expect(text).toContain(
      'every field, result, reason and exit code: "Status JSON" in the squeal skill\'s references/commands.md',
    );
  });

  // Row 019-51 (019 D6 "Command", "Narrow run"): both forms of a group's run.
  it("names squeal run <group> and its path form in the help", () => {
    const { code, stdout } = run(["--help"], fakeRepo().main);

    expect(code).toBe(0);
    const lines = stdout.split("\n");
    const whole = lines.indexOf("  squeal run <group> [--wait [<ms>]]");
    const narrow = lines.indexOf("  squeal run <group> <path>... [--wait [<ms>]]");
    expect(whole).toBeGreaterThan(lines.indexOf("  squeal run --slow [--wait <ms>]"));
    expect(narrow).toBeGreaterThan(whole);
    expect(
      lines
        .slice(whole + 1, narrow)
        .join(" ")
        .replace(/\s+/g, " "),
    ).toContain(
      "Run one group of checks in squeal.config.json now, whatever its moment; with --wait, wait for its results",
    );
    const rule = lines
      .slice(narrow + 1, narrow + 9)
      .join(" ")
      .replace(/\s+/g, " ");
    expect(rule).toContain(
      "Run now only the group's test files the paths select, whatever its moment",
    );
    // Review 0.1.412 S1: the whole edit rule, as commands.md and 019 D6 give it.
    expect(rule).toContain(
      "a test file selects itself; another path its namesakes or, with none, its direct importers, then the runner.tierSize shortest of its other direct importers; with --wait, wait for those files only",
    );
  });

  it("still prints the version", () => {
    const { code, stdout } = run(["--version"], fakeRepo().main);

    expect(code).toBe(0);
    expect(stdout).toBe(`${TEST_VERSION}\n`);
  });

  // Review 011-425 B1: the worker's version is fixed, so the root manifest's
  // version is read by a child from the sources, which no build or test pins.
  it("prints the root manifest's version when run from the sources", () => {
    const child = spawnSync(process.execPath, ["--import", TSX, CLI, "--version"], {
      cwd: fakeRepo().main,
      encoding: "utf8",
      timeout: 60_000,
    });

    expect(child.status).toBe(0);
    expect(child.stdout).toBe(`${rootVersion()}\n`);
  }, 70_000); // Longer than the child's own limit: compiling the sources can take seconds.
});
