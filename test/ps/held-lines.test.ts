import { describe, expect, test } from "vitest";
import { render } from "../../src/core/ps/render.js";
import type { PsHeldCommand } from "../../src/core/ps/shape.js";
import { EXAMPLE_AT, exampleSnapshot } from "./fixture-snapshot.js";

/*
 * Spec 030 D6.1 (row 030-05): the `Held commands` block of `squeal ps`'s
 * text: worktree, command, placement, pid, a local command's CPU and memory,
 * its permit and the time left on its hold. Without held commands the text
 * is as before.
 */

const MIB = 2 ** 20;
const MINUTE = 60_000;

function held(over: Partial<PsHeldCommand> = {}): PsHeldCommand {
  return {
    root: "/home/user/projects/alpha",
    worktreeId: "1e2484abf6bcdf96",
    command: "pnpm test",
    placement: "local",
    remoteMachineId: null,
    pid: 7001,
    wrapperPid: 7000,
    cpuPct: 187.4,
    privateBytes: 280 * MIB,
    swapBytes: 0,
    permitIndex: 2,
    until: EXAMPLE_AT + 25 * MINUTE,
    remainingMs: 25 * MINUTE,
    ...over,
  };
}

const text = (heldCommands?: readonly PsHeldCommand[]) =>
  render(exampleSnapshot(heldCommands === undefined ? {} : { heldCommands }), { full: false });

describe("the Held commands block (spec 030 D6.1)", () => {
  test("a local, a remote, an unplaced and a storeless command, after the repositories", () => {
    const lines = text([
      held(),
      held({
        root: "/home/user/projects/beta",
        command: "pytest -x",
        placement: "remote",
        remoteMachineId: "m-1",
        pid: 7101,
        cpuPct: null,
        privateBytes: null,
        swapBytes: null,
        permitIndex: null,
        remainingMs: 90 * MINUTE,
      }),
      held({ placement: null, permitIndex: null, cpuPct: null, privateBytes: null }),
      held({ root: null, worktreeId: "00000000deadbeef", until: null, remainingMs: null }),
    ]).split("\n");
    const at = lines.indexOf("Held commands");
    expect(lines.slice(at, at + 5)).toEqual([
      "Held commands",
      "  pid 7001 · /home/user/projects/alpha · local · CPU 187% · memory 280M · permit 2 · 25m left · `pnpm test`",
      "  pid 7101 · /home/user/projects/beta · remote m-1 · CPU and memory on the remote · no local permit · 90m left · `pytest -x`",
      "  pid 7001 · /home/user/projects/alpha · placement not recorded · CPU ? · memory ? · no permit held · 25m left · `pnpm test`",
      "  pid 7001 · worktree 00000000 · local · CPU 187% · memory 280M · permit 2 · `pnpm test`",
    ]);
    // After the repository block, before the files no process uses.
    expect(at).toBeGreaterThan(lines.findIndex((l) => l.includes("(this repository)")));
    expect(at).toBeLessThan(lines.indexOf("Files no live process uses"));
  });

  test("no held command leaves the text as it was", () => {
    expect(text([])).toBe(text());
    expect(text()).not.toContain("Held commands");
  });
});
