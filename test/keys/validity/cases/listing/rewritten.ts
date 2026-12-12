import type { Case } from "../../case.js";

/*
 * Row 023-47: a run names a file it read and wrote (`rewritten`). The core
 * keys it as a read only when git tracks it (`trackedRewrites`); this one
 * is the run's untracked scratch, so it keys nothing, and the keys are the
 * release's, which reads no `rewritten`.
 *
 * Row 018-108 (review 0.1.804 B1): git's names are matched by their bytes
 * (`byteName`). A tracked name and a scratch name of characters past ASCII
 * key as the release keys them: the tracked one as a read, the scratch one
 * not.
 */

const TEST = "test/a.test.ts";

export const REWRITTEN_SCRATCH: readonly Case[] = [
  {
    kind: "assemble",
    name: "an untracked file the run read and wrote",
    why: "023-47: inputsOfReads asks git which rewritten files it tracks; an untracked one stays out, so no key moves",
    input: {
      files: { "data/x.txt": "x\n", [TEST]: "// a\n" },
      untracked: { "out.txt": "o\n" },
      environment: {
        project: "",
        runnerName: "validity",
        runnerVersion: "1",
        adapterVersion: "1",
        resolvedConfig: "{}",
        files: [],
      },
      closures: [{ path: TEST, imports: [] }],
      runtime: {
        freshObserved: [{ path: TEST, paths: ["data/x.txt"], rewritten: ["out.txt"] }],
      },
    },
  },
  {
    kind: "assemble",
    name: "a tracked file of a name past ASCII the run read and wrote, beside an untracked one",
    why: "018-108: trackedRewrites matches git's names by their UTF-8 bytes; a tracked data/ü.txt keys as a read, an untracked U+FFFD scratch file stays out, as the release keyed them",
    input: {
      files: { "data/x.txt": "x\n", "data/\u00fc.txt": "u\n", [TEST]: "// a\n" },
      untracked: { "out-\uFFFD.txt": "o\n" },
      environment: {
        project: "",
        runnerName: "validity",
        runnerVersion: "1",
        adapterVersion: "1",
        resolvedConfig: "{}",
        files: [],
      },
      closures: [{ path: TEST, imports: [] }],
      runtime: {
        freshObserved: [
          {
            path: TEST,
            paths: ["data/x.txt"],
            rewritten: ["data/\u00fc.txt", "out-\uFFFD.txt"],
          },
        ],
      },
    },
  },
];
