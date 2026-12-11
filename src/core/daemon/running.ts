import { type DaemonRequests, PORT_METHODS, type PortMethod } from "./requests-port.js";

/*
 * Row 011-455 (card 6, `specifications/011-core/research/request-bridge.md`):
 * one stopping guard for the daemon's request methods, and the typed
 * declaration table that requires every `ask` and `send` on `DaemonRequests`
 * to state either a `stopped` rule or an explicit `ungated` reason.
 */

/** Error text answered when a gated request arrives with no running scheduler. */
export const NOT_RUNNING = "the daemon is not running a scheduler";

/** What a gated request does when no scheduler is running (before start or while stopping). */
export type WhenStopped<R> =
  | { readonly refuse: true }
  | ([undefined] extends [R] ? { readonly skip: true } : never)
  | { readonly answer: () => R | Promise<R> };

/** Gate that knows whether startup has settled and whether a scheduler loop is live. */
export interface RunningGate<L> {
  /** Settles once the daemon serves: the feed watches (row 025-52), or the start failed. */
  starting(): Promise<void>;
  /**
   * Row 025-52 (spec 025 D16): settles once the feed's start pass went through the
   * scheduler, failed for good, or the loop closed. Absent: at `starting`.
   */
  startPass?(): Promise<void>;
  loop(): L | null;
}

/** Rule passed to `running()`: what to answer when stopped, and whether to await startup. */
export interface RunningRule<R> {
  readonly stopped: WhenStopped<R>;
  /** Default awaits `gate.starting()`; pass `false` to check `gate.loop()` immediately. */
  readonly awaitStart?: false;
  /**
   * Row 025-52: also awaits `gate.startPass()`, for a request that plans on the
   * revision, so an edit made while the daemon started is in it first, as when
   * the daemon served only after the start pass.
   */
  readonly afterStartPass?: true;
}

/**
 * Wraps an async request handler with the daemon's stopping guard:
 * awaits `gate.starting()` unless `rule.awaitStart === false`, then reads `gate.loop()`.
 * When no loop is running, applies `rule.stopped` (`refuse`, `skip`, or `answer`).
 */
export function running<L, A extends unknown[], R>(
  gate: RunningGate<L>,
  rule: RunningRule<NoInfer<R>>,
  call: (loop: L, ...args: A) => Promise<R>,
): (...args: A) => Promise<R> {
  return async (...args: A): Promise<R> => {
    if (rule.awaitStart !== false) {
      await gate.starting();
      if (rule.afterStartPass === true) await gate.startPass?.();
    }
    const loop = gate.loop();
    if (loop === null) {
      const stopped = rule.stopped as
        | { readonly refuse: true }
        | { readonly skip: true }
        | { readonly answer: () => R | Promise<R> };
      if ("refuse" in stopped) throw new Error(NOT_RUNNING);
      if ("skip" in stopped) return undefined as R;
      return stopped.answer();
    }
    return call(loop, ...args);
  };
}

/** Every `PORT_METHODS` member whose kind is `"ask"` or `"send"`. */
export type AsyncPortMethod = {
  [M in PortMethod]: (typeof PORT_METHODS)[M]["kind"] extends "ask" | "send" ? M : never;
}[PortMethod];

/** Every `PORT_METHODS` member whose kind is `"tell"`. */
export type TellPortMethod = Exclude<PortMethod, AsyncPortMethod>;

type AsyncReturn<M extends AsyncPortMethod> = Awaited<ReturnType<NonNullable<DaemonRequests[M]>>>;

type MethodArgs<M extends PortMethod> = Parameters<NonNullable<DaemonRequests[M]>>;

/** Stopping declaration for an `ask` or `send`: either gated by `running()` or explicitly `ungated`. */
export type AsyncRequestSpec<L, M extends AsyncPortMethod> =
  | {
      readonly stopped: WhenStopped<AsyncReturn<M>>;
      readonly ungated?: never;
      readonly awaitStart?: false;
      readonly afterStartPass?: true;
      readonly watch?: true;
      readonly before?: (...args: MethodArgs<M>) => void;
      readonly call: (loop: L, ...args: MethodArgs<M>) => Promise<AsyncReturn<M>>;
    }
  | {
      readonly ungated: string;
      readonly stopped?: never;
      readonly watch?: true;
      readonly call: NonNullable<DaemonRequests[M]>;
    };

/** Declaration for a `tell`: synchronous, optionally naming `ungated` with a reason. */
export interface TellRequestSpec<M extends TellPortMethod> {
  readonly ungated?: string;
  readonly call: DaemonRequests[M];
}

/**
 * Every `ask` and `send` on `DaemonRequests` must declare either `stopped` or
 * `ungated`; an `ask` or `send` with no rule fails `satisfies DaemonRequestSpecs<L>`.
 */
export type DaemonRequestSpecs<L> = {
  readonly [M in AsyncPortMethod]: AsyncRequestSpec<L, M>;
} & {
  readonly [M in TellPortMethod]: TellRequestSpec<M>;
};

/**
 * Builds `DaemonRequests` from a checked `DaemonRequestSpecs<L>` table:
 * wraps `stopped` entries in `running()` (running `before` ahead of it),
 * wraps `watch: true` entries in `wrap`, and omits optional tells whose `call` is `undefined`.
 */
export function bindRequests<L>(
  gate: RunningGate<L>,
  wrap: <A extends unknown[], T>(call: (...args: A) => T) => (...args: A) => T,
  specs: DaemonRequestSpecs<L>,
): DaemonRequests {
  const bound: Record<string, unknown> = {};
  for (const method of Object.keys(PORT_METHODS) as PortMethod[]) {
    const spec = specs[method];
    if (spec.call === undefined) continue;
    let fn: (...args: unknown[]) => unknown;
    if ("stopped" in spec && spec.stopped !== undefined) {
      const rule: RunningRule<unknown> =
        spec.awaitStart === false
          ? { stopped: spec.stopped, awaitStart: false }
          : {
              stopped: spec.stopped,
              ...(spec.afterStartPass === true ? { afterStartPass: true as const } : {}),
            };
      const gated = running(
        gate,
        rule,
        spec.call as (loop: L, ...args: unknown[]) => Promise<unknown>,
      );
      const before = spec.before as ((...args: unknown[]) => void) | undefined;
      fn =
        before === undefined
          ? gated
          : async (...args: unknown[]) => {
              before(...args);
              return gated(...args);
            };
    } else {
      fn = spec.call as (...args: unknown[]) => unknown;
    }
    bound[method] = "watch" in spec && spec.watch === true ? wrap(fn) : fn;
  }
  return bound as unknown as DaemonRequests;
}
