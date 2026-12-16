import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";

const { monitor } = await import("../../bench/processes.mjs" as string);
const { checkHosts } = await import("../../bench/paired-start.mjs" as string);

it("keeps a pinned child across unreadable ticks, but drops a confirmed exit", () => {
  const dir = mkdtempSync(join(tmpdir(), "proc-bench-"));
  try {
    const scope = { node: "/node", bundle: "/plugin", roots: ["/work"], common: "/work/.git" };
    const stat = (pid: number) =>
      `${pid} (node) S ${pid - 1} ${Array(17).fill(0).join(" ")} 99 0 1`;
    for (const pid of [1, 2]) {
      const path = join(dir, String(pid));
      mkdirSync(path);
      writeFileSync(join(path, "stat"), stat(pid));
      symlinkSync("/node", join(path, "exe"));
      writeFileSync(
        join(path, "cmdline"),
        pid === 1 ? "node\0/plugin\0daemon\0/work\0" : "vitest\0",
      );
      writeFileSync(join(path, "smaps_rollup"), "Rss: 2 kB\nPss: 1 kB\n");
    }
    const meter = monitor(scope, () => 1, dir);
    expect(meter.sample().clone).toEqual({ rss: 4096, pss: 2048 });
    const child = join(dir, "2");
    writeFileSync(join(child, "stat"), "garbled");
    expect(meter.sample()).toMatchObject({ clone: null, gaps: ["2:99"] });
    expect(meter.lifetime.get("2:99").exit).toBeNull();
    writeFileSync(join(child, "stat"), stat(2));
    // EISDIR: a failed command-line read is not proof of death.
    rmSync(join(child, "cmdline"));
    mkdirSync(join(child, "cmdline"));
    expect(meter.sample()).toMatchObject({ clone: null, gaps: ["2:99"] });
    rmSync(join(child, "cmdline"), { recursive: true });
    writeFileSync(join(child, "cmdline"), "vitest\0");
    expect(meter.sample().clone.pss).toBe(2048);
    rmSync(child, { recursive: true });
    const tick = meter.sample();
    expect(tick.clone.pss).toBe(1024);
    expect(meter.lifetime.get("2:99").exit).toBe(1);
    // A stats PID without attribution might have exited, or still be live.
    checkHosts(meter, { roots: [{ hostPids: [2] }] });
    expect(tick.clone.pss).toBe(1024);
    mkdirSync(child);
    writeFileSync(join(child, "stat"), stat(2));
    checkHosts(meter, { roots: [{ hostPids: [2] }] });
    expect(tick.clone).toBeNull();
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
