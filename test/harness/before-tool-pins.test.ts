import { existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { SenderWithLease, WriterFor } from "../../src/core/delivery/sent-store.js";
import { readTurn } from "../../src/core/delivery/turn.js";
import { omittedTestFilesMetaKey } from "../../src/core/scheduler/omitted-test-files.js";
import { storePaths } from "../../src/core/store/paths.js";
import { preToolUse as antigravityPreToolUse } from "../../src/harness/antigravity/handlers.js";
import { ANTIGRAVITY_TRAITS } from "../../src/harness/antigravity/traits.js";
import { preToolUse as claudePreToolUse } from "../../src/harness/claude-code/hooks/pre-tool-use.js";
import { CLAUDE_CODE_TRAITS } from "../../src/harness/claude-code/traits.js";
import { preToolUse as codexPreToolUse } from "../../src/harness/codex/handlers.js";
import { CODEX_TRAITS } from "../../src/harness/codex/traits.js";
import { bridgeDeps } from "../../src/harness/opencode/bridge.js";
import { before as opencodeBefore } from "../../src/harness/opencode/bridge-turn.js";
import { toolCall as piToolCall } from "../../src/harness/pi/run.js";
import { workerDeps } from "../../src/harness/pi/worker.js";
import { type HookLocation, openContext } from "../../src/harness/shared/context.js";
import { fakeRepo } from "../status/helpers.js";
import { outsideGit } from "./bundle-helpers.js";
import { SESSION, type SquealRepo, squealRepo } from "./helpers.js";

/*
 * Row 011-469 (wave 135 W1): before-tool pins at the five adapter entry points
 * (`docs/specifications/011-core/research/harness-traits.md`). Every pin goes
 * through today's adapter entry point so rows 011-471 and 011-472 keep the
 * exact observable behaviour unchanged.
 */

const SENTINEL_COMMAND = "/sentinel/squeal-cli";

interface RepoRef {
  readonly root: string;
  readonly commonDir: string;
}

interface CallOpts {
  readonly command?: string;
  readonly cwd?: string;
  readonly toolCwd?: string;
  readonly workdir?: string;
  readonly cliCommand?: string;
  readonly now?: () => number;
  readonly writer?: WriterFor;
}

interface AdapterCase {
  readonly name: string;
  readonly editTool: string;
  readonly shellTool: string;
  readonly readOnlyTool: string;
  readonly expectedCommand: string;
  readonly opensOnNonEdit: boolean;
  readonly call: (repo: RepoRef, tool: string, opts?: CallOpts) => Promise<string | null>;
}

const locationOf = (repo: RepoRef): HookLocation => ({
  root: repo.root,
  commonDir: repo.commonDir,
});

const baseDeps = (opts: CallOpts = {}) => ({
  env: {},
  ensureDaemon: async () => "alive" as const,
  ...(opts.cliCommand === undefined ? {} : { command: opts.cliCommand }),
  ...(opts.now === undefined ? {} : { now: opts.now }),
  ...(opts.writer === undefined ? {} : { writer: opts.writer }),
});

const ADAPTERS: readonly AdapterCase[] = [
  {
    name: "claude-code",
    editTool: "Edit",
    shellTool: "Bash",
    readOnlyTool: "Read",
    expectedCommand: "squeal",
    opensOnNonEdit: true,
    async call(repo, tool, opts = {}) {
      // Production Claude Code deps omit `command`, so `formatDelta` prints `squeal`.
      const { cliCommand: _unused, ...rest } = opts;
      const out = await claudePreToolUse(
        {
          session_id: SESSION,
          cwd: opts.cwd ?? repo.root,
          hook_event_name: "PreToolUse",
          tool_name: tool,
          ...(opts.command === undefined ? {} : { command: opts.command }),
        },
        locationOf(repo),
        { ...baseDeps(rest), harness: CLAUDE_CODE_TRAITS },
      );
      const specific = (
        out?.output as { hookSpecificOutput?: { permissionDecisionReason?: string } } | undefined
      )?.hookSpecificOutput;
      return specific?.permissionDecisionReason ?? null;
    },
  },
  {
    name: "codex",
    editTool: "apply_patch",
    shellTool: "Bash",
    readOnlyTool: "Read",
    expectedCommand: SENTINEL_COMMAND,
    opensOnNonEdit: true,
    async call(repo, tool, opts = {}) {
      const out = await codexPreToolUse(
        {
          session_id: SESSION,
          cwd: opts.cwd ?? repo.root,
          hook_event_name: "PreToolUse",
          tool_name: tool,
          ...(opts.command === undefined ? {} : { command: opts.command }),
        },
        locationOf(repo),
        { ...baseDeps({ cliCommand: SENTINEL_COMMAND, ...opts }), harness: CODEX_TRAITS },
      );
      const specific = (
        out as { hookSpecificOutput?: { permissionDecisionReason?: string } } | null
      )?.hookSpecificOutput;
      return specific?.permissionDecisionReason ?? null;
    },
  },
  {
    name: "antigravity",
    editTool: "write_file",
    shellTool: "run_command",
    readOnlyTool: "view_file",
    expectedCommand: SENTINEL_COMMAND,
    opensOnNonEdit: true,
    async call(repo, tool, opts = {}) {
      const out = await antigravityPreToolUse(
        {
          conversationId: SESSION,
          cwd: opts.cwd ?? repo.root,
          workspacePaths: [repo.root],
          hookEventName: "PreToolUse",
          toolName: tool,
          ...(opts.command === undefined ? {} : { command: opts.command }),
          ...(opts.toolCwd === undefined ? {} : { toolCwd: opts.toolCwd }),
        },
        locationOf(repo),
        { ...baseDeps({ cliCommand: SENTINEL_COMMAND, ...opts }), harness: ANTIGRAVITY_TRAITS },
      );
      return (out as { reason?: string } | null)?.reason ?? null;
    },
  },
  {
    name: "opencode",
    editTool: "edit",
    shellTool: "bash",
    readOnlyTool: "read",
    expectedCommand: SENTINEL_COMMAND,
    opensOnNonEdit: true,
    async call(repo, tool, opts = {}) {
      const out = await opencodeBefore(
        {
          kind: "before",
          consumer: { sessionId: SESSION },
          worktree: repo.root,
          pid: process.pid,
          tool,
          ...(opts.command === undefined ? {} : { command: opts.command }),
          ...(opts.workdir === undefined ? {} : { workdir: opts.workdir }),
        },
        {
          ...bridgeDeps(new URL("file:///pkg/dist/hooks/before.mjs"), {
            worktree: repo.root,
            pid: process.pid,
          }),
          ...baseDeps({ cliCommand: SENTINEL_COMMAND, ...opts }),
        },
      );
      return out.reason;
    },
  },
  {
    name: "pi",
    editTool: "edit",
    shellTool: "bash",
    readOnlyTool: "read",
    expectedCommand: SENTINEL_COMMAND,
    opensOnNonEdit: false,
    call(repo, tool, opts = {}) {
      return piToolCall(
        {
          sessionId: SESSION,
          cwd: opts.cwd ?? repo.root,
          toolName: tool,
          ...(opts.command === undefined ? {} : { command: opts.command }),
        },
        {
          ...workerDeps(new URL("file:///pkg/dist/worker.mjs")),
          ...baseDeps({ cliCommand: SENTINEL_COMMAND, ...opts }),
        },
      );
    },
  },
];

const repoRef = (r: SquealRepo): RepoRef => ({ root: r.root, commonDir: r.repo.commonDir });

async function withOpen(
  r: SquealRepo,
  fn: (ctx: NonNullable<ReturnType<typeof openContext>>) => Promise<unknown>,
) {
  const ctx = openContext({ session_id: SESSION }, locationOf(repoRef(r)));
  if (ctx === null) throw new Error("expected open store");
  try {
    await fn(ctx);
  } finally {
    ctx.close();
  }
}

/** Registered with `math > adds` passing and a turn active. */
async function registered(): Promise<SquealRepo> {
  const r = squealRepo();
  r.apply(r.pass());
  await withOpen(r, async (ctx) => {
    await ctx.delivery.register(ctx.consumer);
    await ctx.delivery.startTurn(ctx.consumer);
  });
  return r;
}

/** Registered, then left idle. */
async function leftIdle(): Promise<SquealRepo> {
  const r = await registered();
  await withOpen(r, (ctx) => ctx.delivery.endTurn(ctx.consumer));
  expect(readTurn(r.store, r.consumer()).turn).toBe("idle");
  return r;
}

/** Registered with every file current and `testCommand.denyWhenCurrent` on. */
async function currentForTestCommand(): Promise<SquealRepo> {
  const r = await registered();
  r.store.meta.set(omittedTestFilesMetaKey(r.worktreeId), "0");
  r.policy({ testCommand: { denyWhenCurrent: true } });
  return r;
}

/** A `SenderWithLease` that declines the daemon lease so writes go straight to SQLite. */
const directSender: SenderWithLease = {
  leased: false,
  acquire: async () => false,
  send: async () => "not-taken",
  release: async () => {},
};

function countingNow(base = Date.now()) {
  let calls = 0;
  return {
    now: () => {
      calls++;
      return base;
    },
    count: () => calls,
  };
}

describe.each(ADAPTERS)("before-tool pins: $name", (adapter) => {
  it("(a) denies an edit once after an undelivered PASS -> FAIL with the exact reason and CLI command", async () => {
    const r = await registered();
    r.apply(r.fail());
    const reason = await adapter.call(repoRef(r), adapter.editTool);
    expect(reason).toBe(
      [
        "SQUEAL · 1 check changed (1 test) at revision 2",
        "Revision 2 (changed src/math.ts).",
        "",
        "FAIL  src/math.test.ts > math > adds",
        "      PASS -> FAIL, seen by Squeal's run at revision 1",
        "      expected 3 to be 4",
        "      at src/a.ts:3:5",
        "",
        `Full output: ${adapter.expectedCommand} why 'src/math.test.ts > math > adds'`,
        "",
        `Squeal policy interrupt.onRegression denied this ${adapter.editTool} call, so the edit was not applied. The same call can be re-issued; this regression does not deny again.`,
      ].join("\n"),
    );
    expect(await adapter.call(repoRef(r), adapter.editTool)).toBeNull();
  });

  it("(b) resumes an idle consumer on an edit with interrupt.onRegression off; non-edit resumes in four and opens nothing in Pi", async () => {
    const rEdit = await leftIdle();
    rEdit.policy({ interrupt: { onRegression: false } });
    rEdit.apply(rEdit.fail());
    expect(await adapter.call(repoRef(rEdit), adapter.editTool)).toBeNull();
    expect(readTurn(rEdit.store, rEdit.consumer()).turn).toBe("in-turn");

    const rRead = await leftIdle();
    let opens = 0;
    const writer: WriterFor = () => {
      opens++;
      return directSender;
    };
    expect(await adapter.call(repoRef(rRead), adapter.readOnlyTool, { writer })).toBeNull();
    if (adapter.opensOnNonEdit) {
      expect(opens).toBe(1);
      expect(readTurn(rRead.store, rRead.consumer()).turn).toBe("in-turn");
    } else {
      expect(opens).toBe(0);
      expect(readTurn(rRead.store, rRead.consumer()).turn).toBe("idle");
      const bare = fakeRepo();
      expect(
        await adapter.call({ root: bare.main, commonDir: bare.commonDir }, adapter.readOnlyTool),
      ).toBeNull();
      expect(existsSync(storePaths(bare.commonDir).database)).toBe(false);
    }
  });

  it("(c) denies a current test command once on the shell tool, using input cwd / worktree when toolCwd / workdir is absent", async () => {
    const r = await currentForTestCommand();
    expect(await adapter.call(repoRef(r), adapter.shellTool, { command: "ls" })).toBeNull();
    const reason = await adapter.call(repoRef(r), adapter.shellTool, { command: "npx vitest run" });
    expect(reason).toMatch(/^The command did not run\./);
    expect(reason).toContain("src/math.test.ts");
    expect(
      await adapter.call(repoRef(r), adapter.shellTool, { command: "npx vitest run" }),
    ).toBeNull();

    if (adapter.name === "antigravity") {
      // No `toolCwd`: input `cwd` decides whether the command runs inside the worktree.
      const rOut = await currentForTestCommand();
      expect(
        await adapter.call(repoRef(rOut), adapter.shellTool, {
          command: "npx vitest run",
          cwd: outsideGit(),
        }),
      ).toBeNull();
    }
    if (adapter.name === "opencode") {
      // Explicit `workdir` overrides `worktree`; omitting it above fell back to `worktree`.
      const rOut = await currentForTestCommand();
      expect(
        await adapter.call(repoRef(rOut), adapter.shellTool, {
          command: "npx vitest run",
          workdir: outsideGit(),
        }),
      ).toBeNull();
    }
  });

  it("(d) reads the clock the same number of times per scenario across the five adapters", async () => {
    // Edit denied: 1 in openSentStore (daemon liveness) + 1 in delivery.peek (live header).
    const rEdit = await registered();
    rEdit.apply(rEdit.fail());
    const editClock = countingNow();
    expect(
      await adapter.call(repoRef(rEdit), adapter.editTool, { now: editClock.now }),
    ).not.toBeNull();
    expect(editClock.count()).toBe(2);

    // Test command denied: 1 in openSentStore + 1 passed to denyCurrentTestCommand.
    const rTest = await currentForTestCommand();
    const testClock = countingNow();
    expect(
      await adapter.call(repoRef(rTest), adapter.shellTool, {
        command: "npx vitest run",
        now: testClock.now,
      }),
    ).not.toBeNull();
    expect(testClock.count()).toBe(2);

    // Shell silent (recognized test command, already denied): same 2 calls in all five.
    const silentTestClock = countingNow();
    expect(
      await adapter.call(repoRef(rTest), adapter.shellTool, {
        command: "npx vitest run",
        now: silentTestClock.now,
      }),
    ).toBeNull();
    expect(silentTestClock.count()).toBe(2);

    // Shell silent (non-test command): 1 in openSentStore for every-call adapters; 0 in Pi (no store open).
    const silentOtherClock = countingNow();
    expect(
      await adapter.call(repoRef(rTest), adapter.shellTool, {
        command: "ls",
        now: silentOtherClock.now,
      }),
    ).toBeNull();
    expect(silentOtherClock.count()).toBe(adapter.opensOnNonEdit ? 1 : 0);
  });

  it("(e) reads policy and recognizes the test command before the store opens", async () => {
    const r = await currentForTestCommand();
    writeFileSync(
      join(r.root, "package.json"),
      JSON.stringify({ scripts: { test: "vitest run" } }),
    );
    let opens = 0;
    const writer: WriterFor = () => {
      opens++;
      // Mutate both policy and package.json at store open: if either were read after, this would not deny.
      r.policy({ testCommand: { denyWhenCurrent: false } });
      writeFileSync(
        join(r.root, "package.json"),
        JSON.stringify({ scripts: { test: "echo not-a-test" } }),
      );
      return directSender;
    };
    const reason = await adapter.call(repoRef(r), adapter.shellTool, {
      command: "npm test",
      writer,
    });
    expect(opens).toBe(1);
    expect(reason).toMatch(/^The command did not run\./);

    // Converse: turning denyWhenCurrent on only once the store opens does not deny this call.
    const rOff = await registered();
    rOff.store.meta.set(omittedTestFilesMetaKey(rOff.worktreeId), "0");
    rOff.policy({ testCommand: { denyWhenCurrent: false } });
    writeFileSync(
      join(rOff.root, "package.json"),
      JSON.stringify({ scripts: { test: "vitest run" } }),
    );
    let offOpens = 0;
    const enableOnOpen: WriterFor = () => {
      offOpens++;
      rOff.policy({ testCommand: { denyWhenCurrent: true } });
      return directSender;
    };
    expect(
      await adapter.call(repoRef(rOff), adapter.shellTool, {
        command: "npm test",
        writer: enableOnOpen,
      }),
    ).toBeNull();
    expect(offOpens).toBe(adapter.opensOnNonEdit ? 1 : 0);
  });
});
