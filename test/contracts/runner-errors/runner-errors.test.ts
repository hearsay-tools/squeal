import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { FRAMES, frames } from "./generate.js";

it("pins the runner replies, pre-binding descriptions and SQLite TEXT (032-30)", () => {
  expect(frames()).toBe(readFileSync(FRAMES, "utf8"));
});
