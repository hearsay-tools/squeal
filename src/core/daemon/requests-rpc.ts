import type { EpochMs } from "../types/common.js";
import {
  type DaemonRequests,
  type DeskLifecycle,
  type MethodRule,
  PORT_METHODS,
  type PortMethod,
} from "./requests-port.js";

/*
 * Row 011-454 (card 6, `specifications/011-core/research/request-bridge.md`):
 * generic RPC adapter between the front desk worker thread (`rpcClient`) and
 * the daemon's main thread (`rpcServer`), driven by `PORT_METHODS`.
 */

/** Worker-to-main RPC call message. `id` is `null` for `tell` and `send`. */
export type RpcCall = {
  readonly type: "call";
  readonly method: PortMethod;
  readonly id: number | null;
  readonly args: readonly unknown[];
  /** Argument indices replaced by progress callbacks on the main thread. */
  readonly progress?: readonly number[];
  readonly sentAt: EpochMs;
};

/** Main-to-worker RPC settlement or progress message. */
export type RpcReply =
  | { readonly type: "reply"; readonly id: number; readonly ok: true; readonly value: unknown }
  | { readonly type: "reply"; readonly id: number; readonly ok: false; readonly error: string }
  | {
      readonly type: "progress";
      readonly id: number;
      readonly slot: number;
      readonly event: unknown;
    };

/**
 * Row 011-454: preserves the pre-existing `String(error)` drift on
 * `requestFullSuite` (`desk.ts:334` before card 6) so this refactor keeps
 * identical wire answers. Row 011-457 removes this list.
 */
export const LEGACY_STRING_ERROR: readonly PortMethod[] = ["requestFullSuite"];

interface PendingCall {
  readonly resolve: (value: unknown) => void;
  readonly reject: (error: Error) => void;
  readonly progress: Readonly<Record<number, (event: unknown) => void>> | null;
}

function formatError(method: PortMethod, error: unknown): string {
  if (LEGACY_STRING_ERROR.includes(method)) return String(error);
  return error instanceof Error ? error.message : String(error);
}

function reportError(life: DeskLifecycle, error: unknown): void {
  const err = error instanceof Error ? error : new Error(String(error));
  try {
    if (life.onError !== undefined) life.onError(err);
    else process.stderr.write(`squeal front desk: ${err.message}\n`);
  } catch {
    // Reporting is best effort; the desk serves on.
  }
}

/** Worker side: a port with every method; a function argument becomes a progress slot. */
export function rpcClient(post: (call: RpcCall) => void): {
  readonly port: Required<DaemonRequests>;
  settle(reply: RpcReply): void;
} {
  let nextId = 1;
  const pending = new Map<number, PendingCall>();
  const port: Record<string, unknown> = {};
  for (const [method, rule] of Object.entries(PORT_METHODS) as [PortMethod, MethodRule][]) {
    if (rule.kind === "tell") {
      port[method] = (...args: unknown[]): void => {
        post({ type: "call", method, id: null, args, sentAt: Date.now() as EpochMs });
      };
    } else if (rule.kind === "send") {
      port[method] = (...args: unknown[]): Promise<void> => {
        post({ type: "call", method, id: null, args, sentAt: Date.now() as EpochMs });
        return Promise.resolve();
      };
    } else {
      port[method] = (...rawArgs: unknown[]): Promise<unknown> =>
        new Promise((resolve, reject) => {
          const id = nextId++;
          const args = [...rawArgs];
          let progress: Record<number, (event: unknown) => void> | null = null;
          let slots: number[] | null = null;
          for (let i = 0; i < args.length; i += 1) {
            const arg = args[i];
            if (typeof arg !== "function") continue;
            progress ??= {};
            slots ??= [];
            progress[i] = arg as (event: unknown) => void;
            slots.push(i);
            args[i] = undefined;
          }
          pending.set(id, { resolve, reject, progress });
          post({
            type: "call",
            method,
            id,
            args,
            ...(slots === null ? {} : { progress: slots }),
            sentAt: Date.now() as EpochMs,
          });
        });
    }
  }
  return {
    port: port as unknown as Required<DaemonRequests>,
    settle(reply: RpcReply): void {
      if (reply.type === "progress") {
        pending.get(reply.id)?.progress?.[reply.slot]?.(reply.event);
        return;
      }
      const entry = pending.get(reply.id);
      pending.delete(reply.id);
      if (entry === undefined) return;
      if (reply.ok) entry.resolve(reply.value);
      else entry.reject(new Error(reply.error));
    },
  };
}

/** Main side: runs the call on the port and posts one reply shape. */
export function rpcServer(
  port: DaemonRequests,
  life: DeskLifecycle,
  post: (reply: RpcReply) => void,
): (call: RpcCall) => void {
  return (call: RpcCall): void => {
    const rule = PORT_METHODS[call.method];
    if (call.method === "requestWrite" && life.onWriteWait !== undefined) {
      try {
        life.onWriteWait(Math.max(0, Date.now() - call.sentAt));
      } catch (error) {
        reportError(life, error);
      }
    }
    const fn = port[call.method] as ((...args: unknown[]) => unknown) | undefined;
    if (rule.kind === "tell") {
      if (fn === undefined) return;
      try {
        fn(...call.args);
      } catch (error) {
        reportError(life, error);
      }
      return;
    }
    if (rule.kind === "send") {
      if (fn === undefined) return;
      try {
        void Promise.resolve(fn(...call.args)).catch(() => {});
      } catch {
        // `send` requests ignore synchronous throws and rejections.
      }
      return;
    }
    const { id } = call;
    if (id === null) {
      if (fn === undefined) return;
      try {
        void Promise.resolve(fn(...call.args)).catch(() => {});
      } catch {
        // No id to reply to.
      }
      return;
    }
    if (fn === undefined) {
      const missing =
        "missing" in rule && rule.missing !== undefined
          ? rule.missing
          : `method ${call.method} is not supported`;
      post({ type: "reply", id, ok: false, error: missing });
      return;
    }
    let settled = false;
    let args: readonly unknown[] = call.args;
    if (call.progress !== undefined && call.progress.length > 0) {
      const copy = [...call.args];
      for (const slot of call.progress) {
        copy[slot] = (event: unknown) => {
          if (!settled) post({ type: "progress", id, slot, event });
        };
      }
      args = copy;
    }
    let result: unknown;
    try {
      result = fn(...args);
    } catch (error) {
      settled = true;
      post({ type: "reply", id, ok: false, error: formatError(call.method, error) });
      return;
    }
    Promise.resolve(result).then(
      (value) => {
        settled = true;
        post({ type: "reply", id, ok: true, value });
      },
      (error: unknown) => {
        settled = true;
        post({ type: "reply", id, ok: false, error: formatError(call.method, error) });
      },
    );
  };
}
