import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { Worker } from "node:worker_threads";
import type { CommitSnapshot } from "../types/commit-ask.js";
import type { DaemonPhase } from "../types/daemon.js";
import { CommitDesk } from "./commit-desk.js";
import type { DeskIdentity, FromDesk, ToDesk } from "./desk-messages.js";
import { createHandlers } from "./handlers.js";
import {
  type DaemonRequests,
  type DeskLifecycle,
  type MethodRule,
  PORT_METHODS,
  type PortMethod,
} from "./requests-port.js";
import { rpcServer } from "./requests-rpc.js";
import { MainSteps } from "./run-group.js";
import { createDaemonServer } from "./server.js";

/** The daemon's socket, answering for the main thread. */
export interface FrontDesk {
  setPhase(phase: DaemonPhase): void;
  /** Row 023-40c: a commit daemon's setup and asks, for its reads. */
  setCommit(snapshot: CommitSnapshot): void;
  /**
   * Row 011-302: a step that may block the main thread starts (`running`)
   * or ends, so a pending `run-group` request's answer names it. Told
   * before the step's synchronous work, it reaches the socket's worker
   * while that work blocks the main thread.
   */
  step(operation: string, running: boolean): void;
  /** Closes the socket, which unlinks it while it is still the one bound, and stops the worker. */
  close(): Promise<void>;
}

/** What the front desk hands to the main thread. */
export type DeskEvents = DaemonRequests & DeskLifecycle;

/** A front desk worker booting while the daemon takes its lock. */
export interface PreparedDesk {
  /** Binds the socket. The caller must hold the worktree lock: a stale socket file is removed first. */
  open(identity: DeskIdentity, events: DeskEvents): Promise<FrontDesk>;
  /** This process lost the lock or failed before binding. */
  discard(): void;
}

/**
 * Starts the worker thread that will serve the daemon socket, so answers do
 * not wait for the main thread. Loading Vitest blocks the main thread for
 * about 150 ms right after the socket is bound, and Vite transforms and store
 * writes block it later; a ping must still answer within the hooks' 100 ms
 * (spec 001 D9) and a replacement daemon must serve soon after its spawn
 * (D10). The worker boots (about 50 ms) while the main thread asks git,
 * opens the store and takes the lock.
 *
 * Run from TypeScript sources, where no compiled worker script exists, the
 * socket is served on the main thread instead; a test may name the worker
 * script and the Node options that load it (`worker`).
 */
export function prepareFrontDesk(
  worker: { readonly script: string; readonly execArgv?: readonly string[] } | null = null,
): PreparedDesk {
  const script = worker?.script ?? frontDeskScript(new URL(import.meta.url));
  if (script === null) {
    return { open: (identity, events) => inThread(identity, guarded(events)), discard: () => {} };
  }
  const execArgv = worker?.execArgv;
  return started(new Worker(script, execArgv === undefined ? {} : { execArgv: [...execArgv] }));
}

function started(worker: Worker): PreparedDesk {
  // A worker that dies before `open` fails it; a discarded worker's errors do not matter.
  const early: Error[] = [];
  const onError = (error: Error) => early.push(error);
  const onExit = (code: number) => early.push(new Error(`socket worker exited with code ${code}`));
  worker.on("error", onError);
  worker.on("exit", onExit);
  return {
    open: (identity, events) => {
      worker.off("error", onError);
      worker.off("exit", onExit);
      if (early[0] !== undefined) return Promise.reject(early[0]);
      return inWorker(worker, identity, guarded(events));
    },
    discard: () => void worker.terminate(),
  };
}

/**
 * The socket worker beside `module`: `front-desk.js` in the `tsc` build,
 * `front-desk.mjs` beside the plugin's CLI bundle (review wave 3, B1).
 * `null` from the TypeScript sources.
 */
export function frontDeskScript(module: URL): string | null {
  for (const name of ["./front-desk.js", "./front-desk.mjs"]) {
    const script = fileURLToPath(new URL(name, module));
    if (existsSync(script)) return script;
  }
  return null;
}

/**
 * The events with every callback caught (review wave-13ak, B1): a throw in
 * the worker's message listener on the main thread is uncaught and ends the
 * daemon. A request's synchronous throw becomes its rejection, and so its
 * error answer.
 */
export function guarded(events: DeskEvents): DeskEvents {
  const report =
    events.onError ??
    ((error: Error) => process.stderr.write(`squeal front desk: ${error.message}\n`));
  const caught = (error: unknown) => {
    try {
      report(error instanceof Error ? error : new Error(String(error)));
    } catch {
      // Reporting is best effort; the desk serves on.
    }
  };
  const safe =
    <A extends unknown[]>(call: (...args: A) => void) =>
    (...args: A): void => {
      try {
        call(...args);
      } catch (error) {
        caught(error);
      }
    };
  const asked =
    <A extends unknown[], T>(call: (...args: A) => Promise<T>) =>
    (...args: A): Promise<T> => {
      try {
        return call(...args);
      } catch (error) {
        return Promise.reject(error);
      }
    };
  const out: Record<string, unknown> = {
    ...(events.onWriteWait === undefined ? {} : { onWriteWait: safe(events.onWriteWait) }),
    onFailure: safe(events.onFailure),
    onError: caught,
  };
  for (const [method, rule] of Object.entries(PORT_METHODS) as [PortMethod, MethodRule][]) {
    const fn = events[method];
    if (fn === undefined) continue;
    out[method] =
      rule.kind === "tell"
        ? safe(fn as (...args: unknown[]) => void)
        : asked(fn as (...args: unknown[]) => Promise<unknown>);
  }
  return out as unknown as DeskEvents;
}

async function inWorker(
  worker: Worker,
  identity: DeskIdentity,
  events: DeskEvents,
): Promise<FrontDesk> {
  const post = (message: ToDesk) => worker.postMessage(message);
  const handleCall = rpcServer(events, events, post);
  let listening = false;
  let closing = false;
  let closed: (() => void) | null = null;
  const listen = new Promise<void>((resolve, reject) => {
    worker.on("message", (message: FromDesk) => {
      switch (message.type) {
        case "listening":
          listening = true;
          resolve();
          return;
        case "failed":
          reject(new Error(message.error));
          return;
        case "call":
          handleCall(message);
          return;
        case "closed":
          closed?.();
          return;
      }
    });
    const died = (error: Error) => {
      if (!listening) reject(error);
      else if (!closing) events.onFailure(error);
      closed?.();
    };
    worker.on("error", died);
    worker.on("exit", (code) => died(new Error(`socket worker exited with code ${code}`)));
    post({ type: "bind", identity });
  });
  try {
    await listen;
  } catch (error) {
    closing = true;
    await worker.terminate();
    throw error;
  }
  return {
    setPhase: (phase) => post({ type: "phase", phase }),
    setCommit: (snapshot) => post({ type: "commit-state", snapshot }),
    step: (operation, running) =>
      post({ type: "main-step", operation, since: running ? Date.now() : null }),
    async close() {
      if (closing) return;
      closing = true;
      await new Promise<void>((resolve) => {
        closed = resolve;
        post({ type: "close" });
      });
      await worker.terminate();
    },
  };
}

async function inThread(identity: DeskIdentity, events: DeskEvents): Promise<FrontDesk> {
  let phase: DaemonPhase = "starting";
  const steps = new MainSteps();
  const {
    commitAsk,
    requestWrite,
    requestImport,
    requestKeep,
    onWriteWait: _onWriteWait,
    onFailure: _onFailure,
    onError: _onError,
    ...common
  } = events;
  const commitDesk =
    identity.commit === true && commitAsk !== undefined
      ? new CommitDesk(commitAsk, commitAsk)
      : null;
  const store =
    identity.storeSchema === undefined
      ? {}
      : {
          ...(requestWrite === undefined
            ? {}
            : { requestWrite, storeSchema: identity.storeSchema }),
          ...(requestImport === undefined
            ? {}
            : { requestImport, storeSchema: identity.storeSchema }),
          ...(requestKeep === undefined ? {} : { requestKeep, storeSchema: identity.storeSchema }),
        };
  const server = await createDaemonServer(
    identity.socketPath,
    createHandlers({
      ...common,
      worktreeId: identity.worktreeId,
      root: identity.root,
      squealVersion: identity.squealVersion,
      startedAt: identity.startedAt,
      token: identity.token,
      phase: () => phase,
      mainStep: () => steps.current(),
      ...(commitDesk === null ? {} : { commitDesk }),
      ...store,
    }),
  );
  return {
    setPhase: (next) => {
      phase = next;
    },
    setCommit: (snapshot) => commitDesk?.set(snapshot),
    step: (operation, running) => steps.set(operation, running ? Date.now() : null),
    close: () => server.close(),
  };
}
