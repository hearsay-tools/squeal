import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import type {
  MachineCapabilities,
  RemoteMachineProvider,
} from "../../../src/core/runner-host/remote/provider.js";

/*
 * Spec 029 D1 (row 029-03): core decides sharing, template keys, a lane's
 * default `start` and `onSlowDisk`, and slow-disk replacement from four
 * static provider traits, never from a vendor's name. The built-in
 * providers keep the behaviour spec 026 gave them by name; a provider core
 * does not know by name (`vendorx`, added to the registry here) gets what
 * its traits say.
 */

const vendor = vi.hoisted(() => ({
  kind: "vendorx",
  sharing: "always" as const,
  template: (config: Readonly<Record<string, unknown>>) => `vx/${String(config.size ?? "s")}`,
  templateFromState: (state: unknown) =>
    typeof state === "object" && state !== null && "size" in state
      ? `vx/${String((state as { size: unknown }).size)}`
      : "",
  defaults: { start: "on-demand" as const, onSlowDisk: "refuse" as const },
  replaceOnSlowDisk: false,
  validate: () => null,
  acquire: () => Promise.reject(new Error("no acquire here")),
  reattach: () => {
    throw new Error("no reattach here");
  },
}));

vi.mock("../../../src/core/runner-host/remote/providers/index.js", async () => {
  const actual = await vi.importActual<
    typeof import("../../../src/core/runner-host/remote/providers/index.js")
  >("../../../src/core/runner-host/remote/providers/index.js");
  return {
    ...actual,
    providerOf: (kind: string) => (kind === "vendorx" ? vendor : actual.providerOf(kind)),
  };
});

const { machineTemplate, shareable, templateFromState } = await import(
  "../../../src/core/runner-host/remote/provider.js"
);
const { providerOf } = await import("../../../src/core/runner-host/remote/providers/index.js");
const { diskCheckDefaults, startOf } = await import(
  "../../../src/core/runner-host/remote/settings.js"
);

const sleeps = (sleepOnIdle: boolean): MachineCapabilities => ({
  hasGitRepository: false,
  sleepOnIdle,
  ephemeralHostKey: false,
});

function traits(p: RemoteMachineProvider | null) {
  if (p === null) throw new Error("no provider");
  const { sharing, defaults, replaceOnSlowDisk } = p;
  return { sharing, ...defaults, replaceOnSlowDisk };
}

describe("built-in provider traits (spec 029 D1)", () => {
  it("declares the table's traits for ssh, command and agent37", () => {
    expect(traits(providerOf("ssh"))).toEqual({
      sharing: "never",
      start: "eager",
      onSlowDisk: "warn",
      replaceOnSlowDisk: false,
    });
    expect(traits(providerOf("command"))).toEqual({
      sharing: "when-sleeps-on-idle",
      start: "eager",
      onSlowDisk: "warn",
      replaceOnSlowDisk: true,
    });
    expect(traits(providerOf("agent37"))).toEqual({
      sharing: "always",
      start: "on-demand",
      onSlowDisk: "refuse",
      replaceOnSlowDisk: true,
    });
  });

  it("shares as spec 026 D15.1 did by name", () => {
    expect(shareable({ provider: "agent37", capabilities: sleeps(false) })).toBe(true);
    expect(shareable({ provider: "command", capabilities: sleeps(true) })).toBe(true);
    expect(shareable({ provider: "command", capabilities: sleeps(false) })).toBe(false);
    expect(shareable({ provider: "ssh", capabilities: sleeps(true) })).toBe(false);
    expect(shareable({ provider: "nobody", capabilities: sleeps(true) })).toBe(false);
  });

  it("keys templates as spec 026 D15.2 did by name", () => {
    expect(machineTemplate("agent37", {})).toBe("eu/vm");
    expect(machineTemplate("agent37", { region: "us", type: "gpu" })).toBe("us/gpu");
    expect(machineTemplate("agent37", { template: "mine" })).toBe("mine");
    const acquire = ["./up.sh", "--size", "l"];
    expect(machineTemplate("command", { acquire })).toBe(
      createHash("sha256").update(JSON.stringify(acquire)).digest("hex"),
    );
    expect(machineTemplate("ssh", { target: "box" })).toBe("");
    expect(machineTemplate("nobody", { a: 1 })).toBe("");
    expect(templateFromState("agent37", { region: "us", type: "vm", id: "x" })).toBe("us/vm");
    expect(templateFromState("agent37", "not a state")).toBe("");
    expect(templateFromState("command", { acquire })).toBe("");
  });

  it("gives a lane the start and onSlowDisk spec 026 D14.1 and D11.2 did by name", () => {
    expect(startOf({ provider: "agent37" })).toBe("on-demand");
    expect(startOf({ provider: "command" })).toBe("eager");
    expect(startOf({ provider: "ssh" })).toBe("eager");
    expect(startOf({ provider: "agent37", start: "eager" })).toBe("eager");
    expect(diskCheckDefaults("agent37").onSlowDisk).toBe("refuse");
    expect(diskCheckDefaults("command").onSlowDisk).toBe("warn");
    expect(diskCheckDefaults("ssh").onSlowDisk).toBe("warn");
    expect(diskCheckDefaults("nobody").onSlowDisk).toBe("warn");
  });
});

describe("a provider core does not know by name (spec 029 D1)", () => {
  it("is shared, keyed, started and disk-checked by its traits", () => {
    expect(shareable({ provider: "vendorx", capabilities: sleeps(false) })).toBe(true);
    expect(machineTemplate("vendorx", { size: "xl" })).toBe("vx/xl");
    expect(templateFromState("vendorx", { size: "m" })).toBe("vx/m");
    expect(startOf({ provider: "vendorx" })).toBe("on-demand");
    expect(diskCheckDefaults("vendorx")).toEqual({
      enabled: true,
      maxWriteMs: 10,
      onSlowDisk: "refuse",
    });
  });
});

describe("core names no vendor (spec 029 D1)", () => {
  const CORE = ["provider.ts", "machine-share.ts", "settings.ts", "pools.ts"];
  const dir = join(import.meta.dirname, "../../../src/core/runner-host/remote");

  it.each(CORE)("%s imports no provider module and compares no vendor name", (file) => {
    const source = readFileSync(join(dir, file), "utf8");
    expect(source).not.toMatch(/providers\/agent37\//);
    expect(source).not.toMatch(/MANAGED_PROVIDERS/);
    expect(source).not.toMatch(/["'](agent37|command)["']/);
  });
});
