import type {
  CommitDaemonClient,
  CommitDaemonInput,
} from "../../../src/core/commit-side/client.js";
import type {
  CommitAskState,
  CommitReadResponse,
  CommitSetup,
} from "../../../src/core/types/commit-ask.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";

/*
 * Row 023-102 (card 3 cleanup, C3): shared stepped clock and fake client for
 * the commit-daemon polling loop pin files (`commit-loops-ask.test.ts` and
 * `commit-loops-start.test.ts`).
 */

export const TREE = "/tmp/commit-tree" as AbsolutePath;
export const ROOT = "/tmp/user-repo" as AbsolutePath;
export const READY: CommitSetup = { phase: "ready" };
export const INSTALL: CommitSetup = { phase: "install" };
export const STARTING: CommitSetup = { phase: "starting" };
export const COMMIT_IN: CommitDaemonInput = {
  root: ROOT,
  commit: "abc",
  environment: {},
  note: () => {},
};

export type ReadAnswer = CommitReadResponse | string | Error;
export type WakeAnswer = number | string | Error;
export type PauseHook = (n: number) => Promise<void> | void;
export type Clock = ReturnType<typeof clock>;

export function clock(start = 10_000) {
  let at = start;
  const pauses: number[] = [];
  let hook: PauseHook = () => {};
  const ports = {
    now: () => at,
    pause: async (ms: number) => {
      await Promise.resolve();
      pauses.push(ms);
      at += ms;
      await hook(pauses.length);
    },
  };
  const step = (ms: number) => {
    at += ms;
  };
  const onPause = (fn: PauseHook) => {
    hook = fn;
  };
  return { start, ports, pauses, at: () => at, step, onPause };
}

export const snap = (f: Partial<CommitReadResponse> = {}): CommitReadResponse => ({
  schemaVersion: 1,
  ok: true,
  type: "commit-read",
  setup: READY,
  asks: [],
  ...f,
});

export const ask = (
  owner: string,
  phase: CommitAskState["phase"],
  text?: string,
): CommitAskState => ({
  owner,
  phase,
  files: [],
  readers: {},
  problems: [],
  ...(text ? { text } : {}),
});

export const stop = (tree: AbsolutePath | null, setup: unknown) => ({ ready: false, tree, setup });

export function client(s: {
  commit?: (i: CommitDaemonInput) => Promise<AbsolutePath | { readonly problem: string }>;
  wake?: () => Promise<WakeAnswer>;
  reads?: ReadAnswer[];
  onRead?: () => void;
  noWake?: boolean;
}) {
  const reads: Array<readonly [AbsolutePath, readonly string[] | undefined, number]> = [];
  const wakes: Array<readonly [AbsolutePath, number]> = [];
  const q = [...(s.reads ?? [])];
  const daemons: CommitDaemonClient = {
    commit: s.commit ?? (async () => TREE),
    commitAsk: async () => null,
    commitRead: async (tree, owners, bound) => {
      await Promise.resolve();
      reads.push([tree, owners, bound]);
      s.onRead?.();
      const next = q.length > 1 ? q.shift() : q[0];
      if (next instanceof Error) throw next;
      return next ?? snap();
    },
    ...(s.noWake
      ? {}
      : {
          commitWake: async (tree, bound) => {
            wakes.push([tree, bound]);
            const next = await (s.wake ? s.wake() : Promise.resolve(1));
            if (next instanceof Error) throw next;
            return next;
          },
        }),
    find: () => null,
    wait: async () => null,
  };
  return { daemons, reads, wakes };
}
