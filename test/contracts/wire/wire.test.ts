import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { frames } from "./generate.js";

it("pins the runner host's marker, compact JSON and newline bytes (032 D3)", () => {
  expect(frames()).toBe(readFileSync(new URL("frames.txt", import.meta.url), "utf8"));
});
