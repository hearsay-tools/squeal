import { readFileSync, writeFileSync } from "node:fs";
import { afterAll, expect, it } from "vitest";
import { control, controls } from "./controls.js";
import { GOLDEN } from "./generate.js";
import { vectors } from "./vectors.js";

const scenarios = controls();
const generate = process.env.SQUEAL_GENERATE_HOOKS_BEFORE === "1";
const lines = generate ? [] : readFileSync(GOLDEN, "utf8").split("\n");
const firstControl = lines.length - scenarios.length - 1; // Last line is empty.
const generated: string[] = [];

// Compare raw lines, including the final newline. Each control owns one line
// and one disposable repo, independent of which tests Vitest selects or runs first.
it("keeps pre-tool recognition, selection and reasons identical to TypeScript", () => {
  const prefix = vectors().map((row) => JSON.stringify(row));
  if (generate) generated[0] = prefix.join("\n");
  else {
    expect(firstControl).toBe(prefix.length);
    expect(lines.at(-1)).toBe("");
    expect(lines.slice(0, firstControl)).toEqual(prefix);
  }
});

for (const [index, args] of scenarios.entries()) {
  it(`keeps pre-tool decisions for ${args.join(" ")}`, async () => {
    const actual = JSON.stringify(await control(...args));
    if (generate) generated[index + 1] = actual;
    else expect(actual).toBe(lines[firstControl + index]);
  });
}

if (generate) {
  afterAll(() => {
    // Never overwrite the golden with a failed or filtered run.
    expect(generated).toHaveLength(1 + scenarios.length);
    expect([...generated]).not.toContain(undefined);
    const actual = `${generated.join("\n")}\n`;
    writeFileSync(GOLDEN, actual);
    expect(readFileSync(GOLDEN, "utf8")).toBe(actual);
  });
}
