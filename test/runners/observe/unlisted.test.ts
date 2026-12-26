import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

// Row 032-784: a listing of a folder the run wrote is in no field, so the report says where there was none.
describe("observedInputs: folders the run made or found, and did not list", {
  timeout: 60_000,
}, () => {
  it.each([
    ["fs.statSync(d);", ["made"]],
    ["fs.statSync(d); fs.readdirSync(d);", undefined],
    ["fs.statSync(d); await fs.promises.readdir(d, { recursive: true });", undefined],
    ["fs.statSync(d); fs.opendirSync(d).closeSync();", undefined],
    ["fs.readdirSync(d);", undefined],
    ["fs.statSync(d); fs.rmdirSync(d);", undefined],
  ])("%s", (look, unlisted) => {
    const seen = observe({
      "main.mjs": `import fs from "node:fs"; const d = "made"; fs.existsSync("x"); fs.mkdirSync(d, { recursive: true }); ${look}`,
    });
    expect(seen.inputs[0]?.unlisted).toEqual(unlisted);
  });
});
