import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { vectors } from "./vectors.js";

it("keeps ordered test news, view effects and text equal to production", () => {
  expect(vectors()).toBe(readFileSync(new URL("./vectors.jsonl", import.meta.url), "utf8"));
});
