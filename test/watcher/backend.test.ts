import { mkdirSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { WatchHint, WatchSpec, WatchSubscription } from "../../src/core/types/watcher.js";
import {
  createWatcherBackend,
  type WatcherBackendOptions,
} from "../../src/core/watcher/backend.js";
import { delay, makeRepo, waitFor } from "./helpers.js";

describe("createWatcherBackend selection (spec 025 Wave 9)", () => {
  it("selects the directory backend by default on Linux", () => {
    expect(createWatcherBackend("linux").name).toBe("dir");
    expect(createWatcherBackend("linux", { legacy: false }).name).toBe("dir");
  });

  it("the key selects chokidar on Linux", () => {
    expect(createWatcherBackend("linux", { legacy: true }).name).toBe("chokidar");
  });

  it("the key is ignored on darwin", () => {
    expect(createWatcherBackend("darwin").name).toBe("parcel");
    expect(createWatcherBackend("darwin", { legacy: false }).name).toBe("parcel");
    expect(createWatcherBackend("darwin", { legacy: true }).name).toBe("parcel");
  });

  it("selects chokidar on other platforms regardless of legacy", () => {
    expect(createWatcherBackend("win32").name).toBe("chokidar");
    expect(createWatcherBackend("win32", { legacy: false }).name).toBe("chokidar");
    expect(createWatcherBackend("win32", { legacy: true }).name).toBe("chokidar");
  });
});

/**
 * One contract across backends: dir (Linux default), chokidar (Linux legacy),
 * and @parcel/watcher (macOS; research found it loses writes in renamed
 * directories on Linux, so its live suite runs only on darwin).
 */
const BACKENDS: readonly {
  readonly platform: NodeJS.Platform;
  readonly options?: WatcherBackendOptions;
  readonly name: string;
  readonly run: boolean;
}[] = [
  { platform: "linux", name: "dir", run: true },
  { platform: "linux", options: { legacy: true }, name: "chokidar", run: true },
  { platform: "darwin", name: "parcel", run: process.platform === "darwin" },
];

for (const { platform, options, name, run } of BACKENDS) {
  describe.runIf(run)(`${name} backend`, () => {
    let root: string;
    let cleanup: () => void;
    let hints: WatchHint[];
    let errors: Error[];
    let sub: WatchSubscription | null;

    const spec = (excluded: string[], extraFiles: string[] = []): WatchSpec => ({
      root,
      excluded: [".git", ...excluded].map((p) => join(root, p)),
      extraFiles: extraFiles.map((p) => join(root, p)),
    });
    const seen = (rel: string) => hints.some((h) => h.path === join(root, rel));
    const start = async (watchSpec: WatchSpec) => {
      sub = await createWatcherBackend(platform, options).watch(watchSpec, {
        onHints: (batch) => hints.push(...batch),
        onDropped: (reason) => errors.push(new Error(reason)),
        onError: (error) => errors.push(error),
      });
    };

    beforeEach(() => {
      ({ root, cleanup } = makeRepo());
      hints = [];
      errors = [];
      sub = null;
    });
    afterEach(async () => {
      await sub?.close();
      cleanup();
    });

    it("is selected for its platform", () => {
      expect(createWatcherBackend(platform, options).name).toBe(name);
    });

    it("reports a write after an atomic save", async () => {
      await start(spec(["out"]));
      writeFileSync(join(root, "src/a.ts.tmp"), "saved\n");
      renameSync(join(root, "src/a.ts.tmp"), join(root, "src/a.ts"));
      await waitFor(() => seen("src/a.ts"));
      await delay(200);
      hints = [];
      writeFileSync(join(root, "src/a.ts"), "written after the save\n");
      await waitFor(() => seen("src/a.ts"));
    });

    it("reports files written inside a renamed directory", async () => {
      await start(spec(["out"]));
      renameSync(join(root, "src/lib"), join(root, "src/moved"));
      await waitFor(() => seen("src/moved/b.ts"));
      await delay(200);
      hints = [];
      writeFileSync(join(root, "src/moved/b.ts"), "edited\n");
      writeFileSync(join(root, "src/moved/new.ts"), "new\n");
      await waitFor(() => seen("src/moved/b.ts") && seen("src/moved/new.ts"));
    });

    it("never reports excluded paths, but reports extra files inside them", async () => {
      await start(spec(["out"], ["out/gen.js"]));
      writeFileSync(join(root, "out/other.js"), "x\n");
      writeFileSync(join(root, "out/gen.js"), "regenerated\n");
      writeFileSync(join(root, "src/a.ts"), "edited\n");
      await waitFor(() => seen("src/a.ts") && seen("out/gen.js"));
      await delay(200);
      expect(seen("out/other.js")).toBe(false);
      expect(hints.some((h) => h.path.startsWith(join(root, ".git")))).toBe(false);
    });

    it("applies an updated spec to a live watch", async () => {
      mkdirSync(join(root, "tmp"));
      await start(spec(["out"]));
      await sub?.update(spec(["tmp"]));
      await delay(100);
      writeFileSync(join(root, "tmp/x.ts"), "x\n");
      writeFileSync(join(root, "out/y.js"), "y\n");
      writeFileSync(join(root, "src/a.ts"), "edited\n");
      await waitFor(() => seen("src/a.ts") && seen("out/y.js"));
      await delay(200);
      expect(seen("tmp/x.ts")).toBe(false);
      expect(errors).toEqual([]);
    });
  });
}
