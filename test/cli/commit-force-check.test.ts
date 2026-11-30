import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { PROOF_RETRY, RUN_RETRY } from "../../src/cli/commit-side-listing-words.js";
import type { CliIo } from "../../src/cli/main.js";
import { proofWords } from "../../src/cli/proof-side-words.js";
import { remoteCommand } from "../../src/cli/remote.js";
import { listingOutage } from "../../src/cli/remote-outage-text.js";
import { statusWords } from "../../src/cli/status-at-side-words.js";
import { daemonFacts } from "../../src/core/commit-side/daemon.js";
import { daemonOpenFacts } from "../../src/core/commit-side/daemon-proof.js";
import { decide } from "../../src/core/commit-side/side.js";
import { appendNote } from "../../src/core/notes.js";
import { readMachines, recordMachine } from "../../src/core/runner-host/remote/machines-store.js";
import { remoteSettingsPath } from "../../src/core/runner-host/remote/settings.js";
import { nextCheckText } from "../../src/core/runner-host/remote/summary.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type {
  AbsolutePath,
  EpochMs,
  RevisionNumber,
  WorktreeId,
} from "../../src/core/types/common.js";
import type { DaemonRequest } from "../../src/core/types/daemon.js";
import { NOW, ref, repoWith } from "./status-wait-fixture.js";

/*
 * Review 0.1.676 B3 (row 026-59; spec 026 D12.3): proof and `status --at`
 * read a commit daemon, which runs in its own worktree. The command they
 * name to force its refused disk's check puts that worktree's machine to
 * sleep, never the machine of the worktree the user runs them in.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-commit-force-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const DISK = "degraded disk: 22 ms/sync, limit 10 ms";
const CHECK = NOW + 300_000;
const TAIL = "background runs of vitest; planning remote; environment match-local";
const REFUSED = `command cmd:commit-1: refused (${DISK}); ${nextCheckText(CHECK, true)}; ${TAIL}`;
const LISTING = `runner testFiles failed: remote cmd:commit-1 refused: ${DISK}; not planned here (whenLost "not-run")`;
const COMMIT_ID = "commit-tree-id" as WorktreeId;

/** An ordinary worktree and a commit worktree, each with a tracked machine; the commit daemon's remote refused. */
function worktrees() {
  const ordinary = join(scratch, "ordinary");
  // A space: the command must quote it.
  const commit = join(scratch, "commit tree");
  for (const dir of [join(ordinary, "src"), commit]) mkdirSync(dir, { recursive: true });
  const { store } = repoWith([], []);
  store.worktrees.upsert({
    id: COMMIT_ID,
    root: commit as AbsolutePath,
    commonDir: join(ordinary, ".git") as AbsolutePath,
    isMain: false,
    registeredAt: 1,
    daemon: null,
  });
  writeRemoteSummary(store, COMMIT_ID, REFUSED);
  appendNote(store, COMMIT_ID, {
    at: NOW as EpochMs,
    revision: 1 as RevisionNumber,
    text: LISTING,
    topic: "daemon",
    notRun: {
      kind: "not-planned",
      remote: "cmd:commit-1",
      state: "refused",
      why: DISK,
    },
  });
  const env = {
    XDG_CONFIG_HOME: join(scratch, "config"),
    XDG_STATE_HOME: join(scratch, "state"),
    HOME: join(scratch, "home"),
    PATH: process.env.PATH,
  };
  mkdirSync(join(scratch, "config", "squeal"), { recursive: true });
  writeFileSync(
    remoteSettingsPath(env),
    JSON.stringify({
      repositories: {
        "/repo": {
          provider: "command",
          providerConfig: { acquire: ["unused"], sleep: [process.execPath, "-e", ""] },
        },
      },
    }),
  );
  for (const [id, root] of [
    ["cmd:ordinary-1", ordinary],
    ["cmd:commit-1", commit],
  ] as const) {
    recordMachine(
      {
        provider: "command",
        id,
        worktreeId: id as WorktreeId,
        worktreeRoot: root,
        repositoryKey: "/repo",
        destination: "dev@host",
        sshArgs: [],
        places: { node: "node", cache: "c" },
        capabilities: { hasGitRepository: false, sleepOnIdle: true, ephemeralHostKey: false },
        status: "awake",
        createdAt: 1,
        lastUsedAt: 2,
      },
      env,
    );
  }
  return { store, ordinary, commit, env };
}

/** The `squeal remote sleep ...` a text names, as the shell splits it. */
function forceCommand(text: string): string[] {
  const command = /`(squeal remote sleep[^`]*)`/.exec(text)?.[1];
  if (command === undefined) throw new Error(`no force command in: ${text}`);
  return [...command.matchAll(/'((?:[^']|'\\'')*)'|(\S+)/g)].map(
    (m) => m[2] ?? (m[1] ?? "").replaceAll(`'\\''`, "'"),
  );
}

/** Runs `args` (after `squeal`) in `cwd`; the worktree whose daemon it asked. */
async function run(args: readonly string[], env: NodeJS.ProcessEnv, cwd: string) {
  const asked: string[] = [];
  const io: CliIo = { stdout: () => {}, stderr: () => {}, env, cwd };
  // `squeal remote` is the command; its subcommand and arguments follow.
  const code = await remoteCommand(args.slice(2), io, {
    ask: async (root: AbsolutePath, _request: DaemonRequest) => {
      asked.push(root);
      return null;
    },
  });
  return { code, asked };
}

describe("a commit daemon's force command targets its own worktree (review 0.1.676 B3)", () => {
  it("status --at names the commit worktree, and the command sleeps its machine from an ordinary worktree", async () => {
    const w = worktrees();
    const facts = daemonFacts(w.store, {
      commit: "0123abcde",
      asked: {
        root: w.commit as AbsolutePath,
        setup: { phase: "ready" },
        asks: [],
        files: [],
        pending: new Set(),
        problems: [],
        groupOf: () => "default",
      },
      treeId: COMMIT_ID,
      rows: [],
      inCommit: () => true,
      outageOf: listingOutage,
    });
    const state = statusWords(decide(facts.side, facts.file(ref("src/new.test.ts"))), {
      commit: "0123abcde",
      own: "own" as WorktreeId,
    });
    const text = state.state === "not determined" ? state.reason : "";
    expect(text).toContain(`\`squeal remote sleep '${w.commit}'\``);
    expect(text).toContain(
      `its disk is measured again at the first run or wait from ${new Date(CHECK).toISOString()}`,
    );
    expect(text.endsWith(RUN_RETRY)).toBe(true);
    const args = forceCommand(text);
    expect(args).toEqual(["squeal", "remote", "sleep", w.commit]);
    const { code, asked } = await run(args, w.env, join(w.ordinary, "src"));
    expect(code).toBe(0);
    expect(asked).toEqual([w.commit]);
    const status = Object.fromEntries(readMachines(w.env).machines.map((m) => [m.id, m.status]));
    expect(status).toEqual({ "cmd:ordinary-1": "awake", "cmd:commit-1": "sleeping" });
  });

  it("proof names it for a file the commit daemon does not list", () => {
    const w = worktrees();
    const facts = daemonOpenFacts(w.store, {
      commit: "0123abcde",
      treeId: COMMIT_ID,
      outageOf: listingOutage,
    });
    const side = proofWords(decide(facts.side, facts.file(ref("src/new.test.ts"))), {
      commit: "0123abcde",
    });
    const text = side.end.end === "unknown" ? side.end.reason : "";
    expect(text).toContain(`\`squeal remote sleep '${w.commit}'\``);
    expect(text.endsWith(PROOF_RETRY)).toBe(true);
  });
});
