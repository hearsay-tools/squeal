import { chmodSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import type { PsPlaces } from "../../../src/core/ps/model.js";
import { smallHost } from "./cases-window.js";
import { put } from "./common.js";
import type { Built, SnapshotCase } from "./host.js";
import { HOME_CACHE } from "./host-parts.js";

/*
 * Row 032-23: what the snapshot adds after its window (`snapshot.ts`): the
 * managed containers of a fake `docker ps` (spec 027 D7.3), and the
 * temporary checkouts (spec 023 D6), whose owners' liveness is a fake signal
 * 0. A checkout owner has no start time, so `leaseProcessAlive` only
 * signals it; it never reads `/proc/self/ns/pid` or a stat.
 */

/** One `docker ps` line in `PS_FORMAT`: ID, name, state, worktree, target, image, pid. */
const row = (...fields: string[]): string => fields.join("\t");

const LISTING = [
  row("0123456789abcdef".repeat(4), "squeal-live", "running", "wt-1", "node22", "sha256:aa", "800"),
  row("feedbeef00112233", "squeal-dead", "exited", "wt-2", "py", "sha256:bb", "202"),
  row("c0ffee", "squeal-unlabelled", "created", "wt-3", "node22", "sha256:cc", ""),
  row("short", "only-two"),
  "",
].join("\n");

const marker = (commonDir: string, pid: number, more: object = {}): string =>
  `${JSON.stringify({ v: 1, owner: { pid, startTime: null, pidNamespace: null }, commit: "c0", commonDir, createdAt: 1_000, ...more })}\n`;

/** The small host with checkouts in the cache root (`root`) and in `alpha`'s git folder. */
function withCheckouts(base: string, places: PsPlaces, root: string): Built {
  const built = smallHost(base, places);
  const repo = join(base, "alpha", ".git");
  const other = join(base, "other", ".git");
  put(root, "alpha-folder/tmp-live/marker.json", marker(repo, 101));
  mkdirSync(join(root, "alpha-folder", "tmp-live", "tree"));
  put(root, "alpha-folder/tmp-dead/marker.json", marker(repo, 201, { createdAt: 2_500.5 }));
  put(root, "other-folder/tmp-other/marker.json", marker(other, 202));
  put(root, "other-folder/bad/marker.json", "{");
  put(repo, "squeal/checkouts/tmp-git/marker.json", marker(repo, 203));
  return { ...built, signals: [101], checkouts: true };
}

export const EDGE_CASES: readonly SnapshotCase[] = [
  {
    name: "containers-listed",
    argv: ["--json"],
    build: (base, places) => ({
      ...smallHost(base, places),
      containers: { output: `${LISTING}\n`, alive: [800] },
    }),
  },
  {
    name: "containers-docker-fails",
    argv: ["--json"],
    build: (base, places) => ({
      ...smallHost(base, places),
      containers: { output: null, alive: [] },
    }),
  },
  {
    name: "checkouts",
    argv: ["--json"],
    build: (base, places) => withCheckouts(base, places, join(base, "cache/squeal/checkouts")),
  },
  {
    name: "checkouts-repo",
    argv: ["--repo", "--json"],
    build: (base, places) => withCheckouts(base, places, join(base, "cache/squeal/checkouts")),
  },
  {
    name: "checkouts-home-cache",
    argv: ["--json"],
    build: (base, places) => ({
      ...withCheckouts(base, places, join(base, "home", HOME_CACHE, "squeal/checkouts")),
      xdgCacheHome: null,
    }),
  },
  {
    name: "checkouts-cache-unreadable",
    argv: ["--json"],
    build: (base, places) => {
      const built = withCheckouts(base, places, join(base, "cache/squeal/checkouts"));
      chmodSync(join(base, "cache/squeal/checkouts"), 0);
      return built;
    },
  },
];
