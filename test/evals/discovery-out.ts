// Spec 006 D11 (006-104): synthetic discovery cells as run-cell.mjs leaves them in `out/`, for
// gradeOut: the runner's meta, the harness's own event stream (Claude Code `stream-json` or
// Codex `exec --json`) and the worktree evidence. No harness, judge or network.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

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
