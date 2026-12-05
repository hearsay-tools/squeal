import type { Case } from "../../case.js";

/*
 * Row 026-106 (spec 026 D28.3): a verified walk's key names a runtime file
 * that is missing here, so a walk with the file gone keys apart from one
 * with it there and adopts no pass that read it; the file back keys as
 * before. A bytes-only edit keys nothing, and a symlink to a directory
 * conflicts as a directory does. A reads the runtime file, B is selected by
 * no rule and observed it.
 */

const A = "test/a.test.ts";
const B = "test/outside.test.ts";
const DATA = ".runtime/port.json";

export const RUNTIME_MISSING: readonly Case[] = [
  {
    kind: "assemble",
    name: "verified runtime reader: file deleted, restored, edited, linked to a directory",
    why: "row 026-106: a woken walk with the runtime file missing adopts no stored pass",
    input: {
      files: {
        ".gitignore": ".runtime/\n",
        "squeal.config.json": JSON.stringify({
          runtimeFiles: [{ project: "", tests: [A], paths: [DATA] }],
        }),
        [A]: "// A\n",
        [B]: "// B\n",
        "setup.mjs": "// setup\n",
      },
      untracked: { [DATA]: "1234\n", ".runtime/dir/x": "x\n" },
      environment: {
        project: "",
        runnerName: "fixture",
        runnerVersion: "1",
        adapterVersion: "1",
        resolvedConfig: "{}",
        files: ["setup.mjs"],
      },
      closures: [
        { path: A, imports: [] },
        { path: B, imports: [] },
      ],
      runtime: {
        observed: [
          { path: A, paths: [DATA] },
          { path: B, paths: [DATA] },
        ],
        verified: [
          { deleted: [DATA] },
          { written: { [DATA]: "2345\n" } },
          { written: { [DATA]: "3456\n" } },
          { deleted: [DATA], linked: { [DATA]: "dir" } },
        ],
      },
    },
  },
];
