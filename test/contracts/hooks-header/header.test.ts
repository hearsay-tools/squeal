import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { vectors } from "./generate.js";

test("hook header text and requested marks match production delivery", async () => {
  expect(await vectors()).toBe(readFileSync(new URL("./vectors.jsonl", import.meta.url), "utf8"));
});
