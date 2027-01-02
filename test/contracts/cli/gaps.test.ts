import { describe, expect, it } from "vitest";
import { BINARY_GAPS, type BinaryGaps, binaryOf, judge } from "../binary-gaps.js";
import { CASES, caseTestId } from "./cases.js";
import { differences, type Ran } from "./parity.js";

/* Spec 032 D6: the per-binary gap list on spec 016's verdicts. */

const GAPS: BinaryGaps = {
  rust: { "cli/status-json": { spec: "032 D8", fails: ["stdout"] } },
  typescript: {},
};

const ran = (stdout: string, code: number | null = 0): Ran => ({
  stdout: Buffer.from(stdout),
  code,
  stderr: Buffer.alloc(0),
  error: null,
});

describe("binary gaps (spec 032 D6)", () => {
  it("fails a listed gap that passes as UNEXPECTED PASS", () => {
    const judged = judge("cli/status-json", "rust", [], false, GAPS);
    expect(judged.verdict).toBe("UNEXPECTED PASS");
    expect(judged.accepted).toBe(false);
    expect(judged.message).toContain("UNEXPECTED PASS cli/status-json × rust (listed gap: 032 D8)");
  });

  it("accepts a listed gap failing only its listed lines, and fails any other line", () => {
    const stdout = differences(ran("a\n"), ran("b\n"));
    expect(judge("cli/status-json", "rust", stdout, false, GAPS).verdict).toBe("KNOWN");
    const exit = differences(ran("a\n", 0), ran("a\n", 1));
    expect(judge("cli/status-json", "rust", exit, false, GAPS).verdict).toBe("FAIL");
    expect(judge("cli/status-json", "rust", stdout, true, GAPS).verdict).toBe("FAIL");
  });

  it("holds a gap to its binary: the same case unlisted passes or fails plainly", () => {
    expect(judge("cli/status-json", "typescript", [], false, GAPS).verdict).toBe("PASS");
    expect(judge("cli/status-json", "typescript", ["stdout: x"], false, GAPS).verdict).toBe("FAIL");
  });

  it("lists gaps only for cases that exist", () => {
    const ids = new Set(CASES.map(caseTestId));
    for (const gaps of Object.values(BINARY_GAPS)) {
      for (const id of Object.keys(gaps)) expect(ids, id).toContain(id);
    }
    expect(ids.size).toBe(CASES.length);
  });

  it("reads the binary from SQUEAL_BIN_KIND, the Rust binary by default", () => {
    expect(binaryOf({})).toBe("rust");
    expect(binaryOf({ SQUEAL_BIN_KIND: "typescript" })).toBe("typescript");
  });

  it("can distinguish two refusals that both exit 2 with no stdout", () => {
    const usage = { ...ran("", 2), stderr: Buffer.from("usage") };
    const unsupported = { ...ran("", 2), stderr: Buffer.from("unsupported") };
    expect(differences(usage, unsupported, true)).toEqual([
      'stderr: differs at byte 1 (line 1, 5 vs 11 bytes): expected "usage", got "unsupported"',
    ]);
  });

  it("names the first differing byte and both lines", () => {
    const [line] = differences(ran('{\n  "a": 1\n}\n'), ran('{\n  "a": 1.0\n}\n'));
    expect(line).toBe(
      'stdout: differs at byte 10 (line 2, 13 vs 15 bytes): expected "  \\"a\\": 1", got "  \\"a\\": 1.0"',
    );
  });

  it("leaves out how busy the computer is now, not the load that a failure recorded", () => {
    const now = (load: string) => ran(`{\n  "host": {\n    "loadAverage": ${load},\n  }\n}\n`);
    expect(differences(now("2.61"), now("12"))).toEqual([]);
    expect(differences(now("2.61"), now("null"))).toHaveLength(1);
    const failure = (load: string) => ran(`{\n      "loadAverage": ${load}\n}\n`);
    expect(differences(failure("2.61"), failure("2.75"))).toHaveLength(1);
  });

  it("names the first lines when the first byte differs", () => {
    const [line] = differences(ran("Complexity: 1\nx\n"), ran("The store\n"));
    expect(line).toBe(
      'stdout: differs at byte 0 (line 1, 16 vs 10 bytes): expected "Complexity: 1", got "The store"',
    );
  });
});
