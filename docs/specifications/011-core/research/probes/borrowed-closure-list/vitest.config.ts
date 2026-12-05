import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { defineConfig } from "vitest/config";
import { TEST_VERSION } from "../../../../../../test/fixed-version.js";

// A scratch HOME: nothing the probe starts reaches the real one.
const home = mkdtempSync(join(tmpdir(), "squeal-011-487-home-"));

export default defineConfig({
  define: { __SQUEAL_VERSION__: JSON.stringify(TEST_VERSION) },
  test: {
    include: ["docs/specifications/011-core/research/probes/borrowed-closure-list/*.test.ts"],
    maxWorkers: 2,
    testTimeout: 180_000,
    hookTimeout: 120_000,
    env: { HOME: home, XDG_RUNTIME_DIR: home },
  },
});
