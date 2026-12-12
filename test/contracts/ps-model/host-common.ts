import { relative } from "node:path";
import type { Store } from "../../../src/core/types/store.js";
import { PROCESSES, writeProcess } from "../../ps/fixture.js";
import { type FixtureRepo, STARTED_AT } from "../../ps/fixture-stores.js";

/*
 * Row 032-20: what the host cases (`host-busy.ts`, `host-cases.ts`) share. Pids 1049 (systemd), 1200 (sshd, unreadable
 * environ) and 2 (a kernel thread) are `test/ps/fixture.ts`'s; the rest are
 * built here. `STARTED_AT` is 5 s after a fixture daemon's process start.
 */

export const ALPHA_TOKEN = "81287f79-65c7-4cd3-b2cb-547bba728456";
export const BETA_TOKEN = "6500d1d2-7ae8-4039-a08e-1b231205f5c8";
export const NOW = STARTED_AT + 120_000;
export const BASE_PROCESSES = PROCESSES.filter((p) => [1049, 1200, 2].includes(p.pid));

export const rel = (base: string, path: string) => relative(base, path);
export const key = (base: string, path: string) => `{key:${rel(base, path)}}`;
export const file = (path: string) => ({ project: "default", path });

export function writeBase(base: string): void {
  for (const p of BASE_PROCESSES) writeProcess(base, p);
}

export function run(
  store: Store,
  repo: FixtureRepo,
  id: string,
  startedAt: number,
  paths: string[],
  checkpointId: string | null = null,
) {
  store.runs.start({
    id,
    worktreeId: repo.id,
    revision: 1,
    testFiles: paths.map(file),
    checkpointId,
    logDir: "/tmp/runs",
    startedAt,
  });
}
