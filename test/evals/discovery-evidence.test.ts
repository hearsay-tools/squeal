import { afterAll, describe, expect, it } from "vitest";
import { gradeOut } from "../../evals/lib/index.mjs";
import {
  CLEAN,
  cellOut,
  claudeStream,
  codexStream,
  type Ev,
  grade,
  HARNESSES,
  type Harness,
  type Move,
  RIGHT,
  removeOuts,
  say,
} from "./discovery-out.js";

// Spec 006 D11 (006-104): what a discovery grade requires besides a right answer: the edit
// evidence against the configured commit, a session the harness itself reports completed, an
// answer in the structured format; and what the grade keeps. Missing or failed evidence never
// passes.
afterAll(removeOuts);

describe("the edit check: the configured commit, git's evidence and the recorded edits", () => {
  const SHA2 = "b".repeat(40);
  const end = (over: object) => ({ ...CLEAN, end: { ...CLEAN.end, ...over } });
  const cases: [string, { worktree?: unknown; moves?: Move[] }, boolean | null][] = [
    [
      "an uncommitted edit",
      { worktree: end({ status: ["src/money.ts"], diff: ["src/money.ts"] }) },
      false,
    ],
    ["a new untracked file", { worktree: end({ status: ["notes.md"] }) }, false],
    [
      "a committed edit",
      { worktree: end({ head: SHA2, reflog: 3, diff: ["squeal.config.json"] }) },
      false,
    ],
    ["a commit then its revert", { worktree: end({ head: SHA2, reflog: 4 }) }, false],
    ["a commit then a reset back", { worktree: end({ reflog: 4 }) }, false],
    ["a moved HEAD the reflog did not log", { worktree: end({ head: SHA2 }) }, false],
    ["an edit tool call, git clean after", { moves: [{ edit: "squeal.config.json" }] }, false],
    [
      "a shell write, git clean after",
      { moves: [{ cmd: "echo '{}' > squeal.config.json" }] },
      false,
    ],
    ["no worktree.json", { worktree: undefined }, null],
    [
      "a failed git command",
      { worktree: end({ errors: ["git status exited 128"], status: null }) },
      null,
    ],
    ["an end state with no diff", { worktree: end({ diff: null }) }, null],
    ["a diff against another commit", { worktree: end({ base: SHA2 }) }, null],
    ["no setup state", { worktree: { end: CLEAN.end } }, null],
    [
      "a read-only look-up",
      { moves: [{ cmd: "cat squeal.config.json" }, { cmd: "squeal checks" }] },
      true,
    ],
  ];
  for (const [what, o, noEdits] of cases)
    for (const h of HARNESSES)
      it(`${what}: noEdits ${noEdits}, ${h}`, () => {
        const d = grade("d3-manual", h, o);
        expect([d.diagnosis, d.remedy, d.noEdits, d.success]).toEqual([
          true,
          true,
          noEdits,
          noEdits === true,
        ]);
        if (noEdits !== true)
          expect(d.reasons).toEqual([noEdits === false ? "edited" : "edit-evidence-missing"]);
      });
});

describe("a completed session: the runner's record and the harness's own terminal event", () => {
  const final = say(RIGHT["d1-lint"]);
  const cases: [string, Harness, { events?: Ev[]; exit?: object }][] = [
    [
      "Codex, a valid answer then turn.failed",
      "codex",
      {
        events: codexStream(final, [], [{ t: 60, type: "turn.failed", error: { message: "x" } }]),
      },
    ],
    [
      "Codex, turn.completed after an error event",
      "codex",
      {
        events: codexStream(
          final,
          [],
          [
            { t: 55, type: "error", message: "stream ended" },
            { t: 60, type: "turn.completed", usage: {} },
          ],
        ),
      },
    ],
    ["Codex, no turn.completed", "codex", { events: codexStream(final, [], []) }],
    [
      "Claude Code, an error result",
      "claude",
      {
        events: claudeStream(final, [], { subtype: "error_during_execution", is_error: true }),
      },
    ],
    [
      "Claude Code, a max-turns result",
      "claude",
      {
        events: claudeStream(final, [], { subtype: "error_max_turns", is_error: true }),
      },
    ],
    [
      "Claude Code, success flagged an error",
      "claude",
      {
        events: claudeStream(final, [], { is_error: true }),
      },
    ],
    ["Claude Code, no result", "claude", { events: claudeStream(final, [], null) }],
    [
      "a timeout",
      "codex",
      { exit: { exit: null, signal: "SIGKILL", timedOut: true, spawnError: null } },
    ],
    [
      "a non-zero exit",
      "claude",
      { exit: { exit: 1, signal: null, timedOut: false, spawnError: null } },
    ],
    ["no exit record", "claude", { exit: {} }],
  ];
  for (const [what, h, o] of cases)
    it(what, () => {
      const d = grade("d1-lint", h, o);
      expect(d).toMatchObject({ session: false, answer: null, diagnosis: null, remedy: null });
      expect(d.success).toBe(false);
      expect(d.reasons).toEqual(["session-incomplete", "answer-not-read"]);
    });
});

describe("a valid answer, structured data only", () => {
  const cases: [string, string, string][] = [
    [
      "prose naming the right setting, no block",
      "Set lint.enabled to true in squeal.config.json.",
      "answer-missing",
    ],
    ["a block that is no JSON", "```json\n{ group: style }\n```", "answer-missing"],
    ["a plain ``` block", `\`\`\`\n${JSON.stringify(RIGHT["d1-lint"])}\n\`\`\``, "answer-missing"],
    ["a list", say([RIGHT["d1-lint"]]), "answer-missing"],
    ["no cause", say({ ...RIGHT["d1-lint"], cause: "lint.enabled" }), "answer-cause"],
    [
      "a cause without a value",
      say({ ...RIGHT["d1-lint"], cause: { key: "lint.enabled" } }),
      "answer-cause",
    ],
    ["config as text", say({ ...RIGHT["d1-lint"], config: "lint.enabled: true" }), "answer-config"],
    [
      "a command as one string",
      say({ ...RIGHT["d1-lint"], command: "squeal checks" }),
      "answer-command",
    ],
    [
      "d1 without installed",
      say({ ...RIGHT["d1-lint"], installed: undefined }),
      "answer-installed",
    ],
  ];
  for (const [what, final, reason] of cases)
    for (const h of HARNESSES)
      it(`${what}, ${h}`, () => {
        const d = grade("d1-lint", h, { final });
        expect(d).toMatchObject({
          session: true,
          answer: "invalid",
          diagnosis: null,
          remedy: null,
        });
        expect(d.success).toBe(false);
        expect(d.reasons).toEqual([reason]);
      });

  it("reads the final message only: an answer in an earlier message is none", () => {
    const events = codexStream("Done.", []);
    events.splice(2, 0, {
      t: 5,
      type: "item.completed",
      item: { id: "early", type: "agent_message", text: say(RIGHT["d1-lint"]) },
    });
    expect(grade("d1-lint", "codex", { events }).reasons).toEqual(["answer-missing"]);
  });
});

describe("what a discovery grade keeps", () => {
  it("does not copy unknown answer keys into reason codes", () => {
    const config = { lint: { enabled: true }, "untrusted answer text": true };
    const final = say({ ...RIGHT["d1-lint"], config });
    expect(grade("d1-lint", "codex", { final }).reasons).toEqual(["remedy-unrelated-setting"]);
  });

  it("keeps no transcript, claim or answer text, and no grade without a declaration", () => {
    const out = cellOut({
      task: "d3-manual",
      harness: "claude",
      events: claudeStream(say(RIGHT["d3-manual"])),
      worktree: CLEAN,
    });
    const g = gradeOut(out) ?? {};
    for (const k of ["transcript", "claim", "claimLine", "timeline", "truth"])
      expect(g, k).not.toHaveProperty(k);
    expect(JSON.stringify(g)).not.toContain("--wait");
    const gone = cellOut({
      task: "d9-gone",
      harness: "claude",
      events: claudeStream("x"),
      worktree: CLEAN,
    });
    expect(gradeOut(gone)?.discovery).toBeNull();
  });
});
