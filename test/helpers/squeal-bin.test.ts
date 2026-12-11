import { describe, expect, it } from "vitest";
import { squealArgv, squealBin } from "./squeal-bin.js";

/* Spec 032 D6: the CLI's argv prefix. */

describe("squealArgv (spec 032 D6)", () => {
  it("runs the script under this Node, its flags first, with SQUEAL_BIN unset or empty", () => {
    for (const env of [{}, { SQUEAL_BIN: "" }]) {
      expect(squealArgv("/x/squeal.mjs", ["--import", "tsx"], env)).toEqual([
        process.execPath,
        "--import",
        "tsx",
        "/x/squeal.mjs",
      ]);
      expect(squealBin(env)).toBeUndefined();
    }
  });

  it("runs the binary SQUEAL_BIN names alone, with no Node flags and no script", () => {
    expect(squealArgv("/x/squeal.mjs", ["--import", "tsx"], { SQUEAL_BIN: "/b/squeal" })).toEqual([
      "/b/squeal",
    ]);
  });
});
