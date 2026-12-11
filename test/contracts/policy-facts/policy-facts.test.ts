import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { FACTS_FILE, generateFactsContract } from "./generate.js";

/*
 * Row 032-15: `facts.jsonl` holds what TypeScript's policy functions give for
 * each case now. A change that moves any fact fails here until the file is
 * rewritten (`pnpm exec tsx test/contracts/policy-facts/generate.ts --write`),
 * and the rewrite then fails the Rust job until `squeal-policy` follows.
 */

describe("policy facts contract", () => {
  it("facts.jsonl is what the TypeScript policy functions give now", () => {
    const committed = readFileSync(FACTS_FILE, "utf8");
    const generated = generateFactsContract();
    const lines = (text: string) => text.split("\n").filter((line) => line !== "");
    const names = (text: string) => lines(text).map((line) => JSON.parse(line).name as string);
    expect(names(generated)).toEqual(names(committed));
    for (const [at, line] of lines(generated).entries()) expect(line).toBe(lines(committed)[at]);
  }, 60_000);
});
