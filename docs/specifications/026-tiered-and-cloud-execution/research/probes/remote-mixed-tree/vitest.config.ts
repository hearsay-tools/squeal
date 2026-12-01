import { defineConfig } from "vitest/config";
// Throwaway: runs only this folder's probes, from the repository root.
export default defineConfig({
  test: {
    root: new URL("../../../../../../", import.meta.url).pathname,
    include: ["docs/specifications/026-tiered-and-cloud-execution/research/probes/remote-mixed-tree/*.probe.test.ts"],
    testTimeout: 30_000,
  },
});
