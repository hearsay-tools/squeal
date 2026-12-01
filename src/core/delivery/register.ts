import { registerLint } from "../lint/surface/deliver.js";
import { withRecorded } from "../retry/recorded.js";
import { ignoredConfigAt } from "../status/ignored-config.js";
import { seedView, statesToSeed } from "../store/view-seed.js";
import { type EpochMs, PAYLOAD_SCHEMA_VERSION } from "../types/common.js";
import type { Consumer, RegisterOptions, Registration } from "../types/delivery.js";
import type { Store } from "../types/store.js";
import { withClosureChanges, withDependencies } from "./attribution.js";
import { registerCode } from "./code-deliver.js";
import type { DeliveryOptions } from "./delivery.js";
import { readLiveHeader, withTold } from "./liveness.js";
import { takeUp } from "./registered.js";
import { closing, headed, opened, seeded, stated } from "./session-rows/at-registration.js";
import { registerRows } from "./session-rows/register-walk.js";
import { registrationSeed } from "./view-mark.js";

/*
 * `HarnessDelivery.register` (spec 001 D6, D9): the registration's one transaction, which
 * `createDelivery` (`delivery.ts`) runs as its `register` (row 005-120 moved it here;
 * row 005-136 walks `SESSION_ROWS` phase by phase).
 */

export function registerNow(
  store: Store,
  options: DeliveryOptions,
  now: () => EpochMs,
  consumer: Consumer,
  { inTurn = false, atStart = false, startingSince, owesText }: RegisterOptions,
): Registration {
  // The four options are read here, once, as before the walk (review 0.1.715): the rows' steps
  // read this copy, never the caller's object at a later moment.
  const registerOptions: RegisterOptions = {
    inTurn,
    atStart,
    ...(startingSince === undefined ? {} : { startingSince }),
    ...(owesText === undefined ? {} : { owesText }),
  };
  return store.transaction(() => {
    const at = now();
    // Review wave 10b, B1: a consumer still registered keeps the revision its changes start at.
    const still = store.consumers.get(consumer) !== null;
    // Read before the registration replaces it (review 0.1.538 B1).
    const toldView = still ? store.views.list(consumer) : null;
    store.consumers.register(consumer, at);
    const o = opened(store, consumer, { at, still, options: registerOptions });
    registerRows(o);
    // Row 005-103: the view is seeded from this read, so it holds what the text is made from.
    const { states, seed } = statesToSeed(store, consumer.worktreeId);
    const s = stated(o, states, toldView);
    registerRows(s);
    // Row 005-106: the states that are not `pass`, and the birth mark the rest read through.
    const { rows, mark } = registrationSeed(store, seed);
    seedView(store, consumer, rows, at);
    const d = seeded(s, mark);
    registerRows(d);
    // Task 001-156: a daemon this hook spawned and that has not heartbeat yet is starting.
    const told = startingSince === undefined ? null : { startingSince };
    const read = readLiveHeader(store, consumer.worktreeId, at, {
      commonDir: options.commonDir,
      states,
    });
    const live = told === null ? read : withTold(read, told, at);
    const knownFailures = withRecorded(store, consumer.worktreeId, states, live.revision);
    const header = withDependencies(
      store,
      consumer.worktreeId,
      live,
      knownFailures.map((f) => f.check),
    );
    const h = headed(d, header, told);
    registerRows(h);
    if (!still) registerRows(takeUp(h, options));
    registerRows(closing(h, options));
    const code = registerCode(options.code, consumer, at);
    const lint = registerLint(options.lint, consumer, at);
    return {
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      consumer,
      header,
      // 011-18: a resumed session's failures name the closure paths changed since it started.
      knownFailures: withClosureChanges(store, consumer, knownFailures, header.revision),
      ...(code === undefined ? {} : { code }),
      ...(lint === undefined ? {} : { lint }),
      // Row 011-275 (gh-120): the session's first notice names the keys a runtime here leaves out.
      ...ignoredConfigAt(store.worktrees.get(consumer.worktreeId), header.daemon),
    };
  });
}
