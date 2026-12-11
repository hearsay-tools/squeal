import { spawnSync } from "node:child_process";
import { chmodSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect } from "vitest";
import { NODE_PATH, REPO, scratch } from "./checkout.js";
import { parseYaml, type Yaml } from "./workflow-yaml.js";

/*
 * Spec 018 D42 (row 018-94): helpers for the tests of the README's recipes
 * in "Results from CI" (recipes.test.ts, recipe-proof.test.ts): its
 * workflows parsed, their references checked as actionlint would, and
 * their scripts run under the shell GitHub gives them.
 */

const README = readFileSync(join(REPO, "README.md"), "utf8");

export function section(): string {
  const start = README.indexOf("\n## Results from CI\n");
  expect(start).toBeGreaterThan(-1);
  const end = README.indexOf("\n## ", start + 1);
  return README.slice(start, end === -1 ? undefined : end);
}

/** The section's fenced blocks in `language`, unindented. */
export function blocks(language: string): string[] {
  const fence = new RegExp(`^( *)\`\`\`${language}\\n([\\s\\S]*?)^ *\`\`\``, "gm");
  return [...section().matchAll(fence)].map(([, lead = "", body = ""]) =>
    body
      .split("\n")
      .map((line) => line.slice(Math.min(lead.length, line.length - line.trimStart().length)))
      .join("\n"),
  );
}

export type Map = { readonly [key: string]: Yaml };
export const isMap = (v: Yaml | undefined): v is Map =>
  typeof v === "object" && v !== null && !Array.isArray(v);
export const map = (v: Yaml | undefined): Map => {
  expect(isMap(v)).toBe(true);
  return v as Map;
};
export const list = (v: Yaml | undefined): Yaml[] => (Array.isArray(v) ? v : v == null ? [] : [v]);

/** The workflows: the setup, pull request selection, carry-forward, proof. */
export function workflows(): { setup: Map; select: Map; carry: Map; proof: Map } {
  const parsed = blocks("yaml").map((text) => map(parseYaml(text)));
  expect(parsed).toHaveLength(4);
  const [setup, select, carry, proof] = parsed as [Map, Map, Map, Map];
  return { setup, select, carry, proof };
}

export const jobsOf = (workflow: Map) => map(workflow.jobs);
export const stepsOf = (job: Map) => list(job.steps).map(map);
export const stepWith = (job: Map, key: string, value: string) => {
  const found = stepsOf(job).find((s) => s[key] === value);
  expect(found, `a step with ${key}: ${value}`).toBeDefined();
  return found as Map;
};

/** Every string in `value`, deep. */
export function strings(value: Yaml | undefined): string[] {
  if (typeof value === "string") return [value];
  if (Array.isArray(value)) return value.flatMap(strings);
  if (isMap(value)) return Object.values(value).flatMap(strings);
  return [];
}

/**
 * What actionlint checks of references: each `needs` names a job; each
 * `needs.<job>.outputs.<key>` names a job in `needs` that declares the
 * output; each `steps.<id>.outputs` names a step of the job.
 */
export function checkReferences(jobs: Map, complete: boolean): void {
  for (const [name, value] of Object.entries(jobs)) {
    const job = map(value);
    const needs = list(job.needs) as string[];
    for (const need of needs) expect(Object.keys(jobs), `${name} needs ${need}`).toContain(need);
    const ids = stepsOf(job).flatMap((s) => (typeof s.id === "string" ? [s.id] : []));
    for (const text of strings(job)) {
      for (const [, other = "", key = ""] of text.matchAll(/needs\.([\w-]+)\.outputs\.(\w+)/g)) {
        expect(needs, `${name} reads ${other}'s outputs`).toContain(other);
        if (complete) expect(Object.keys(map(map(jobs[other]).outputs))).toContain(key);
      }
      for (const [, other = ""] of text.matchAll(/needs\.([\w-]+)\.result/g)) {
        expect(needs, `${name} reads ${other}'s result`).toContain(other);
      }
      for (const [, id = ""] of text.matchAll(/steps\.([\w-]+)\.outputs/g)) {
        if (complete || ids.length > 0) expect(ids, `${name} reads step ${id}`).toContain(id);
      }
    }
  }
}

/** Runs `script` as GitHub's default `bash -e {0}` would. */
export function bash(script: string, env: Record<string, string>, cwd?: string) {
  return spawnSync("bash", ["-e", "-c", script], {
    cwd,
    encoding: "utf8",
    env: { PATH: NODE_PATH, ...env },
  });
}

/** A `squeal` on the PATH that logs its arguments, one per line, to `$STUB_ARGS`. */
export function stubSqueal(): string {
  const bin = scratch("stub-bin");
  writeFileSync(
    join(bin, "squeal"),
    '#!/bin/sh\nfor a in "$@"; do printf "%s\\n" "$a"; done >>"$STUB_ARGS"\necho -- >>"$STUB_ARGS"\n',
  );
  chmodSync(join(bin, "squeal"), 0o755);
  return bin;
}

/** A GitHub expression, `${{ text }}`, as a workflow writes it. */
export const gh = (text: string): string => ["$", "{{ ", text, " }}"].join("");
