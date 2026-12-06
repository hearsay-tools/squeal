import { describe, expect, it } from "vitest";
import { invalidateLine } from "../../../src/core/runner-host/remote/connect.js";
import { listingLine } from "../../../src/core/runner-host/remote/lane-planning.js";
import { REPORT } from "../fake-channel.js";
import { background, REF, setup } from "./lane-fixture.js";

/*
 * Row 011-493 (026 D8.3 and 011 C4 case 3, amended 2026-12-06): under
 * `planning: "remote"`, a host a connect started lists again: each
 * invalidation that reaches it answers `relist` until it has answered a
 * listing, so a failed call loses nothing and a listed host asks no more.
 * Each remote listing writes one daemon log line.
 */

const REMOTE = { planning: "remote" as const, lanes: ["edit", "background"] as const };
const EDIT = [{ path: "src/a.ts", kind: "change" as const }];

describe("a remote lane's fresh host lists again (row 011-493)", () => {
  it("asks for a listing until the host answered one, then no more", async () => {
    const s = await setup(REMOTE);

    expect(await s.lane.invalidate(EDIT)).toEqual({ recreatedProjects: [], relist: true });
    expect(await s.lane.invalidate(EDIT)).toEqual({ recreatedProjects: [], relist: true });
    expect(await s.lane.testFiles()).toEqual([REF]);
    expect(await s.lane.invalidate(EDIT)).toEqual({ recreatedProjects: [] });
    expect(await s.lane.invalidate(EDIT)).toEqual({ recreatedProjects: [] });
    expect(s.logs).toContain(`remote box: ${listingLine([REF])}`);
  });

  it("keeps asking after an invalidate the host rejected", async () => {
    let failing = true;
    const s = await setup({
      ...REMOTE,
      invalidateError: () => (failing ? new Error("no space left on device") : null),
    });
    await expect(s.lane.invalidate(EDIT)).rejects.toThrow("no space left on device");
    failing = false;
    expect(await s.lane.invalidate(EDIT)).toEqual({ recreatedProjects: [], relist: true });
  });

  it("asks again after a reconnect started a new host", async () => {
    let runs = 0;
    const s = await setup({
      ...REMOTE,
      whenLost: "not-run",
      remoteRun: async (_, _hang, _options, kill) => {
        if (++runs === 1) {
          kill();
          return new Promise(() => {});
        }
        return { ...REPORT, completedFiles: [REF] };
      },
    });
    await s.lane.testFiles();
    expect(await s.lane.invalidate(EDIT)).toEqual({ recreatedProjects: [] });

    const report = await s.lane.run([REF], background());
    expect({ end: report.end, connects: s.connects.length }).toEqual({
      end: "completed",
      connects: 2,
    });
    expect(await s.lane.invalidate(EDIT)).toEqual({ recreatedProjects: [], relist: true });
  });

  it("asks nothing while it plans here", async () => {
    const s = await setup({ planning: "local", lanes: ["edit", "background"] });
    expect(await s.lane.invalidate(EDIT)).toEqual({ recreatedProjects: [] });
  });
});

describe("the remote log lines (row 011-493)", () => {
  it("names each listing's count per project", () => {
    const files = [
      { project: "web", path: "a.test.ts" },
      { project: "e2e", path: "b.e2e.ts" },
      { project: "web", path: "c.test.ts" },
    ];
    expect(listingLine(files)).toBe("listed 3 test files (web 2, e2e 1)");
    expect(listingLine([{ project: "", path: "a.test.ts" }])).toBe("listed 1 test file ((root) 1)");
    expect(listingLine([])).toBe("listed 0 test files");
  });

  it("names each invalidation's paths, kinds and bytes written", () => {
    const paths = [
      { path: "test/a.test.ts", kind: "add" as const },
      { path: "src/b.ts", kind: "touch" as const },
    ];
    expect(invalidateLine(paths, [{ files: [{ size: 2_097_152 }] }])).toBe(
      "invalidate of 2 paths (add test/a.test.ts, touch src/b.ts), 1 file written (2.0 MiB)",
    );
    const many = Array.from({ length: 12 }, (_, i) => ({
      path: `src/${i}.ts`,
      kind: "change" as const,
    }));
    expect(invalidateLine(many, [])).toMatch(
      /, change src\/9\.ts, 2 more\), 0 files written \(0\.0 MiB\)$/,
    );
  });
});
