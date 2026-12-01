import { type ChildProcessByStdio, spawn } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { DatabaseSync } from "node:sqlite";
import type { Readable, Writable } from "node:stream";
import { fileURLToPath, pathToFileURL } from "node:url";
import { createCodePass } from "../../src/core/code/pass/index.js";
import type { Counter, PassSource } from "../../src/core/code/pass/types.js";
import {
  codeStorePath,
  isCodeStoreOpenFailure,
  openCodeStore,
} from "../../src/core/code/store/open.js";
import { lineHash } from "../../src/core/lint/fingerprint.js";
import { createLintPass } from "../../src/core/lint/pass/index.js";
import type { LintFile, LintProvider } from "../../src/core/lint/pass/provider.js";
import {
  isLintStoreOpenFailure,
  lintStorePath,
  openLintStore,
} from "../../src/core/lint/store/open.js";
import { rollback } from "../../src/core/store/connection.js";
import { RECOVERY_LOCK } from "../../src/core/store/mark.js";
import { storePaths } from "../../src/core/store/paths.js";
import type { FunctionCount } from "../../src/core/types/code.js";
import type { LintFinding } from "../../src/core/types/lint.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";

/*
 * Review 0.1.710 B1 (row 021-45): cross-process helper for corrupt-cache race
 * tests. One child holds `BEGIN EXCLUSIVE` on `locks/store-recovery.sqlite` and
 * replaces the corrupt cache while keeping the lock; a second child runs the
 * real `createCodePass` or `createLintPass` recovery, whose SQLite lock wait is
 * synchronous. Every step synchronizes over stdin/stdout lines, never sleeps.
 */

const MODE_ENV = "SQUEAL_RECOVERY_LOCK_TEST_MODE";
const PAYLOAD_ENV = "SQUEAL_RECOVERY_LOCK_TEST_PAYLOAD";
const TSX = pathToFileURL(createRequire(import.meta.url).resolve("tsx")).href;
const SELF = fileURLToPath(import.meta.url);
const WAIT_TIMEOUT_MS = 20_000;

export interface FileIdentity {
  readonly dev: number;
  readonly ino: number;
}

export interface HolderRequest {
  readonly kind: "code" | "lint";
  readonly commonDir: string;
  readonly corruptSentinel: string;
  readonly corruptFile: FileIdentity;
  readonly holderWorktreeId: string;
  readonly holderBlob: string;
  readonly holderKey?: string;
}

export interface PassRecoveryRequest {
  readonly kind: "code" | "lint";
  readonly commonDir: string;
  readonly root: string;
  readonly worktreeId: string;
  readonly filePath: string;
  readonly fileText: string;
  readonly fileBlob: string;
}

export type HolderEventMap = {
  locked: { readonly event: "locked" };
  replaced: {
    readonly event: "replaced";
    readonly corruptIntact: boolean;
    readonly replacementFile: FileIdentity;
  };
  released: { readonly event: "released"; readonly replacementIntact: boolean };
};

export type PassEventMap = {
  "corrupt-logged": { readonly event: "corrupt-logged"; readonly text: string };
  "open-returned": { readonly event: "open-returned" };
  done: {
    readonly event: "done";
    readonly logs: readonly string[];
    readonly errors: readonly string[];
    readonly reports: readonly string[];
  };
};

export interface ProtocolChild<Events extends Record<string, { readonly event: string }>> {
  waitFor<K extends keyof Events & string>(event: K, timeoutMs?: number): Promise<Events[K]>;
  saw(event: keyof Events & string): boolean;
  send(command: string): void;
  stop(): Promise<void>;
}

function spawnProtocolChild<Events extends Record<string, { readonly event: string }>>(
  mode: "holder" | "pass",
  payload: unknown,
): ProtocolChild<Events> {
  const child = spawn(
    process.execPath,
    ["--disable-warning=ExperimentalWarning", "--import", TSX, SELF],
    {
      env: {
        ...process.env,
        NODE_OPTIONS: "",
        [MODE_ENV]: mode,
        [PAYLOAD_ENV]: JSON.stringify(payload),
      },
      stdio: ["pipe", "pipe", "pipe"],
    },
  ) as ChildProcessByStdio<Writable, Readable, Readable>;

  const received: { readonly event: string }[] = [];
  const waiters: {
    readonly event: string;
    readonly resolve: (value: { readonly event: string }) => void;
    readonly reject: (error: Error) => void;
    readonly timer: NodeJS.Timeout;
  }[] = [];
  let stderr = "";
  let settled = false;
  let exitInfo = "";

  child.stderr.setEncoding("utf8").on("data", (chunk: string) => {
    stderr += chunk;
  });
  createInterface({ input: child.stdout }).on("line", (line) => {
    if (line.trim() === "") return;
    const parsed = JSON.parse(line) as { readonly event: string };
    received.push(parsed);
    for (let i = waiters.length - 1; i >= 0; i--) {
      const waiter = waiters[i];
      if (waiter !== undefined && waiter.event === parsed.event) {
        waiters.splice(i, 1);
        clearTimeout(waiter.timer);
        waiter.resolve(parsed);
      }
    }
  });
  const done = new Promise<void>((resolve) => {
    child.on("close", (code, signal) => {
      settled = true;
      exitInfo = `code=${code} signal=${signal} stderr=${stderr}`;
      for (const waiter of waiters.splice(0)) {
        clearTimeout(waiter.timer);
        waiter.reject(new Error(`${mode} child exited before "${waiter.event}" (${exitInfo})`));
      }
      resolve();
    });
  });

  return {
    waitFor<K extends keyof Events & string>(event: K, timeoutMs = WAIT_TIMEOUT_MS) {
      const already = received.find((e) => e.event === event);
      if (already !== undefined) return Promise.resolve(already as Events[K]);
      if (settled) {
        return Promise.reject(
          new Error(`${mode} child already exited before "${event}" (${exitInfo})`),
        );
      }
      return new Promise<Events[K]>((resolve, reject) => {
        const timer = setTimeout(() => {
          const idx = waiters.findIndex((w) => w.timer === timer);
          if (idx !== -1) waiters.splice(idx, 1);
          reject(
            new Error(
              `${mode} child did not emit "${event}" within ${timeoutMs} ms; stderr=${stderr}`,
            ),
          );
        }, timeoutMs);
        waiters.push({ event, resolve: (v) => resolve(v as Events[K]), reject, timer });
      });
    },
    saw: (event) => received.some((e) => e.event === event),
    send: (command) => void child.stdin.write(`${command}\n`),
    async stop() {
      if (!settled) {
        child.stdin.end();
        child.kill("SIGKILL");
      }
      await done;
    },
  };
}

/** Spawns a child process that acquires and holds `locks/store-recovery.sqlite`. */
export const startRecoveryLockHolder = (request: HolderRequest): ProtocolChild<HolderEventMap> =>
  spawnProtocolChild<HolderEventMap>("holder", request);

/** Spawns a child process that runs `createCodePass` or `createLintPass` recovery. */
export const startPassRecovery = (request: PassRecoveryRequest): ProtocolChild<PassEventMap> =>
  spawnProtocolChild<PassEventMap>("pass", request);

const CODE_ON: Policy = {
  ...DEFAULT_POLICY,
  complexity: { ...DEFAULT_POLICY.complexity, enabled: true },
  coverage: { ...DEFAULT_POLICY.coverage, enabled: false },
};
const LINT_ON: Policy = {
  ...DEFAULT_POLICY,
  complexity: { ...DEFAULT_POLICY.complexity, enabled: false },
  coverage: { ...DEFAULT_POLICY.coverage, enabled: false },
  lint: { ...DEFAULT_POLICY.lint, enabled: true },
};
const emit = (payload: Record<string, unknown>) =>
  void process.stdout.write(`${JSON.stringify(payload)}\n`);

function readCommands(): () => Promise<string> {
  const queue: string[] = [];
  const waiting: ((line: string) => void)[] = [];
  createInterface({ input: process.stdin }).on("line", (line) => {
    const next = waiting.shift();
    if (next !== undefined) next(line.trim());
    else queue.push(line.trim());
  });
  return () => {
    const buffered = queue.shift();
    return buffered !== undefined
      ? Promise.resolve(buffered)
      : new Promise<string>((resolve) => void waiting.push(resolve));
  };
}

function seedReplacementStore(request: HolderRequest): void {
  if (request.kind === "code") {
    const store = openCodeStore(request.commonDir, CODE_ON);
    if (isCodeStoreOpenFailure(store))
      throw new Error(`holder openCodeStore: ${JSON.stringify(store)}`);
    try {
      const fn = {
        qualifiedName: "holderFn",
        occurrence: 0,
        range: { startLine: 1, startColumn: 1, endLine: 1, endColumn: 80 },
        bodyHash: "holder-body",
        complexity: 25,
        decisions: { if: 24 },
      };
      store.counts.put(
        {
          blob: request.holderBlob,
          language: "typescript",
          counterVersion: 1,
          functions: [fn],
          errors: [],
        },
        1_000,
      );
      store.states.upsertMany([
        {
          worktreeId: request.holderWorktreeId,
          check: { kind: "code", path: "src/holder.ts", qualifiedName: "holderFn", occurrence: 0 },
          measure: "complexity",
          outcome: "fail",
          value: 25,
          threshold: 20,
          countedAt: 1,
          blob: request.holderBlob,
          changedAt: 1,
        },
      ]);
    } finally {
      store.close();
    }
    return;
  }
  const store = openLintStore(request.commonDir, LINT_ON);
  if (isLintStoreOpenFailure(store))
    throw new Error(`holder openLintStore: ${JSON.stringify(store)}`);
  try {
    const check = { kind: "lint" as const, path: "src/holder.js", tool: "eslint" as const };
    const key = request.holderKey ?? "holder-lint-key";
    store.results.put(
      {
        check,
        key,
        outcome: "fail",
        findings: [
          {
            rule: "no-console",
            message: "no-console found",
            severity: "error",
            line: 1,
            column: 1,
            lineHash: lineHash("bad no-console"),
          },
        ],
        fingerprint: "holder-fp",
        toolVersion: "9.30.0",
        lintedAt: 1_000,
      },
      1_000,
    );
    store.states.upsertMany([
      {
        worktreeId: request.holderWorktreeId,
        check,
        outcome: "fail",
        judged: {
          key,
          outcome: "fail",
          fingerprint: "holder-fp",
          blob: request.holderBlob,
          revision: 1,
        },
        stale: false,
        reason: null,
        changedAt: 1,
      },
    ]);
  } finally {
    store.close();
  }
}

async function runHolder(request: HolderRequest): Promise<void> {
  const nextCommand = readCommands();
  const paths = storePaths(request.commonDir);
  mkdirSync(paths.locksDir, { recursive: true });
  const lock = new DatabaseSync(join(paths.locksDir, RECOVERY_LOCK));
  try {
    lock.exec("BEGIN EXCLUSIVE");
    emit({ event: "locked" });
    if ((await nextCommand()) !== "replace") throw new Error("expected replace command");

    const target =
      request.kind === "code" ? codeStorePath(request.commonDir) : lintStorePath(request.commonDir);
    const before = statSync(target, { throwIfNoEntry: false });
    let beforeBytes: string | null = null;
    if (before !== undefined) {
      try {
        beforeBytes = readFileSync(target, "utf8");
      } catch {
        beforeBytes = null;
      }
    }
    const corruptIntact =
      before !== undefined &&
      before.dev === request.corruptFile.dev &&
      before.ino === request.corruptFile.ino &&
      beforeBytes === request.corruptSentinel;
    for (const suffix of ["", "-wal", "-shm"]) rmSync(`${target}${suffix}`, { force: true });
    seedReplacementStore(request);
    const after = statSync(target);
    const replacementFile: FileIdentity = { dev: after.dev, ino: after.ino };
    emit({ event: "replaced", corruptIntact, replacementFile });

    if ((await nextCommand()) !== "release") throw new Error("expected release command");
    const beforeRelease = statSync(target, { throwIfNoEntry: false });
    const replacementIntact =
      beforeRelease !== undefined &&
      beforeRelease.dev === replacementFile.dev &&
      beforeRelease.ino === replacementFile.ino;
    rollback(lock);
    lock.close();
    emit({ event: "released", replacementIntact });
  } catch (error) {
    rollback(lock);
    lock.close();
    throw error;
  }
}

function singleFileSource(request: PassRecoveryRequest): PassSource {
  const entry = {
    path: request.filePath,
    hash: request.fileBlob,
    size: Buffer.byteLength(request.fileText),
  };
  return {
    latestRevision: () => 1,
    changedPaths: (after, upTo) => (after < 1 && upTo >= 1 ? [request.filePath] : []),
    lastChanges: (after, upTo) =>
      after < 1 && upTo >= 1 ? new Map([[request.filePath, 1]]) : new Map(),
    movedHead: () => null,
    file: (path) => (path === request.filePath ? entry : null),
    files: () => [entry],
    ignored: () => [],
  };
}

function singleFileCounter(): Counter {
  return {
    version: 1,
    count(text) {
      const functions: FunctionCount[] = text
        .split("\n")
        .filter((line) => /^\s*\S+ \d+ \S+\s*$/.test(line))
        .map((line, i) => {
          const [name = "", cc = "1", body = ""] = line.trim().split(/\s+/);
          return {
            qualifiedName: name,
            occurrence: 0,
            range: { startLine: i + 1, startColumn: 1, endLine: i + 1, endColumn: 80 },
            bodyHash: body,
            complexity: Number(cc),
            decisions: Number(cc) > 1 ? { if: Number(cc) - 1 } : {},
          };
        });
      return Promise.resolve({ functions, errors: [] });
    },
  };
}

function singleFileLintProvider(): LintProvider {
  const declaration = {
    tool: "eslint" as const,
    toolVersion: "9.30.0",
    providerVersion: 1,
    configFiles: ["eslint.config.js"],
  };
  const env = {
    closure: ["eslint.config.js"],
    packages: [] as string[],
    program: [] as string[],
    env: { ESLINT_USE_FLAT_CONFIG: "true" },
  };
  return {
    open: () => Promise.resolve(declaration),
    refresh: () => Promise.resolve({ declaration, ...env }),
    inputs: (paths) =>
      Promise.resolve(
        new Map(
          paths
            .filter((p) => p.endsWith(".js") && p !== "eslint.config.js")
            .map((p) => [p, { config: '{"rules":{"off":[]}}', wholeProgram: false }]),
        ),
      ),
    lint: (files: readonly LintFile[]) =>
      Promise.resolve({
        results: new Map(
          files.map((file) => {
            const findings: LintFinding[] = file.text.split("\n").flatMap((line, i) => {
              const rule = /^bad (\S+)/.exec(line)?.[1];
              return rule === undefined
                ? []
                : [
                    {
                      rule,
                      message: `${rule} found`,
                      severity: "error" as const,
                      line: i + 1,
                      column: 1,
                      lineHash: lineHash(line),
                    },
                  ];
            });
            return [file.path, { findings }];
          }),
        ),
        ...env,
      }),
    close: () => Promise.resolve(),
  };
}

async function runPassChild(request: PassRecoveryRequest): Promise<void> {
  const logs: string[] = [];
  const errors: string[] = [];
  const reports: string[] = [];
  const log = (text: string) => {
    logs.push(text);
    if (text.includes("was corrupt")) emit({ event: "corrupt-logged", text });
  };
  const pass =
    request.kind === "code"
      ? createCodePass({
          worktreeId: request.worktreeId,
          root: request.root,
          commonDir: request.commonDir,
          format: "sha1",
          source: singleFileSource(request),
          policy: () => CODE_ON,
          counter: () => Promise.resolve(singleFileCounter()),
          now: () => 2_000,
          log,
          onError: (error) => void errors.push(error.message),
          onPass: (report) => void reports.push(`${report.mode} ${report.counted}`),
        })
      : createLintPass({
          worktreeId: request.worktreeId,
          root: request.root,
          commonDir: request.commonDir,
          format: "sha1",
          source: singleFileSource(request),
          policy: () => LINT_ON,
          provider: () => singleFileLintProvider(),
          installed: () => Promise.resolve("install-1"),
          now: () => 2_000,
          log,
          onError: (error) => void errors.push(error.message),
          onPass: (report) => void reports.push(`${report.mode} ${report.linted}`),
        });
  pass.nudge();
  emit({ event: "open-returned" });
  await pass.idle();
  await pass.close();
  emit({ event: "done", logs, errors, reports });
}

const activeMode = process.env[MODE_ENV];
if (activeMode === "holder" || activeMode === "pass") {
  const payload = JSON.parse(process.env[PAYLOAD_ENV] ?? "{}") as unknown;
  const run =
    activeMode === "holder"
      ? runHolder(payload as HolderRequest)
      : runPassChild(payload as PassRecoveryRequest);
  run.then(
    () => process.exit(0),
    (error: unknown) => {
      process.stderr.write(`${error instanceof Error ? (error.stack ?? error.message) : error}\n`);
      process.exit(1);
    },
  );
}
