import { writeFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { encodeLine, LineReader } from "../../../src/core/runner-host/protocol.js";
import { describeFailure } from "../../../src/core/state/fingerprint.js";
import { Connection } from "../../../src/core/store/connection.js";
import { storeFailureText } from "../../../src/core/store/repos/results.js";
import type { CheckError } from "../../../src/core/types/check.js";
import type { RunReport } from "../../../src/core/types/runner.js";

export const FRAMES = new URL("./frames.jsonl", import.meta.url);

function error(text: string): CheckError {
  const { name, message } = new Error(text);
  return { name, message, stack: null, location: null, diff: null };
}

// The first two replies are the pair for the wire client's replay (032-42).
const cases: Record<string, CheckError[]> = {
  "lone-high": [error("\ud800")],
  replacement: [error("\ufffd")],
  fields: [
    {
      stack: "ignored by description, hashed first: \udcff",
      name: "E\ud800",
      message: "\ufeff\r\n\u001b[31m\ud800  12 ms /tmp/\ud801/x\udc01\u001b[39m\nsecond",
      code: "C\ud802",
      location: { path: "test/\udc02.ts", line: 42, column: 7 },
      causes: [
        { message: "\ud803", code: "\ud804" },
        { message: "😀", code: "\ud83d" },
      ],
      diff: "- Expected\ud800\n+ Received\n- \udc00\n+ \ud800",
    },
    { ...error("second"), recorder: "read of \ud800" },
  ],
  "split-cap": [error(`${"x".repeat(296)}😀abcd`)],
};

function reply(errors: CheckError[]): string {
  const file = { project: "", path: "a.test.js" };
  const check = {
    kind: "test",
    project: file.project,
    testPath: file.path,
    fullName: "fails",
  } as const;
  const report: RunReport = {
    end: "completed",
    durationMs: 1,
    completedFiles: [file],
    results: [{ check, outcome: "fail", durationMs: 1, location: null, errors }],
    fileErrors: [],
    failure: null,
  };
  return encodeLine({ id: 2, r: report });
}

function vector(conn: Connection, name: string, frame: string): string {
  const [message] = new LineReader().push(frame) as { r: RunReport }[];
  const result = message?.r.results[0];
  if (!result) throw new Error(`Missing result for ${name}`);
  const { summary, fingerprint } = describeFailure(result.errors, result.location);
  const id = storeFailureText(conn, summary, result.errors);
  const bound = conn.get(
    "SELECT summary, ? AS fingerprint, errors FROM failure_texts WHERE id = ?",
    fingerprint,
    id,
  );
  return JSON.stringify({ name, frame, summary, fingerprint, id, bound });
}

export function frames(): string {
  const conn = new Connection(new DatabaseSync(":memory:"));
  try {
    conn.run("CREATE TABLE failure_texts (id TEXT PRIMARY KEY, summary TEXT, errors TEXT)");
    const lines = Object.entries(cases).map(([name, errors]) => vector(conn, name, reply(errors)));
    return `${lines.join("\n")}\n`;
  } finally {
    conn.close();
  }
}

if (import.meta.main && process.argv.includes("--write")) writeFileSync(FRAMES, frames());
