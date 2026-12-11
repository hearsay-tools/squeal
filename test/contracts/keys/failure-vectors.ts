import { describeFailure } from "../../../src/core/state/fingerprint.js";
import type { Connection } from "../../../src/core/store/connection.js";
import { storeFailureText } from "../../../src/core/store/repos/results.js";
import type { CheckError } from "../../../src/core/types/check.js";
import type { SourceLocation } from "../../../src/core/types/common.js";
import { ASTRAL, type Vector } from "./vector.js";

/*
 * Spec 032 D4: a failure's fingerprint and summary (`describeFailure`) and
 * the id its text is stored under (`storeFailureText`). The fingerprint masks
 * temp paths below `os.tmpdir()`, its real path and `/tmp`: these inputs use
 * `/tmp` alone, so their outputs hold wherever `TMPDIR` points elsewhere.
 */

const AT: SourceLocation = { path: "test/a.test.ts", line: 12, column: 5 };

const error = (fields: Partial<CheckError>): CheckError => ({
  name: "AssertionError",
  message: "expected 1 to be 2",
  stack: null,
  location: AT,
  diff: null,
  ...fields,
});

const CASES: readonly {
  readonly name: string;
  readonly errors: CheckError[];
  readonly fallback: SourceLocation | null;
}[] = [
  { name: "no error, no location", errors: [], fallback: null },
  { name: "no error, the test's location", errors: [], fallback: AT },
  { name: "one assertion", errors: [error({})], fallback: null },
  {
    name: "volatile parts",
    errors: [
      error({
        name: "Error",
        message:
          "\u001b[31m  at 2026-12-11T10:20:30.123Z took 15 ms 0xDEADbeef localhost:51234 port 8080 " +
          "/tmp/vitest-AbC123/sub/a.js node_modules/.cache/vite/x.js " +
          "123e4567-e89b-12d3-a456-426614174000 0123456789abcdef0 12345678901234567890\u001b[39m\nsecond line",
        location: null,
      }),
    ],
    fallback: AT,
  },
  {
    name: "a load error with a code, causes and more errors",
    errors: [
      error({
        name: "TypeError",
        message: "fetch failed",
        code: "ERR_X",
        phase: "after-tests",
        causes: [
          { message: "connect ECONNREFUSED 127.0.0.1:3000", code: "ECONNREFUSED" },
          { message: "", code: "E2" },
        ],
      }),
      error({}),
      error({}),
    ],
    fallback: null,
  },
  {
    name: "an empty message, a setup phase and a recorder",
    errors: [
      error({ name: "Error", message: "\n  \n", phase: "setup", recorder: "the read of src/a.ts" }),
    ],
    fallback: null,
  },
  {
    name: "a labelled diff and a long line",
    errors: [
      error({
        message: `expected ${"x".repeat(200)} ${ASTRAL} to deeply equal y`,
        diff: '- Expected\n+ Received\n\n  {\n-   "a":   1,\n+   "a": 2,\n  }',
      }),
    ],
    fallback: null,
  },
];

/** A connection that keeps the failure text's insert instead of running it. */
function recording(): { conn: Connection; inserted: unknown[][] } {
  const inserted: unknown[][] = [];
  const conn = {
    run: (_sql: string, ...params: unknown[]) => inserted.push(params),
  } as unknown as Connection;
  return { conn, inserted };
}

export function failureVectors(): Vector[] {
  const described = CASES.map(({ name, errors, fallback }) => ({
    kind: "describeFailure",
    name,
    input: { errors, fallback, tempRoots: ["/tmp"] },
    output: describeFailure(errors, fallback),
  }));
  const stored = CASES.flatMap(({ name, errors }) =>
    [null, "a summary"].map((summary) => {
      const { conn, inserted } = recording();
      const id = storeFailureText(conn, summary, errors);
      const [row] = inserted;
      return {
        kind: "failureText",
        name: `${name}, ${summary === null ? "no summary" : "a summary"}`,
        input: { summary, errors },
        output: {
          id,
          row: row === undefined ? null : { id: row[0], summary: row[1], errors: row[2] },
        },
      };
    }),
  );
  return [...described, ...stored];
}
