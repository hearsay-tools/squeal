import assert from "node:assert/strict";
import {
  type Edit,
  type Run,
  readClosure,
  readEdit,
  readOpen,
  readRun,
  readSwitch,
} from "./facts.js";
import { MARKER_WAIT_MS, type Operation, type render } from "./fixture.js";
import type { Outcome } from "./scenarios/types.js";
import { type Gap, type Played, verdictOf } from "./verdicts.js";

type FileReport = Run["files"][number];
type Reader = Edit["readers"][number];
function outcomeOf(file: FileReport, fullName: string): Outcome {
  if (!file.completed) return "unknown";
  if (file.fileError) return "file-error";
  return file.results.find((result) => result.fullName === fullName)?.outcome ?? "absent";
}

const WAITS = {
  cut: "the held file started, then the abort was sent",
  ended: "the run ended before the abort, so nothing was cut",
  waited: `the held file did not start within ${MARKER_WAIT_MS / 1000} s, so nothing was cut at it`,
};

/** The directories a lookup from `from` tries, nearest first, as `PackageImport` has it. */
function lookups(from: string): string[] {
  const parts = from === "" ? [] : from.split("/");
  return parts.map((_, at) => `${parts.slice(0, parts.length - at).join("/")}/`).concat("");
}
function reach(edited: string, fact: Reader, last: FileReport[]): [boolean, string] {
  const { path, affected: by, held, keyed, recreated, environment } = fact;
  const named = fact.imports.some(({ from, name }) =>
    lookups(from).some((dir) => edited.startsWith(`${dir}node_modules/${name}/`)),
  );
  const observed = last.some((file) => file.path === path && file.observed.includes(edited));
  return [
    by !== "none" || held || keyed || named || observed || recreated || environment,
    `affected=${by}, closure=${held}, keyed=${keyed}, package=${named}, observed=${observed}, recreated=${recreated}, environment=${environment}`,
  ];
}

function ordered(paths: readonly { path: string }[], facts: readonly { path: string }[]) {
  assert.deepEqual(
    facts.map((f) => f.path),
    paths.map((p) => p.path),
    "wrong test file order or count",
  );
}

/** One assertion ledger per play, used live by the adapter and replayed from journal facts. */
export class Assertions {
  private last: FileReport[] = [];
  private readonly failed: string[] = [];
  private readonly lines: string[] = [];
  private errored = false;
  constructor(private readonly tests: ReturnType<typeof render>["tests"]) {}

  // Diagnostic data supplied by a runner must not match a gap substring.
  private say(pass: boolean, text: string, detail = "") {
    if (!pass) this.failed.push(text);
    this.lines.push(`${pass ? "ok  " : "FAIL"} ${text}${detail}`);
  }
  note(text: string) {
    this.lines.push(`note ${text}`);
  }
  error(text: string) {
    this.errored = true;
    this.lines.push(`FAIL ${text}`);
  }
  played(scenario: string, pack: string, gap: Gap | undefined): Played {
    return {
      scenario,
      pack,
      verdict: verdictOf(this.failed, this.errored, gap),
      known: gap?.spec,
      lines: this.lines,
    };
  }
  score(op: Operation, raw: unknown) {
    const { at, tree, kind } = op;
    assert(raw && typeof raw === "object");
    for (const [key, value] of Object.entries({ at, tree, kind }))
      assert.equal(Reflect.get(raw, key), value, `wrong step ${at} ${key}`);
    switch (op.kind) {
      case "open":
      case "restart": {
        this.last = [];
        const { listed } = readOpen(raw);
        const prefix =
          at === -1 ? "" : `step ${at} ${kind === "open" ? "in" : "restarted"} ${tree}: `;
        const paths = this.tests.map((t) => t.path);
        this.say(
          paths.every((p) => listed.includes(p)),
          `${prefix}lists ${paths.join(", ")}`,
          ` (got ${listed.join(", ")})`,
        );
        return;
      }
      case "switch":
        readSwitch(raw);
        this.last = [];
        return;
      case "run":
        this.run(op, readRun(raw));
        return;
      case "edit":
        this.edit(op, readEdit(raw));
        return;
      case "lacks":
      case "holds": {
        const { readers } = readClosure(raw);
        ordered(op.of, readers);
        const { path } = op;
        for (const [i, { name }] of op.of.entries()) {
          const reader = readers[i];
          assert(reader);
          const { held, keyed, listed } = reader;
          if (kind === "lacks")
            this.say(
              !held && !keyed && !listed,
              `step ${at} before any run: ${path} is in no static closure of ${name} (closure=${held}, keyed=${keyed}, environment=${listed})`,
            );
          else
            this.say(
              held || keyed,
              `step ${at} holds: ${path} is in a closure of ${name} (closure=${held}, keyed=${keyed})`,
            );
        }
      }
    }
  }
  private run(op: Extract<Operation, { kind: "run" }>, run: Run) {
    const { at } = op;
    const { cut, files, end } = run;
    ordered(this.tests, files);
    if (end !== "completed") this.error(`step ${at} run ${end}`);
    if (op.cut) {
      assert(cut, "missing cut facts");
      const by = op.cut.cause;
      const sent = cut.signal === by && cut.stop === (by === "stop");
      this.say(cut.wait === "cut" && sent, `step ${at} cut for ${by}: ${WAITS[cut.wait]}`);
    } else assert.equal(cut, null, "unexpected cut");
    for (const { path, fullName, name, outcome: expected } of op.expect) {
      const file = files.find((f) => f.path === path);
      assert(file);
      const got = outcomeOf(file, fullName);
      this.say(
        got === expected,
        `step ${at} run (${end}): ${name} is ${got}, expected ${expected}`,
      );
    }
    this.last = files;
  }
  private edit(op: Extract<Operation, { kind: "edit" }>, edit: Edit) {
    const {
      at,
      write: { path: edited },
    } = op;
    ordered(op.reaches, edit.readers);
    if (op.sameStat)
      this.say(edit.sameStat === true, `step ${at} edit ${edited} kept size and mtime`);
    else assert.equal(edit.sameStat, null, "unexpected stat facts");
    for (const [i, { name }] of op.reaches.entries()) {
      const reader = edit.readers[i];
      assert(reader);
      const [reached, how] = reach(edited, reader, this.last);
      this.say(reached, `step ${at} edit ${edited}: reaches ${name} by ${how}`);
    }
    for (const { name, path } of op.direct) {
      const reader = edit.readers.find((r) => r.path === path);
      assert(reader);
      const { affected: by, marked } = reader;
      this.say(
        by === "direct" || marked,
        `step ${at} direct: ${edited} puts ${name} in direct (affected=${by}, marked=${marked})`,
      );
    }
  }
}
