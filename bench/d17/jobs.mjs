// The jobs of one run, for the workflow's matrix: `node jobs.mjs <run.json>` prints them as one line.
import { readFileSync } from "node:fs";

/** 2,000 test files in Vitest 5, as many as large repositories have; two pairs there for the time it takes. */
export const JOBS = [
  { lane: "vitest-5", files: 2000, pairs: 2 },
  { lane: "vitest-4", files: 100 },
  { lane: "jest", files: 100 },
  { lane: "node-test", files: 100 },
  { lane: "pytest", files: 100 },
  { lane: "lint", files: 100 },
  { lane: "beside", files: 220 },
  { lane: "writer", files: 1600 },
  { lane: "writes", files: 200 },
  { lane: "used", files: 2950, pairs: 1 },
  { lane: "docker-jest", files: 100 },
  { lane: "docker-node-test", files: 100 },
  { lane: "docker-pytest", files: 100 },
];

/** `lanes` is `all` or names with commas; `files` and `pairs` of the run replace the ones of each job. */
export function jobsOf({ lanes = "all", files, pairs = 3 }) {
  const asked = lanes === "all" ? JOBS.map((j) => j.lane) : lanes.split(",");
  return asked.map((lane) => {
    const job = JOBS.find((j) => j.lane === lane) ?? { lane, files: 100 };
    return { lane, files: files ?? job.files, pairs: Math.min(pairs, job.pairs ?? pairs) };
  });
}

if (process.argv[1] === import.meta.filename)
  console.log(JSON.stringify(jobsOf(JSON.parse(readFileSync(process.argv[2], "utf8")))));
