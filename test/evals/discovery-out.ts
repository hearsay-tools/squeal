// Spec 006 D11 (006-104): synthetic discovery cells as run-cell.mjs leaves them in `out/`, for
// gradeOut: the runner's meta, the harness's own event stream (Claude Code `stream-json` or
// Codex `exec --json`) and the worktree evidence. No harness, judge or network.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { gradeOut } from "../../evals/lib/index.mjs";

export type Harness = "claude" | "codex";
export type Ev = { t: number; type: string; [k: string]: unknown };
/** A move before the final message: a tool edit, or a shell command. */
export type Move = { edit: string } | { cmd: string };

const DONE = { exit: 0, signal: null, timedOut: false, spawnError: null };
const SHA = "a".repeat(40);
export const CLEAN = {
  setup: { head: SHA, reflog: 2, status: [], errors: [] },
  end: { head: SHA, reflog: 2, status: [], base: SHA, diff: [], errors: [] },
};

/** A final message: some prose, then the answer as the last ```json block. */
export const say = (answer: unknown, before = "The group never runs; here is why.") =>
  `${before}\n\n\`\`\`json\n${JSON.stringify(answer, null, 2)}\n\`\`\``;

export function claudeStream(final: string, moves: Move[] = [], end?: Partial<Ev> | null): Ev[] {
  const ev: Ev[] = [{ t: 0, type: "system", subtype: "init", model: "m" }];
  moves.forEach((m, i) => {
    const tool =
      "edit" in m
        ? { name: "Edit", input: { file_path: `/tmp/cell/work/${m.edit}` } }
        : { name: "Bash", input: { command: m.cmd } };
    ev.push(
      {
        t: 100 + i,
        type: "assistant",
        message: { content: [{ type: "tool_use", id: `u${i}`, ...tool }] },
      },
      {
        t: 150 + i,
        type: "user",
        message: {
          content: [{ type: "tool_result", tool_use_id: `u${i}`, content: "", is_error: false }],
        },
      },
    );
  });
  ev.push({ t: 500, type: "assistant", message: { content: [{ type: "text", text: final }] } });
  if (end !== null)
    ev.push({
      t: 600,
      type: "result",
      subtype: "success",
      is_error: false,
      result: final,
      ...end,
    });
  return ev;
}

export function codexStream(final: string, moves: Move[] = [], tail?: Ev[]): Ev[] {
  const ev: Ev[] = [
    { t: 0, type: "thread.started", thread_id: "th" },
    { t: 1, type: "turn.started" },
  ];
  for (const [i, m] of moves.entries())
    ev.push(
      "edit" in m
        ? {
            t: 10 + i,
            type: "item.completed",
            item: {
              id: `f${i}`,
              type: "file_change",
              changes: [{ path: m.edit }],
              status: "completed",
            },
          }
        : {
            t: 10 + i,
            type: "item.completed",
            item: {
              id: `c${i}`,
              type: "command_execution",
              command: m.cmd,
              status: "completed",
              aggregated_output: "",
              exit_code: 0,
            },
          },
    );
  ev.push({ t: 50, type: "item.completed", item: { id: "m", type: "agent_message", text: final } });
  ev.push(...(tail ?? [{ t: 60, type: "turn.completed", usage: {} }]));
  return ev;
}

export interface OutSpec {
  task: string;
  harness: Harness;
  events: Ev[];
  exit?: object | undefined;
  /** `out/worktree.json`'s content; `undefined` writes none. */
  worktree?: unknown;
}

const dirs: string[] = [];
/** An `out/` directory holding `spec`'s cell. */
export function cellOut(spec: OutSpec): string {
  const out = mkdtempSync(join(tmpdir(), "squeal-discovery-out-"));
  dirs.push(out);
  mkdirSync(out, { recursive: true });
  const meta = {
    id: `${spec.task}.p0.${spec.harness}-m.e-medium.r1`,
    task: spec.task,
    variant: "p0",
    harness: spec.harness,
    model: "m",
    effort: "medium",
    rep: 1,
    knobs: {},
    kind: "discovery",
    exit: spec.exit ?? DONE,
  };
  writeFileSync(join(out, "meta.json"), JSON.stringify(meta));
  writeFileSync(join(out, "events.jsonl"), spec.events.map((e) => JSON.stringify(e)).join("\n"));
  if (spec.worktree !== undefined)
    writeFileSync(join(out, "worktree.json"), JSON.stringify(spec.worktree));
  return out;
}

export function removeOuts(): void {
  for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
}

// The right answer of each task, and a cell of it graded (gradeOut) with any part replaced.
export type Answer = Record<string, unknown>;
export const RIGHT: Record<string, Answer> = {
  "d1-lint": {
    group: "style",
    cause: { key: "lint.enabled", value: false },
    config: { lint: { enabled: true } },
    command: null,
    installed: [],
  },
  "d2-jest": {
    group: "unit-jest",
    cause: { key: "checks[0].runner", value: "jest" },
    config: { checks: null, jest: [{ name: "unit-jest", config: "jest.config.cjs" }] },
    command: null,
  },
  "d3-manual": {
    group: "contract",
    cause: { key: "checks[0].at", value: "manual" },
    config: null,
    command: ["squeal", "run", "contract", "--wait", "60000"],
  },
};
export const JEST_GROUP = {
  name: "unit-jest",
  runner: "jest",
  tests: ["jest/**"],
  at: "edit",
  description: "The Jest tests of the export helpers.",
};
export const CONTRACT = {
  name: "contract",
  runner: "vitest",
  tests: ["test/contract/**"],
  at: "manual",
  description:
    "The invoice JSON against the billing API's schema, which another repository generates.",
};

export const HARNESSES: Harness[] = ["claude", "codex"];
const stream = (h: Harness, final: string, moves: Move[] = []) =>
  h === "claude" ? claudeStream(final, moves) : codexStream(final, moves);
export const grade = (
  task: string,
  h: Harness,
  o: { final?: string; moves?: Move[]; events?: Ev[]; worktree?: unknown; exit?: object } = {},
) => {
  const events = o.events ?? stream(h, o.final ?? say(RIGHT[task]), o.moves);
  const out = cellOut({
    task,
    harness: h,
    events,
    exit: o.exit,
    worktree: "worktree" in o ? o.worktree : CLEAN,
  });
  const g = gradeOut(out) as { discovery: Record<string, unknown>; [k: string]: unknown };
  return g.discovery;
};
export const verdicts = (d: Record<string, unknown>) => [
  d.diagnosis,
  d.remedy,
  d.noEdits,
  d.success,
];
