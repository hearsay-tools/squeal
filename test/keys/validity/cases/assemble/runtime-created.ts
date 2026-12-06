import type { Case } from "../../case.js";

/*
 * Row 026-111 (spec 026 D28.3 as amended 2026-12-06): a runtime file the
 * test run creates (`createdByRun`) keys its reader, while missing, as the
 * file there does; then it is created, restored after a delete, and linked
 * to a directory, which conflicts as before. C's rule names a path under a
 * file, which cannot be inspected. A rule whose `createdByRun` is no
 * boolean is dropped. A tree before 026-111 drops every rule naming
 * `createdByRun`, so its keys name no runtime file.
 */

const A = "test/a.test.ts";
const B = "test/outside.test.ts";
const C = "test/c.test.ts";
const DATA = ".runtime/port.json";

export const RUNTIME_CREATED: readonly Case[] = [
  {
    kind: "assemble",
    name: "createdByRun runtime reader: missing, created, deleted, linked to a directory",
    why: "row 026-111: a fresh worktree keys a run-created runtime file as present",
    input: {
      files: {
        ".gitignore": ".runtime/\n",
        "squeal.config.json": JSON.stringify({
          runtimeFiles: [
            { project: "", tests: [A], paths: [DATA], createdByRun: true },
            { project: "", tests: [C], paths: ["setup.mjs/port.json"], createdByRun: true },
            { project: "", tests: [B], paths: [DATA], createdByRun: "yes" },
          ],
        }),
        [A]: "// A\n",
        [B]: "// B\n",
        [C]: "// C\n",
        "setup.mjs": "// setup\n",
      },
      untracked: { ".runtime/dir/x": "x\n" },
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
        { path: C, imports: [] },
      ],
      runtime: {
        observed: [
          { path: A, paths: [DATA] },
          { path: B, paths: [DATA] },
        ],
        verified: [
          { written: { [DATA]: "2345\n" } },
          { deleted: [DATA] },
          { deleted: [DATA], linked: { [DATA]: "dir" } },
        ],
      },
    },
  },
];
