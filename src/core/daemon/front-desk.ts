import { randomUUID } from "node:crypto";
import { parentPort } from "node:worker_threads";
import type { DaemonPhase, RemoteSleepOutcome, SyncAnswer } from "../types/daemon.js";
import type { ImportOutcome, KeepOutcome } from "../types/daemon-writes.js";
import type { FullSuiteCheckpoint } from "../types/scheduler.js";
import { CommitDesk } from "./commit-desk.js";
import type { DeskIdentity, FromDesk, ToDesk } from "./desk-messages.js";
import { createHandlers } from "./handlers.js";
import { type GroupRequested, type Held, MainSteps } from "./run-group.js";
import type { SlowSuiteRequested } from "./run-slow.js";
import { createDaemonServer, type DaemonServer } from "./server.js";

/*
 * Worker thread entry of the daemon's socket (see `desk.ts`). Answers every
 * request from its own memory, so the main thread's module loading, Vite
 * transforms and store writes never delay an answer past the hooks' 100 ms
 * budget (spec 001 D9). Work for the scheduler is posted to the main thread.
 */

const port = parentPort;
if (port === null) throw new Error("squeal front desk: not a worker thread");
const post = (message: FromDesk) => port.postMessage(message);
let phase: DaemonPhase = "starting";
const waiting = new Map<
  string,
  { resolve: (checkpoint: FullSuiteCheckpoint) => void; reject: (error: Error) => void }
>();

const waitingSlow = new Map<
  string,
  { resolve: (requested: SlowSuiteRequested) => void; reject: (error: Error) => void }
>();

const waitingGroup = new Map<
  string,
  {
    resolve: (requested: GroupRequested | null) => void;
    reject: (error: Error) => void;
    /** Row 011-302: what the main thread says holds the request. */
    held: Held;
  }
>();

/** Row 011-302: the main thread's steps that may block it. */
const steps = new MainSteps();

const waitingSync = new Map<
  string,
  { resolve: (answer: SyncAnswer) => void; reject: (error: Error) => void }
>();

const waitingHold = new Map<
  string,
  { resolve: (holding: boolean) => void; reject: (error: Error) => void }
>();

/** Review 0.1.616 B7: `remote-sleep` requests the main thread has not answered. */
const waitingSleep = new Map<
  string,
  { resolve: (outcome: RemoteSleepOutcome) => void; reject: (error: Error) => void }
>();

const waitingWrite = new Map<string, { resolve: () => void; reject: (error: Error) => void }>();

const waitingImport = new Map<string, (outcome: ImportOutcome) => void>();

const waitingKeep = new Map<string, (outcome: KeepOutcome) => void>();

let server: DaemonServer | null = null;

/** Row 023-40c: a commit daemon's asks; `null` for any other daemon. */
let commitDesk: CommitDesk | null = null;

/** Started before the main thread holds the lock; binds only when told to. */
function bind(identity: DeskIdentity): void {
  commitDesk =
    identity.commit === true
      ? new CommitDesk(
          (request) => post({ type: "commit-ask", request }),
          (request) => post({ type: "commit-ask", request }),
        )
      : null;
  const handle = createHandlers({
    worktreeId: identity.worktreeId,
    root: identity.root,
    squealVersion: identity.squealVersion,
    startedAt: identity.startedAt,
    token: identity.token,
    phase: () => phase,
    requestFullSuite: (request) =>
      new Promise((resolve, reject) => {
        const id = randomUUID();
        waiting.set(id, { resolve, reject });
        post({ type: "run-all", id, request });
      }),
    requestSlowSuite: () =>
      new Promise((resolve, reject) => {
        const id = randomUUID();
        waitingSlow.set(id, { resolve, reject });
        post({ type: "run-slow", id });
      }),
    requestGroup: (group, held, paths, options) =>
      new Promise((resolve, reject) => {
        const id = randomUUID();
        waitingGroup.set(id, { resolve, reject, held });
        const narrow = {
          ...(paths === undefined ? {} : { paths }),
          ...(options === undefined ? {} : { options }),
        };
        post({ type: "run-group", id, group, ...narrow });
      }),
    mainStep: () => steps.current(),
    requestSync: (paths, read) =>
      new Promise((resolve, reject) => {
        const id = randomUUID();
        waitingSync.set(id, { resolve, reject });
        post({
          type: "sync",
          id,
          ...(paths === undefined ? {} : { paths }),
          ...(read === "snapshot" ? { read } : {}),
        });
      }),
    requestHold: () =>
      new Promise((resolve, reject) => {
        const id = randomUUID();
        waitingHold.set(id, { resolve, reject });
        post({ type: "hold", id });
      }),
    requestResume: async () => post({ type: "resume" }),
    requestRemoteSleep: () =>
      new Promise((resolve, reject) => {
        const id = randomUUID();
        waitingSleep.set(id, { resolve, reject });
        post({ type: "remote-sleep", id });
      }),
    onActivity: () => post({ type: "activity" }),
    onNudge: () => post({ type: "nudge" }),
    requestRetries: async () => post({ type: "retry" }),
    requestPromotion: async (testFiles, withinMs, wakeCatchUp, selected) =>
      post({
        type: "promote",
        testFiles,
        withinMs,
        ...(wakeCatchUp ? { wakeCatchUp } : {}),
        ...(selected === undefined ? {} : { selected }),
      }),
    requestFocus: async (testFiles, texts, withinMs) =>
      post({ type: "focus", testFiles, texts, withinMs }),
    onStop: () => post({ type: "stop" }),
    onStepDown: (version) => post({ type: "step-down", version }),
    // Row 023-40c: a commit daemon's asks, answered here from the main thread's last snapshot.
    ...(commitDesk === null ? {} : { commitDesk }),
    ...(identity.storeSchema === undefined
      ? {}
      : {
          storeSchema: identity.storeSchema,
          requestWrite: (batch) =>
            new Promise<void>((resolve, reject) => {
              const id = randomUUID();
              waitingWrite.set(id, { resolve, reject });
              post({ type: "write", id, batch, queuedAt: Date.now() });
            }),
          requestImport: (request) =>
            new Promise<ImportOutcome>((resolve) => {
              const id = randomUUID();
              waitingImport.set(id, resolve);
              post({ type: "import", id, request });
            }),
          requestKeep: (request) =>
            new Promise<KeepOutcome>((resolve) => {
              const id = randomUUID();
              waitingKeep.set(id, resolve);
              post({ type: "keep", id, request });
            }),
        }),
  });
  createDaemonServer(identity.socketPath, handle).then(
    (bound) => {
      server = bound;
      post({ type: "listening" });
    },
    (error: unknown) => post({ type: "failed", error: String(error) }),
  );
}

// A throw here would end the worker, and the daemon with it (review wave-13ak, B1).
port.on("message", (message: ToDesk) => {
  try {
    receive(message);
  } catch (error) {
    console.error(`squeal front desk: ${String(error)}`);
  }
});

function receive(message: ToDesk): void {
  switch (message.type) {
    case "bind":
      bind(message.identity);
      return;
    case "phase":
      phase = message.phase;
      return;
    case "commit-state":
      commitDesk?.set(message.snapshot);
      return;
    case "run-all-result": {
      const entry = waiting.get(message.id);
      waiting.delete(message.id);
      if (message.checkpoint !== null) entry?.resolve(message.checkpoint);
      else entry?.reject(new Error(message.error ?? "run --all failed"));
      return;
    }
    case "run-slow-result": {
      const entry = waitingSlow.get(message.id);
      waitingSlow.delete(message.id);
      if (message.requested !== null) entry?.resolve(message.requested);
      else entry?.reject(new Error(message.error ?? "run --slow failed"));
      return;
    }
    case "run-group-result": {
      const entry = waitingGroup.get(message.id);
      waitingGroup.delete(message.id);
      if (message.error === null) entry?.resolve(message.requested);
      else entry?.reject(new Error(message.error));
      return;
    }
    case "run-group-held":
      waitingGroup.get(message.id)?.held(message.holder);
      return;
    case "main-step":
      steps.set(message.operation, message.since);
      return;
    case "sync-result": {
      const entry = waitingSync.get(message.id);
      waitingSync.delete(message.id);
      if (message.answer !== null) entry?.resolve(message.answer);
      else entry?.reject(new Error(message.error ?? "sync failed"));
      return;
    }
    case "hold-result": {
      const entry = waitingHold.get(message.id);
      waitingHold.delete(message.id);
      if (message.holding !== null) entry?.resolve(message.holding);
      else entry?.reject(new Error(message.error ?? "hold failed"));
      return;
    }
    case "remote-sleep-result": {
      const entry = waitingSleep.get(message.id);
      waitingSleep.delete(message.id);
      if (message.outcome !== null) entry?.resolve(message.outcome);
      else entry?.reject(new Error(message.error ?? "remote sleep failed"));
      return;
    }
    case "write-result": {
      const entry = waitingWrite.get(message.id);
      waitingWrite.delete(message.id);
      if (message.error === null) entry?.resolve();
      else entry?.reject(new Error(message.error));
      return;
    }
    case "import-result": {
      const resolve = waitingImport.get(message.id);
      waitingImport.delete(message.id);
      resolve?.(message.outcome);
      return;
    }
    case "keep-result": {
      const resolve = waitingKeep.get(message.id);
      waitingKeep.delete(message.id);
      resolve?.(message.outcome);
      return;
    }
    case "close":
      phase = "stopping";
      void (server?.close() ?? Promise.resolve())
        .catch((error: unknown) => console.error(`squeal front desk: ${String(error)}`))
        .then(() => post({ type: "closed" }));
      return;
  }
}
