import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { generateStatesContract, STATES_FILE } from "./generate.js";

/*
 * Row 032-13: `states.jsonl` holds what the TypeScript states sections make
 * of each case now. A change that moves any section fails here until the file
 * is rewritten (`pnpm exec tsx test/contracts/status-states/generate.ts --write`),
 * and the rewrite then fails the Rust job until `squeal-states` follows.
 */

describe("status states contract", () => {
  it("states.jsonl is what the TypeScript sections give now", async () => {
    const committed = readFileSync(STATES_FILE, "utf8");
    const generated = await generateStatesContract();
    const lines = (text: string) => text.split("\n").filter((line) => line !== "");
    const names = (text: string) => lines(text).map((line) => JSON.parse(line).name as string);
    expect(names(generated)).toEqual(names(committed));
    for (const [at, line] of lines(generated).entries()) expect(line).toBe(lines(committed)[at]);
  }, 120_000);
});
