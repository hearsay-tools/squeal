// The jobs of one run, for the workflow's matrix: `node jobs.mjs <run.json>` prints them as one line.
// `node jobs.mjs <run.json> arms` prints each version of the run with its name.
import { readFileSync } from "node:fs";

/** 2,000 test files in Vitest 5, as many as large repositories have. The longest jobs come first. */
export const JOBS = [
  { lane: "vitest-5", files: 2000 },
  { lane: "beside", files: 220 },
  { lane: "writer", files: 1600 },
  { lane: "vitest-4", files: 100 },
  { lane: "jest", files: 100 },
  { lane: "node-test", files: 100 },
  { lane: "pytest", files: 100 },
  { lane: "lint", files: 100 },
  { lane: "writes", files: 200 },
  { lane: "used", files: 2950, pairs: 1 },
  { lane: "docker-jest", files: 100 },
  { lane: "docker-node-test", files: 100 },
  { lane: "docker-pytest", files: 100 },
];

/** The versions of a run of one scene. Stable comes first, the version under test last. */
export const armsOf = ({ stable, base, beta }) => [
  { arm: "stable", tag: stable },
  ...(base ? [{ arm: "base", tag: base }] : []),
  { arm: "repair", tag: beta },
];

/**
 * `lanes` is `all` or names with commas; `files` and `pairs` of the run replace the ones of each job. A lane that has
 * one pair in the whole table gets as many as are asked for when it is named. `results` is for `used`: the commit.
 */
export function jobsOf({ lanes = "all", files, pairs = 3, scene, results }) {
  if (scene) return [{ lane: "scene", files: 0, pairs }];
  const asked = lanes === "all" ? JOBS.map((j) => j.lane) : lanes.split(",");
  return asked.map((lane) => {
    const job = JOBS.find((j) => j.lane === lane) ?? { lane, files: 100 };
    const most = lanes === "all" ? (job.pairs ?? pairs) : pairs;
    const more = lane === "used" && results ? { results } : {};
    return { lane, files: files ?? job.files, pairs: Math.min(pairs, most), ...more };
  });
}

if (process.argv[1] === import.meta.filename) {
  const run = JSON.parse(readFileSync(process.argv[2], "utf8"));
  if (process.argv[3] !== "arms") console.log(JSON.stringify(jobsOf(run)));
  else if (run.scene) for (const { arm, tag } of armsOf(run)) console.log(arm, tag);
  else console.log(`stable ${run.stable}\nbeta ${run.beta}`);
}
