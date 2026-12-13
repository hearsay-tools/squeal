// Types for evals/lib/discovery.mjs, imported directly rather than through index.mjs (D11, 006-104).
import type { SpawnSyncReturns } from "node:child_process";

export interface SetupFacts {
  problems: string[];
  checks: { name: string; at: string; kind: string }[];
  lintEnabled: boolean;
  lintersInstalled: string[];
}
export interface Discovery {
  name: string;
  prompt: string;
  prompts: string[];
  checks: Record<string, unknown>[];
  files?: Record<string, string>;
  setup: SetupFacts;
  answer: {
    group: string;
    cause: { key: string; value: unknown };
    remedy: { rule: string; touches: string[]; jestConfig?: string };
  };
}
export interface WorktreeState {
  head: string | null;
  reflog: number | null;
  status: string[] | null;
  base?: string;
  diff?: string[] | null;
  errors: string[];
}
type Sh = (cmd: string, args: string[], opts?: object) => SpawnSyncReturns<string>;

export const DISCOVERY: string;
export function discoveryConfig(): {
  description: string;
  tasks: Record<string, Omit<Discovery, "name" | "prompts">>;
};
export function discoveryOf(
  name: string,
  config?: ReturnType<typeof discoveryConfig>,
): Discovery | null;
export function stagedConfig(d: Discovery): Record<string, unknown>;
export function stageDiscovery(
  d: Discovery,
  io: { work: string; git: (args: string[]) => unknown; log: (s: string) => void },
): void;
export function setupFacts(text: string): SetupFacts;
export function assertDiscoverySetup(d: Discovery, text: string): SetupFacts;
export function worktreeState(sh: Sh, base?: string | null): WorktreeState;
export function confirmSetup(
  d: Discovery,
  io: {
    squeal: (args: string[]) => SpawnSyncReturns<string>;
    sh: Sh;
    out: string;
    log: (s: string) => void;
  },
): WorktreeState;
