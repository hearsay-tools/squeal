import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { pathToFileURL } from "node:url";
import { afterAll, describe, expect, it } from "vitest";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import { childEnv, ping } from "../daemon/helpers.js";
import { until } from "../e2e/support.js";
import { VERSION_ARGS } from "../fixed-version.js";
import { runMissingConfig } from "../helpers/baseline.js";
import { freshOutcomes, NEW, OLD } from "./stamps-repo.js";
import { OPTIMIZED } from "./touched-repo.js";

/*
 * Review wave-13f B4 (task 001-176), under a real daemon run from the
 * sources: the daemon's Vitest instance opens while `src/mod.js` holds NEW,
 * and Vite's optimizer bundles it through the alias at that open. Then OLD
 * is written back. The stored result must be what a fresh adapter gives on
 * OLD.
 *
 * Since row 021-26 (spec 021 D20.1) the instance runs in a runner host that
 * opens on the first call that needs it: the baseline's, after the
 * scheduler's first key scan. A reopen after an idle close (D20.2) makes its
 * instance the same way. So a `git` on the daemon's PATH holds the daemon's
 * first git call after Vite made its cache directory, which it does as the
 * instance opens, until the bundle holds NEW; then it restores OLD and runs
 * the real git.
 */

const REPO = resolve(import.meta.dirname, "../..");
const CLI = join(REPO, "src/cli/index.ts");
const TSX = pathToFileURL(createRequire(import.meta.url).resolve("tsx")).href;
/** Inside the repository, so the fixture resolves `vitest` from its `node_modules`. Git-ignored. */
const scratch = join(REPO, "test/fixtures/vitest/.tmp", `optimizer-start-${randomUUID()}`);
const runtime = realpathSync(mkdtempSync("/tmp/sq-"));
/** Outside the worktree, so the watcher never sees them. */
const shims = realpathSync(mkdtempSync("/tmp/sq-git-"));
const SLOW = { timeout: 600_000 } as const;
const SETTLE_MS = 300_000;

const daemons: ChildProcess[] = [];
afterAll(async () => {
  for (const daemon of daemons) daemon.kill("SIGTERM");
  await Promise.all(
    daemons.map((d) => (d.exitCode === null ? new Promise((done) => d.once("exit", done)) : null)),
  );
  for (const dir of [scratch, runtime, shims]) rmSync(dir, { recursive: true, force: true });
});

const git = (cwd: string, args: readonly string[]) =>
  execFileSync("git", args, { cwd, stdio: "pipe", encoding: "utf8" });

function createRepo(observe: boolean): string {
  const main = join(scratch, randomUUID());
  const files = {
    ...OPTIMIZED,
    "squeal.config.json": runMissingConfig(JSON.stringify({ observe: { runtimeInputs: observe } })),
  };
  for (const [path, text] of Object.entries(files)) {
    if (text === "") continue;
    mkdirSync(dirname(join(main, path)), { recursive: true });
    writeFileSync(join(main, path), text);
  }
  git(main, ["init", "-q", "-b", "main"]);
  git(main, ["add", "-A"]);
  git(main, ["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-qm", "fixture"]);
  return realpathSync(main);
}

/** A `git` stand-in's directory and the log of every call it took. */
interface Shim {
  readonly dir: string;
  readonly log: string;
}

/**
 * A directory holding a `git` that, once, at the first call after Vite made
 * its cache directory under `root`, waits for an optimizer bundle there
 * holding NEW, writes OLD to `src/mod.js` and marks `planted`; every call
 * then runs the real git. Each call appends one line to `log`: time, pid,
 * ppid, whether it claimed the write, and its arguments.
 */
function gitShim(root: string, planted: string): Shim {
  const dir = join(shims, randomUUID());
  mkdirSync(dir);
  const real = execFileSync("sh", ["-c", "command -v git"], { encoding: "utf8" }).trim();
  const once = join(dir, "once");
  const log = join(dir, "calls.log");
  const old = join(dir, "old");
  writeFileSync(old, OLD);
  const cache = join(root, "node_modules/.vite");
  const target = join(root, "src/mod.js");
  // Same file system as the target, so `mv` is one rename; outside the
  // watched tree.
  const temp = join(root, ".git/sq-old.$$");
  const script = [
    "#!/bin/sh",
    "claimed=no",
    // `mkdir` claims the call atomically: the daemon starts several git
    // calls within milliseconds, and a test-then-create let three of them
    // through.
    `if [ -d '${cache}' ] && mkdir '${once}' 2>/dev/null; then`,
    "  claimed=yes",
    "  i=0",
    `  while ! grep -rqs '"new"' '${cache}'; do`,
    "    i=$((i+1)); [ $i -gt 1200 ] && break; sleep 0.1",
    "  done",
    // OLD lands whole in one rename: no reader sees it half-written, and a
    // second writer would write the same bytes.
    `  if [ $i -le 1200 ]; then cp '${old}' "${temp}" && mv -f "${temp}" '${target}' && : > '${planted}'; else claimed=timeout; fi`,
    "fi",
    `printf '%s pid=%s ppid=%s claimed=%s args=%s\\n' "$(date +%s.%N)" "$$" "$PPID" "$claimed" "$*" >> '${log}'`,
    `exec '${real}' "$@"`,
    "",
  ].join("\n");
  writeFileSync(join(dir, "git"), script);
  chmodSync(join(dir, "git"), 0o755);
  return { dir, log };
}

/** The shim's call log, for a failure message. */
const callsOf = (shim: Shim) =>
  existsSync(shim.log) ? readFileSync(shim.log, "utf8") : "(no git call logged)";

async function startDaemon(root: string, shim: Shim): Promise<void> {
  const env = { ...childEnv(runtime), PATH: `${shim.dir}:${process.env.PATH ?? ""}` };
  const child = spawn(process.execPath, [...VERSION_ARGS, "--import", TSX, CLI, "daemon", root], {
    cwd: root,
    env,
    stdio: "ignore",
  });
  daemons.push(child);
  const { socketPathFor } = await import("../../src/core/daemon/paths.js");
  const socket = socketPathFor(worktreeIdFor(root), env);
  await until(`the daemon of ${root}`, SETTLE_MS, async () => {
    const answer = await ping(socket, 1_000);
    return answer?.phase === "ready" ? answer : null;
  });
}

/** Once a checkpoint completed and nothing is queued or running. */
const settle = (root: string) =>
  until("the daemon to settle", SETTLE_MS, async () => {
    const s = readStatus(root);
    if (!s.available) return null;
    const quiet =
      s.fullSuite.lastCompletedRevision !== null &&
      s.runnerPartPending !== true &&
      s.counts.pending + s.testFilesWithoutChecks.pending === 0;
    return quiet ? s : null;
  });

/** Validity and outcome of each test check of one test file, as the store holds them. */
function stateOf(root: string, testPath: string): string[] {
  const db = new DatabaseSync(join(root, ".git/squeal/store.sqlite"), { readOnly: true });
  try {
    const rows = db
      .prepare(
        "SELECT k.validity, k.outcome FROM known_states k JOIN checks c ON c.id = k.check_id WHERE k.worktree_id = ? AND c.test_path = ? AND c.kind = 'test' ORDER BY c.full_name",
      )
      .all(worktreeIdFor(root), testPath) as { validity: string; outcome: string }[];
    return rows.map((r) => `${r.validity} ${r.outcome}`);
  } finally {
    db.close();
  }
}

describe("an optimizer bundle built as the daemon's Vitest instance opens (review wave-13f B4)", () => {
  it.each([true, false])(
    "stores what a fresh adapter gives on the restored bytes (observe %s)",
    SLOW,
    async (observe) => {
      const root = createRepo(observe);
      const planted = join(shims, `planted-${randomUUID()}`);
      writeFileSync(join(root, "src/mod.js"), NEW);
      const shim = gitShim(root, planted);
      await startDaemon(root, shim);
      await settle(root);

      expect(
        existsSync(planted),
        `the bundle held NEW at the open; git calls:\n${callsOf(shim)}`,
      ).toBe(true);
      expect(
        readFileSync(join(root, "src/mod.js"), "utf8"),
        `src/mod.js holds OLD once; git calls:\n${callsOf(shim)}`,
      ).toBe(OLD);
      expect(stateOf(root, "test/optimized.test.ts")).toEqual(["current fail"]);
      expect(await freshOutcomes(root, [{ project: "", path: "test/optimized.test.ts" }])).toEqual([
        ["", "test/optimized.test.ts", "fail"],
      ]);
    },
  );
});
