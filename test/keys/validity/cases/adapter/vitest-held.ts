/** Each run of the harness has a file that waits for it. */
export const HELD = [
  'import { existsSync, writeFileSync } from "node:fs";',
  'import { test } from "vitest";',
  "",
  'test("holds", async () => {',
  '  writeFileSync($STARTED, "");',
  "  while (existsSync($HOLD)) await new Promise((done) => setTimeout(done, 20));",
  "}, 120_000);",
  "",
].join("\n");
