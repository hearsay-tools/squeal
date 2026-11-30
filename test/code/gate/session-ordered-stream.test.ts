import { describe, expect, it } from "vitest";
import type { GateEvent } from "../../../src/core/code/gate/events.js";
import type { SelectionSummary } from "../../../src/core/code/gate/prerun.js";
import { orderedStream } from "../../../src/core/code/gate/session-run.js";
import type { ChangedSet } from "../../../src/core/code/gate/types.js";

/*
 * Spec 020 (row 020-73): `orderedStream` enforces the gate session's ranked
 * event order (`selected` 1, `estimated` 2, `prepare-output` 3) while passing
 * unranked kinds such as `note` at any point.
 */

const SUMMARY: SelectionSummary = { runners: [], leftOut: [], setups: [], unloaded: [] };
const CHANGED: ChangedSet = {
  ref: "HEAD",
  baseCommit: "0".repeat(40),
  headCommit: "0".repeat(40),
  dirty: false,
  paths: [],
  functions: [],
  counted: [],
  inErrors: [],
  uncounted: [],
};

const SELECTED: GateEvent = { kind: "selected", summary: SUMMARY, changed: CHANGED };
const ESTIMATED: GateEvent = {
  kind: "estimated",
  estimates: [],
  leftSeconds: 60,
  budget: { fit: { leftSeconds: 60, seconds: 10, known: 1 } },
  wholeProjects: [],
};
const PREPARE_OUTPUT: GateEvent = { kind: "prepare-output", text: "built\n" };
const note = (text: string): GateEvent => ({ kind: "note", text });

describe("orderedStream (row 020-73)", () => {
  it("throws when selected arrives after estimated", () => {
    const seen: GateEvent["kind"][] = [];
    const emit = orderedStream<GateEvent>((e) => seen.push(e.kind));
    emit(ESTIMATED);
    expect(() => emit(SELECTED)).toThrowError("gate session: selected after estimated");
    expect(seen).toEqual(["estimated"]);
  });

  it("throws when estimated arrives after prepare-output", () => {
    const seen: GateEvent["kind"][] = [];
    const emit = orderedStream<GateEvent>((e) => seen.push(e.kind));
    emit(PREPARE_OUTPUT);
    expect(() => emit(ESTIMATED)).toThrowError("gate session: estimated after prepare-output");
    expect(seen).toEqual(["prepare-output"]);
  });

  it("throws when selected arrives after prepare-output", () => {
    const seen: GateEvent["kind"][] = [];
    const emit = orderedStream<GateEvent>((e) => seen.push(e.kind));
    emit(PREPARE_OUTPUT);
    expect(() => emit(SELECTED)).toThrowError("gate session: selected after prepare-output");
    expect(seen).toEqual(["prepare-output"]);
  });

  it("passes ranked kinds in order, repeated prepare-output, and unranked notes anywhere", () => {
    const seen: string[] = [];
    const emit = orderedStream<GateEvent>((e) =>
      seen.push(e.kind === "note" ? `note:${e.text}` : e.kind),
    );
    emit(note("before"));
    emit(SELECTED);
    emit(note("after-selected"));
    emit(ESTIMATED);
    emit(note("after-estimated"));
    emit(PREPARE_OUTPUT);
    emit(PREPARE_OUTPUT);
    emit(note("after-prepare"));
    expect(seen).toEqual([
      "note:before",
      "selected",
      "note:after-selected",
      "estimated",
      "note:after-estimated",
      "prepare-output",
      "prepare-output",
      "note:after-prepare",
    ]);
  });
});
