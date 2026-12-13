import { readFileSync, writeFileSync } from "node:fs";
import { expect, it } from "vitest";
import { generate } from "./oracle.js";

it("replays the shell contract through the TypeScript adapters", async () => {
  const file = new URL("./cases.jsonl", import.meta.url);
  const actual = await generate();
  if (process.env.SQUEAL_GENERATE_HOOKS_SHELL === "1") writeFileSync(file, actual);
  const expected = readFileSync(file, "utf8").split("\n");
  const lines = actual.split("\n");
  expect(lines).toHaveLength(expected.length);
  for (const [i, line] of lines.entries()) {
    expect(line === expected[i], `hooks-shell contract drift at line ${i + 1}`).toBe(true);
  }
});
