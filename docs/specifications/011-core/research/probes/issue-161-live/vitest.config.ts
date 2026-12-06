import { defineConfig } from "vitest/config";

// Throwaway: runs only the issue-161-live probe, never part of Squeal's suite.
export default defineConfig({
  test: {
    include: ["unlisted-add-stays-unlisted.test.ts"],
    testTimeout: 240_000,
    hookTimeout: 120_000,
  },
});
