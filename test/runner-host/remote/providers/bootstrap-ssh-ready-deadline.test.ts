import { afterEach, describe, expect, it, vi } from "vitest";
import type { SshResult } from "../../../../src/core/runner-host/remote/ssh.js";

/*
 * Spec 029 D2.2 (review 0.1.698-r2 B3): deterministic deadline-boundary
 * checks for `waitForSsh` without subprocess-scheduling flake. One deadline
 * owns expiry: refusals with 9 ms or 1 ms left still probe and succeed if
 * SSH answers before expiry, and a pause that reaches the deadline stops
 * with the last real SSH error rather than spawning a post-deadline probe.
 */

const sshRunMock = vi.fn();
const pauseMock = vi.fn();

vi.mock("../../../../src/core/runner-host/remote/ssh.js", async () => {
  const actual = await vi.importActual<
    typeof import("../../../../src/core/runner-host/remote/ssh.js")
  >("../../../../src/core/runner-host/remote/ssh.js");
  return { ...actual, sshRun: (...args: unknown[]) => sshRunMock(...args) };
});

vi.mock("../../../../src/core/runner-host/remote/providers/bootstrap/timing.js", () => ({
  pause: (...args: unknown[]) => pauseMock(...args),
}));

const { waitForSsh } = await import(
  "../../../../src/core/runner-host/remote/providers/bootstrap/ssh-ready.js"
);

afterEach(() => {
  vi.restoreAllMocks();
  sshRunMock.mockReset();
  pauseMock.mockReset();
});

const refused: SshResult = {
  code: 255,
  stdout: "",
  stderr: "ssh: connect to host guest port 22: Connection refused",
};

const ok: SshResult = { code: 0, stdout: "", stderr: "" };

describe("waitForSsh deadline boundaries (review 0.1.698-r2 B3)", () => {
  it("keeps probing when a refusal finishes with 9 ms remaining and resolves when SSH answers before expiry", async () => {
    let now = 0;
    vi.spyOn(Date, "now").mockImplementation(() => now);
    sshRunMock
      .mockImplementationOnce(async () => {
        now = 991;
        return refused;
      })
      .mockImplementationOnce(async (_target, _cmd, opts: { readonly deadlineMs: number }) => {
        expect(opts.deadlineMs).toBe(5);
        now = 997;
        return ok;
      });
    pauseMock.mockImplementationOnce(async (ms: number) => {
      expect(ms).toBe(4);
      now += ms;
    });

    await waitForSsh({ destination: "user@guest" }, { deadlineMs: 1_000, pauseMs: 500 });
    expect(sshRunMock).toHaveBeenCalledTimes(2);
    expect(pauseMock).toHaveBeenCalledTimes(1);
  });

  it("probes immediately without sleeping when 1 ms remains and resolves if SSH answers", async () => {
    let now = 0;
    vi.spyOn(Date, "now").mockImplementation(() => now);
    sshRunMock
      .mockImplementationOnce(async () => {
        now = 999;
        return refused;
      })
      .mockImplementationOnce(async (_target, _cmd, opts: { readonly deadlineMs: number }) => {
        expect(opts.deadlineMs).toBe(1);
        return ok;
      });

    await waitForSsh({ destination: "user@guest" }, { deadlineMs: 1_000, pauseMs: 500 });
    expect(sshRunMock).toHaveBeenCalledTimes(2);
    expect(pauseMock).not.toHaveBeenCalled();
  });

  it("stops without another probe if the pause crosses the deadline, keeping the last real diagnostic", async () => {
    let now = 0;
    vi.spyOn(Date, "now").mockImplementation(() => now);
    sshRunMock.mockImplementationOnce(async () => {
      now = 995;
      return refused;
    });
    pauseMock.mockImplementationOnce(async () => {
      now = 1_002;
    });

    await expect(
      waitForSsh({ destination: "user@guest" }, { deadlineMs: 1_000, pauseMs: 500 }),
    ).rejects.toThrow(
      /SSH to user@guest did not answer within 1000 ms \(1 attempts\).*Connection refused/,
    );
    expect(sshRunMock).toHaveBeenCalledTimes(1);
  });
});
