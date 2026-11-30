import { parentPort } from "node:worker_threads";
import type { DaemonPhase } from "../types/daemon.js";
import { CommitDesk } from "./commit-desk.js";
import type { DeskIdentity, FromDesk, ToDesk } from "./desk-messages.js";
import { createHandlers } from "./handlers.js";
import { rpcClient } from "./requests-rpc.js";
import { MainSteps } from "./run-group.js";
import { createDaemonServer, type DaemonServer } from "./server.js";

/*
 * Worker thread entry of the daemon's socket (see `desk.ts`). Answers every
 * request from its own memory, so the main thread's module loading, Vite
 * transforms and store writes never delay an answer past the hooks' 100 ms
 * budget (spec 001 D9). Work for the scheduler crosses through `rpcClient`.
 */

const port = parentPort;
if (port === null) throw new Error("squeal front desk: not a worker thread");
const post = (message: FromDesk) => port.postMessage(message);
let phase: DaemonPhase = "starting";

/** Row 011-302: the main thread's steps that may block it. */
const steps = new MainSteps();

/** Row 011-454: one generic RPC client (and one pending map) for all port calls. */
const rpc = rpcClient((call) => post(call));

let server: DaemonServer | null = null;

/** Row 023-40c: a commit daemon's asks; `null` for any other daemon. */
let commitDesk: CommitDesk | null = null;

/** Started before the main thread holds the lock; binds only when told to. */
function bind(identity: DeskIdentity): void {
  const { commitAsk, requestWrite, requestImport, requestKeep, ...common } = rpc.port;
  commitDesk = identity.commit === true ? new CommitDesk(commitAsk, commitAsk) : null;
  const handle = createHandlers({
    ...common,
    worktreeId: identity.worktreeId,
    root: identity.root,
    squealVersion: identity.squealVersion,
    startedAt: identity.startedAt,
    token: identity.token,
    phase: () => phase,
    mainStep: () => steps.current(),
    // Row 023-40c: a commit daemon's asks, answered here from the main thread's last snapshot.
    ...(commitDesk === null ? {} : { commitDesk }),
    ...(identity.storeSchema === undefined
      ? {}
      : { storeSchema: identity.storeSchema, requestWrite, requestImport, requestKeep }),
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
    case "main-step":
      steps.set(message.operation, message.since);
      return;
    case "reply":
    case "progress":
      rpc.settle(message);
      return;
    case "close":
      phase = "stopping";
      void (server?.close() ?? Promise.resolve())
        .catch((error: unknown) => console.error(`squeal front desk: ${String(error)}`))
        .then(() => post({ type: "closed" }));
      return;
  }
}
