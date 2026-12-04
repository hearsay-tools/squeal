import type { SeededProject } from "./node-test-seed.js";

/** The line every `init` prints when it creates the config. */
export const INIT_CONFIG_WRITTEN = "wrote squeal.config.json";

/**
 * Spec 005 D3 (2026-12-04 amendment): a new config holds only keys that differ
 * from the defaults, so `{}` or the seeded node:test projects.
 */
export function minimalInitConfig(projects: readonly SeededProject[]): Record<string, unknown> {
  return projects.length === 0 ? {} : { nodeTest: projects };
}
