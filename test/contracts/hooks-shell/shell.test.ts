import { readFileSync, writeFileSync } from "node:fs";
import { beforeAll, expect, it } from "vitest";
import { ANTIGRAVITY_HOOKS } from "../../../src/harness/antigravity/hooks.js";
import { HOOKS } from "../../../src/harness/claude-code/hooks.js";
import { CODEX_HOOKS } from "../../../src/harness/codex/hooks.js";
import { GOLDEN } from "./generate.js";
import { generate } from "./oracle.js";

let contract: Awaited<ReturnType<typeof generate>>;
beforeAll(async () => {
  contract = await generate();
});

it("replays the shell contract through the TypeScript adapters", () => {
  const actual = contract.jsonl;
  if (process.env.SQUEAL_GENERATE_HOOKS_SHELL === "1") writeFileSync(GOLDEN, actual);
  const expected = readFileSync(GOLDEN);
  const bytes = Buffer.from(actual);
  if (!bytes.equals(expected)) {
    const offset = bytes.findIndex((byte, i) => byte !== expected[i]);
    const line = bytes
      .subarray(0, offset === -1 ? bytes.length : offset)
      .toString()
      .split("\n").length;
    throw new Error(`hooks-shell contract drift at line ${line}`);
  }
});

it("holds reports through the write callback and abandons a failed preparation in context", () => {
  const { rows } = contract;
  const receipt = (name: string) => rows.find((row) => row.name === name)?.receipt;
  expect(receipt("antigravity/stalled-output")).toEqual([
    "prepare",
    "stdout",
    "abandon",
    "close",
    "sent",
  ]);
  expect(receipt("codex/fault")).toEqual(["prepare", "abandon", "sent", "close"]);
  expect(receipt("codex/post")).toEqual(["prepare", "stdout", "ok", "commit", "close", "sent"]);
  expect(receipt("claude-code/wake-error")).toEqual([
    "prepare",
    "stderr",
    "error",
    "abandon",
    "close",
    "sent",
  ]);
});

it("covers every runtime entry with distinct case names", () => {
  const { rows } = contract;
  expect(new Set(rows.map((row) => row.name)).size).toBe(rows.length);
  for (const [harness, handlers] of Object.entries({
    "claude-code": HOOKS,
    codex: CODEX_HOOKS,
    antigravity: ANTIGRAVITY_HOOKS,
  })) {
    const entries = rows.filter((row) => row.harness === harness).map((row) => row.entry);
    expect(new Set(entries)).toEqual(new Set(Object.keys(handlers)));
  }
});
