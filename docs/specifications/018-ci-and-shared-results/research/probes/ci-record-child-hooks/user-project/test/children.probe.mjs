import { execFileSync, spawnSync } from "node:child_process";
import { expect, it } from "vitest";
const node = process.execPath;
const PATH = process.env.PATH;
const print =
  "process.stdout.write(JSON.stringify({ o: process.env.NODE_OPTIONS ?? null, a: process.execArgv, keys: Object.keys(process.env).filter((k) => k !== 'PATH').sort() }))";
it("1 the test's own NODE_OPTIONS is unset", () => {
  expect(process.env.NODE_OPTIONS).toBeUndefined();
});
it("2 a child inherits NODE_OPTIONS as the test sees it", () => {
  const out = JSON.parse(execFileSync(node, ["child.mjs"], { encoding: "utf8" }));
  expect(out.o).toBe(process.env.NODE_OPTIONS ?? null);
});
it("3 a child with an env of its own sees that env, no flags, no output on stderr", () => {
  const r = spawnSync(node, ["child.mjs"], { env: { PATH }, encoding: "utf8" });
  expect(r.stderr).toBe("");
  expect(JSON.parse(r.stdout)).toEqual({ o: null, a: [], keys: [] });
});
it("4 a child's NODE_OPTIONS is the one the test gave", () => {
  const r = spawnSync(node, ["child.mjs"], { env: { PATH, NODE_OPTIONS: "--no-warnings" }, encoding: "utf8" });
  expect(JSON.parse(r.stdout).o).toBe("--no-warnings");
});
it("5 a shell child sees no NODE_OPTIONS when the test gave none", () => {
  const r = spawnSync("/bin/sh", ["-c", 'printf %s "$NODE_OPTIONS"'], { env: { PATH }, encoding: "utf8" });
  expect(r.stdout).toBe("");
});
it("6 a CLI child reads a data file and prints it", () => {
  expect(execFileSync(node, ["cli.mjs", "data.txt"], { encoding: "utf8" })).toBe("hello\n");
});
it("7 a CLI child loads a module and reads a file no argument names", () => {
  expect(execFileSync(node, ["cli2.mjs"], { encoding: "utf8" })).toBe("1\n");
});
