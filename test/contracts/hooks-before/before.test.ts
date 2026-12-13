import { readFileSync, writeFileSync } from "node:fs";
import { expect, it } from "vitest";
import { controls } from "./controls.js";
import { GOLDEN } from "./generate.js";
import { vectors } from "./vectors.js";

it("keeps pre-tool recognition, selection, decisions and reasons identical to TypeScript", async () => {
  const rows = [...vectors(), ...(await controls())];
  const actual = rows.map((row) => `${JSON.stringify(row)}\n`).join("");
  if (process.env.SQUEAL_GENERATE_HOOKS_BEFORE === "1") writeFileSync(GOLDEN, actual);
  expect(actual).toBe(readFileSync(GOLDEN, "utf8"));
});
