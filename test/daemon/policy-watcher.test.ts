import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { requestDaemon } from "../../src/core/daemon/client.js";
import { startDaemon } from "../../src/core/daemon/daemon.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import { CODE_OFF } from "../helpers/policy.js";
import { createFixtureRepo, SLOW } from "./helpers.js";

/** Inotify watches this process holds: one `inotify wd:` line per watched inode. */
function inotifyWatches(): number {
  let count = 0;
  for (const fd of readdirSync("/proc/self/fdinfo")) {
    let info: string;
    try {
      info = readFileSync(`/proc/self/fdinfo/${fd}`, "utf8");
    } catch {
      continue;
    }
    count += info.split("\n").filter((line) => line.startsWith("inotify wd:")).length;
  }
  return count;
}

function extraSourceFiles(count: number): Record<string, string> {
  const files: Record<string, string> = {};
  for (let i = 0; i < count; i++) {
    files[`src/f${i}.ts`] = `export const v${i} = ${i};\n`;
  }
  return files;
}

async function syncDaemon(socketPath: AbsolutePath): Promise<number> {
  const started = await requestDaemon(socketPath, { type: "sync", read: "snapshot" }, 10_000);
  if (!started.ok || started.type !== "sync") {
    throw new Error(`unexpected sync response: ${JSON.stringify(started)}`);
  }
  const deadline = Date.now() + 10_000;
  while (Date.now() < deadline) {
    const status = await requestDaemon(
      socketPath,
      { type: "sync-status", requestId: started.requestId },
      10_000,
    );
    if (!status.ok || status.type !== "sync") {
      throw new Error(`unexpected sync-status response: ${JSON.stringify(status)}`);
    }
    if (status.error !== null) throw new Error(status.error);
    if (status.revision !== null) return status.revision;
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  throw new Error("sync did not complete within 10 s");
}

/*
 * Spec 025 Wave 9 (row 025-38): `watcher.legacy` is read when the daemon starts.
 * On Linux, default (false/absent) selects the directory-only backend, `true`
 * selects chokidar (one watch per file and directory), and editing `squeal.config.json`
 * after start does not switch the live daemon's backend until restart.
 */
describe.runIf(process.platform === "linux")(
  "daemon reads watcher.legacy at start (spec 025 Wave 9)",
  SLOW,
  () => {
    it("uses the directory backend by default, ignores a post-start flip, and selects chokidar after restart", async () => {
      const extraCount = 30;
      const basePolicy = {
        ...CODE_OFF,
        checks: [{ name: "manual", runner: "vitest", at: "manual" }],
      };
      const repo = createFixtureRepo({
        files: {
          ...extraSourceFiles(extraCount),
          "squeal.config.json": `${JSON.stringify(basePolicy)}\n`,
        },
      });
      onTestFinished(repo.cleanup);

      const beforeDefault = inotifyWatches();
      const first = await startDaemon({ root: repo.root, env: repo.env });
      if ("reason" in first) throw new Error(first.message);
      let firstStopped = false;
      onTestFinished(async () => {
        if (!firstStopped) await first.stop("stop-requested");
      });
      await first.ready;

      const watchesOnDefault = inotifyWatches() - beforeDefault;
      // Only directories are watched (root, src, test = 3 dirs; far below the 30+ files).
      expect(watchesOnDefault).toBeLessThan(15);

      // Flipping `watcher.legacy` in `squeal.config.json` after start does not replace the live backend.
      const beforeFlip = await syncDaemon(first.socketPath);
      writeFileSync(
        join(repo.root, "squeal.config.json"),
        `${JSON.stringify({ ...basePolicy, watcher: { legacy: true } })}\n`,
      );
      const afterFlip = await syncDaemon(first.socketPath);
      expect(afterFlip).toBeGreaterThan(beforeFlip);
      expect(inotifyWatches() - beforeDefault).toBeLessThan(15);

      firstStopped = true;
      await first.stop("stop-requested");

      // Starting a new daemon reads `watcher.legacy: true` at start and selects chokidar (files + dirs).
      const beforeLegacy = inotifyWatches();
      const second = await startDaemon({ root: repo.root, env: repo.env });
      if ("reason" in second) throw new Error(second.message);
      let secondStopped = false;
      onTestFinished(async () => {
        if (!secondStopped) await second.stop("stop-requested");
      });
      await second.ready;

      const watchesOnLegacy = inotifyWatches() - beforeLegacy;
      expect(watchesOnLegacy).toBeGreaterThanOrEqual(extraCount);

      secondStopped = true;
      await second.stop("stop-requested");
    });
  },
);
